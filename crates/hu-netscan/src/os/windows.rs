#![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

use std::ffi::c_void;
use std::mem::size_of;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_INSUFFICIENT_BUFFER, HANDLE, WIN32_ERROR,
};
use windows::Win32::NetworkManagement::IpHelper::{
    DNS_DOH_SERVER_SETTINGS_ENABLE, DNS_DOH_SERVER_SETTINGS_ENABLE_AUTO,
    DNS_DOH_SERVER_SETTINGS_FALLBACK_TO_UDP, DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS3,
    DNS_SERVER_PROPERTY, DnsServerDohProperty, FreeInterfaceDnsSettings, FreeMibTable,
    GetExtendedTcpTable, GetInterfaceDnsSettings, GetIpNetTable2, MIB_IPNET_TABLE2,
    MIB_TCP_STATE_ESTAB, MIB_TCP_STATE_LISTEN, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID,
    TCP_TABLE_OWNER_PID_ALL,
};
use windows::Win32::NetworkManagement::NetManagement::{MAX_PREFERRED_LENGTH, NetApiBufferFree};
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_BSS_ENTRY, WLAN_BSS_LIST, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
    WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory, WlanGetNetworkBssList, WlanOpenHandle,
    WlanQueryInterface, WlanScan, dot11_BSS_type_any, wlan_intf_opcode_current_connection,
};
use windows::Win32::Networking::NetworkListManager::{INetworkListManager, NetworkListManager};
use windows::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, NlnsIncomplete, NlnsPermanent, NlnsUnreachable,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, NetShareEnum, SHARE_INFO_1, STYPE_DISKTREE,
    STYPE_MASK, VerQueryValueW,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR};

use super::{Program, Socket};
use crate::dns::Encryption;
use crate::doors::Share;
use crate::wifi::{AccessPoint, Joined, Nearby, why_no_wifi};
use crate::{Home, LookError, Mac, plain};

/// Something Windows made for us and wants back, whatever happens in between.
struct Owned<F: Fn()>(F);

impl<F: Fn()> Drop for Owned<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

fn check(code: WIN32_ERROR) -> Result<(), LookError> {
    match code {
        WIN32_ERROR(0) => Ok(()),
        ERROR_ACCESS_DENIED => Err(LookError::NeedsPermission),
        code => Err(failed(code.to_hresult().into())),
    }
}

/// [`check`] for the Wi-Fi functions, which also say when there is no Wi-Fi to
/// look at.
fn check_wifi(code: WIN32_ERROR) -> Result<(), LookError> {
    why_no_wifi(code.0).map_or_else(|| check(code), Err)
}

fn failed(error: windows::core::Error) -> LookError {
    LookError::Failed(error.to_string())
}

pub(crate) fn neighbours(card: u32) -> Result<Vec<(Ipv4Addr, Mac)>, LookError> {
    let mut table: *mut MIB_IPNET_TABLE2 = null_mut();
    // SAFETY: Windows writes a pointer to a table it made, or an error.
    check(unsafe { GetIpNetTable2(AF_INET, &mut table) })?;
    // SAFETY: the table came from GetIpNetTable2 and is freed once, at the end.
    let _table = Owned(move || unsafe { FreeMibTable(table.cast()) });
    // SAFETY: `Table` really has `NumEntries` rows and lives until it is freed.
    let rows = unsafe {
        std::slice::from_raw_parts((&raw const (*table).Table).cast(), (*table).NumEntries as usize)
    };
    let rows: &[windows::Win32::NetworkManagement::IpHelper::MIB_IPNET_ROW2] = rows;
    Ok(rows
        .iter()
        .filter(|row| row.InterfaceIndex == card && row.PhysicalAddressLength == 6)
        // Permanent ones are group addresses, or were typed in by somebody.
        .filter(|row| ![NlnsUnreachable, NlnsIncomplete, NlnsPermanent].contains(&row.State))
        .map(|row| {
            // SAFETY: AF_INET was asked for, so every address is an IPv4 one.
            let ip = unsafe { row.Address.Ipv4.sin_addr.S_un.S_addr };
            let mut mac = [0; 6];
            mac.copy_from_slice(&row.PhysicalAddress[..6]);
            (Ipv4Addr::from(ip.to_ne_bytes()), Mac(mac))
        })
        .collect())
}

pub(crate) fn sockets() -> Result<Vec<Socket>, LookError> {
    let port = |port: u32| u16::from_be(port as u16);
    let kind = |state: u32, remote: SocketAddr| match state as i32 {
        s if s == MIB_TCP_STATE_LISTEN.0 => Some(None),
        s if s == MIB_TCP_STATE_ESTAB.0 => Some(Some(remote)),
        _ => None,
    };
    let v4 = tcp_table::<MIB_TCPROW_OWNER_PID>(AF_INET.0)?;
    let v6 = tcp_table::<MIB_TCP6ROW_OWNER_PID>(AF_INET6.0)?;
    let v4 = v4.into_iter().filter_map(|row| {
        let at = |ip: u32, p| SocketAddr::from((ip.to_ne_bytes(), port(p)));
        Some(Socket {
            local: at(row.dwLocalAddr, row.dwLocalPort),
            remote: kind(row.dwState, at(row.dwRemoteAddr, row.dwRemotePort))?,
            process: row.dwOwningPid,
        })
    });
    let v6 = v6.into_iter().filter_map(|row| {
        let at = |ip: [u8; 16], p| {
            SocketAddr::from((IpAddr::from(Ipv6Addr::from(ip)).to_canonical(), port(p)))
        };
        Some(Socket {
            local: at(row.ucLocalAddr, row.dwLocalPort),
            remote: kind(row.dwState, at(row.ucRemoteAddr, row.dwRemotePort))?,
            process: row.dwOwningPid,
        })
    });
    Ok(v4.chain(v6).collect())
}

/// `Row` has to be the row type of `family`.
fn tcp_table<Row: Copy>(family: u16) -> Result<Vec<Row>, LookError> {
    let mut size = 0_u32;
    // The table can grow between asking for its size and reading it.
    for _ in 0..8 {
        // u64, because the rows have to be aligned.
        let mut buffer = vec![0_u64; (size as usize).div_ceil(8)];
        let to = (size > 0).then(|| buffer.as_mut_ptr().cast::<c_void>());
        // SAFETY: `to` has room for `size` bytes, or is empty while asking.
        let code = unsafe {
            GetExtendedTcpTable(to, &mut size, false, family.into(), TCP_TABLE_OWNER_PID_ALL, 0)
        };
        if WIN32_ERROR(code) == ERROR_INSUFFICIENT_BUFFER {
            size += 4096;
            continue;
        }
        check(WIN32_ERROR(code))?;
        let bytes = buffer.len() * 8;
        // SAFETY: the buffer starts with a count, then has that many rows. The
        // count is held to what fits in the buffer, and rows are plain numbers.
        return Ok(unsafe {
            let count = buffer.as_ptr().cast::<u32>().read() as usize;
            let rows = buffer.as_ptr().cast::<u8>().add(size_of::<u32>()).cast::<Row>();
            let count = count.min(bytes.saturating_sub(size_of::<u32>()) / size_of::<Row>());
            (0..count).map(|i| rows.add(i).read_unaligned()).collect()
        });
    }
    Err(LookError::Failed("the list of connections keeps changing".to_owned()))
}

pub(crate) fn program(process: u32) -> Option<Program> {
    // 0 and 4 are Windows itself and have no file.
    if process <= 4 {
        return None;
    }
    let mut path = [0_u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the handle is used only here and closed once. `path` has room for
    // `length` characters, and Windows writes back how many it used.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let read = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(handle);
        read.ok()?;
    }
    let path = PathBuf::from(String::from_utf16_lossy(path.get(..length as usize)?));
    let name = description(&path);
    Some(Program { path, name })
}

/// "Google Chrome" rather than "chrome.exe".
fn description(path: &Path) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: the buffer has the size Windows asked for. The pointers that come
    // back point into it and are used while it is alive. Text ends with a zero,
    // and its length comes along.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0_u32; (size as usize).div_ceil(4)];
        GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;
        let get = |key: &str| {
            let (mut value, mut length): (*mut c_void, u32) = (null_mut(), 0);
            VerQueryValueW(data.as_ptr().cast(), &HSTRING::from(key), &mut value, &mut length)
                .as_bool()
                .then_some((value, length as usize))
                .filter(|(value, length)| !value.is_null() && *length > 0)
        };
        let (languages, bytes) = get(r"\VarFileInfo\Translation")?;
        if bytes < 4 {
            return None;
        }
        let [language, page] = languages.cast::<[u16; 2]>().read_unaligned();
        let key = format!(r"\StringFileInfo\{language:04x}{page:04x}\FileDescription");
        let (text, length) = get(&key)?;
        let text = std::slice::from_raw_parts(text.cast::<u16>(), length);
        plain(&String::from_utf16_lossy(text))
    }
}

pub(crate) fn dns_encryption(home: &Home) -> Result<Encryption, LookError> {
    let card = home.card_id.trim_matches(['{', '}']);
    let card = GUID::try_from(card)
        .map_err(|_| LookError::Failed("the network card has no id".to_owned()))?;
    let mut settings = DNS_INTERFACE_SETTINGS3 { Version: 3, ..Default::default() };
    let pointer = (&raw mut settings).cast::<DNS_INTERFACE_SETTINGS>();
    // SAFETY: `Version` says which structure this is, so Windows fills in all
    // of the larger one. It is freed once, below.
    check(unsafe { GetInterfaceDnsSettings(card, pointer) })?;
    let _settings = Owned(move || unsafe { FreeInterfaceDnsSettings(pointer) });
    let list = |first: *const DNS_SERVER_PROPERTY, count: u32| {
        if first.is_null() {
            return Vec::new();
        }
        // SAFETY: Windows says there are `count` properties at `first`, and
        // that those of this type point to encryption settings.
        unsafe { std::slice::from_raw_parts(first, count as usize) }
            .iter()
            .filter(|p| p.Type == DnsServerDohProperty)
            .filter_map(|p| unsafe { p.Property.DohSettings.as_ref() })
            .map(|doh| doh.Flags)
            .collect()
    };
    let mut flags = list(settings.ServerProperties, settings.cServerProperties);
    flags.extend(list(settings.ProfileServerProperties, settings.cProfileServerProperties));
    let on = u64::from(DNS_DOH_SERVER_SETTINGS_ENABLE | DNS_DOH_SERVER_SETTINGS_ENABLE_AUTO);
    let falls_back = u64::from(DNS_DOH_SERVER_SETTINGS_FALLBACK_TO_UDP);
    Ok(if flags.is_empty() || flags.iter().any(|f| f & on == 0) {
        Encryption::Off
    } else if flags.iter().any(|f| f & falls_back != 0) {
        Encryption::WhenPossible
    } else {
        Encryption::Always
    })
}

pub(crate) fn shares() -> Result<Vec<Share>, LookError> {
    let (mut buffer, mut count, mut total) = (null_mut::<u8>(), 0, 0);
    // SAFETY: Windows makes the list and says how many entries it has. No
    // server name means this PC.
    let code = unsafe {
        NetShareEnum(
            PCWSTR::null(),
            1,
            &mut buffer,
            MAX_PREFERRED_LENGTH,
            &mut count,
            &mut total,
            None,
        )
    };
    // SAFETY: as above; freeing nothing is allowed.
    let _buffer = Owned(move || unsafe {
        NetApiBufferFree(Some(buffer.cast()));
    });
    /// "The Server service is not started": nothing can be shared.
    const NOT_RUNNING: u32 = 2114;
    if code == NOT_RUNNING || (code == 0 && buffer.is_null()) {
        return Ok(Vec::new());
    }
    check(WIN32_ERROR(code))?;
    // SAFETY: level 1 was asked for, so there are `count` SHARE_INFO_1.
    let shares =
        unsafe { std::slice::from_raw_parts(buffer.cast::<SHARE_INFO_1>(), count as usize) };
    Ok(shares
        .iter()
        .filter(|share| share.shi1_type.0 & STYPE_MASK.0 == STYPE_DISKTREE.0)
        // SAFETY: names in the list end with a zero.
        .filter_map(|share| plain(&unsafe { share.shi1_netname.to_string() }.ok()?))
        // C$ and ADMIN$ are Windows' own and need an administrator.
        .filter(|name| !name.ends_with('$'))
        .map(|name| Share { name })
        .collect())
}

pub(crate) fn online() -> Result<bool, LookError> {
    static COM: OnceLock<windows::core::Result<()>> = OnceLock::new();
    // SAFETY: keeps COM running for the rest of the process.
    COM.get_or_init(|| unsafe { CoIncrementMTAUsage() }.map(drop)).clone().map_err(failed)?;
    // SAFETY: COM is running.
    unsafe {
        let networks: INetworkListManager =
            CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).map_err(failed)?;
        Ok(networks.IsConnectedToInternet().map_err(failed)?.as_bool())
    }
}

pub(crate) fn nearby_wifi() -> Result<Nearby, LookError> {
    let (mut version, mut wlan) = (0, HANDLE::default());
    // SAFETY: Windows writes a handle or an error. It is closed once.
    check_wifi(WIN32_ERROR(unsafe { WlanOpenHandle(2, None, &mut version, &mut wlan) }))?;
    let _wlan = Owned(move || {
        unsafe { WlanCloseHandle(wlan, None) };
    });
    let mut cards: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
    // SAFETY: as above, with a list that is freed once.
    check_wifi(WIN32_ERROR(unsafe { WlanEnumInterfaces(wlan, None, &mut cards) }))?;
    let _cards = Owned(move || unsafe { WlanFreeMemory(cards.cast()) });
    // SAFETY: the list has `dwNumberOfItems` entries.
    let cards = unsafe {
        std::slice::from_raw_parts(
            (&raw const (*cards).InterfaceInfo)
                .cast::<windows::Win32::NetworkManagement::WiFi::WLAN_INTERFACE_INFO>(),
            (*cards).dwNumberOfItems as usize,
        )
    };
    let card = cards.first().ok_or(LookError::NoWifi)?.InterfaceGuid;

    // SAFETY: the handle is open and `card` is one of its cards.
    check_wifi(WIN32_ERROR(unsafe { WlanScan(wlan, &card, None, None, None) }))?;
    // Windows promises to be done after four seconds.
    std::thread::sleep(Duration::from_secs(4));

    let mut list: *mut WLAN_BSS_LIST = null_mut();
    // SAFETY: as above, with a list that is freed once.
    let code = unsafe {
        WlanGetNetworkBssList(wlan, &card, None, dot11_BSS_type_any, false, None, &mut list)
    };
    check_wifi(WIN32_ERROR(code))?;
    let _list = Owned(move || unsafe { WlanFreeMemory(list.cast()) });
    // SAFETY: the list has `dwNumberOfItems` entries.
    let found: &[WLAN_BSS_ENTRY] = unsafe {
        std::slice::from_raw_parts(
            (&raw const (*list).wlanBssEntries).cast(),
            (*list).dwNumberOfItems as usize,
        )
    };
    let points = found
        .iter()
        .filter_map(|point| {
            // SAFETY: Windows puts `ulIeSize` bytes at `ulIeOffset` after the
            // start of each entry.
            let elements = unsafe {
                std::slice::from_raw_parts(
                    std::ptr::from_ref(point).cast::<u8>().add(point.ulIeOffset as usize),
                    point.ulIeSize as usize,
                )
            };
            let name = &point.dot11Ssid.ucSSID[..point.dot11Ssid.uSSIDLength.min(32) as usize];
            AccessPoint::new(
                name,
                Mac(point.dot11Bssid),
                point.ulChCenterFrequency / 1000,
                point.lRssi,
                elements,
            )
        })
        .collect();
    Ok(Nearby { points, joined: joined(wlan, &card)? })
}

fn joined(wlan: HANDLE, card: &GUID) -> Result<Option<Joined>, LookError> {
    let (mut size, mut data) = (0, null_mut::<c_void>());
    // SAFETY: Windows makes the answer and says how large it is.
    let code = WIN32_ERROR(unsafe {
        let what = wlan_intf_opcode_current_connection;
        WlanQueryInterface(wlan, card, what, None, &mut size, &mut data, None)
    });
    /// ERROR_INVALID_STATE: there is Wi-Fi, but this PC hasn't joined any.
    const NOT_JOINED: WIN32_ERROR = WIN32_ERROR(5023);
    if code == NOT_JOINED {
        return Ok(None);
    }
    check_wifi(code)?;
    let _data = Owned(move || unsafe { WlanFreeMemory(data) });
    if (size as usize) < size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
        return Err(LookError::Failed("Windows gave an unexpected answer".to_owned()));
    }
    // SAFETY: this question is answered with this structure, and it is all there.
    let answer = unsafe { &*data.cast::<WLAN_CONNECTION_ATTRIBUTES>() }.wlanAssociationAttributes;
    Ok(Some(Joined {
        point: Mac(answer.dot11Bssid),
        receive_mbps: answer.ulRxRate / 1000,
        send_mbps: answer.ulTxRate / 1000,
    }))
}
