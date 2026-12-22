#![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

use std::io;
use std::ptr;

use hu_fix::Problem;
use windows::Win32::Foundation::{ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
    DNS_DOH_SERVER_SETTINGS, DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS_VERSION1,
    DNS_INTERFACE_SETTINGS_VERSION3, DNS_INTERFACE_SETTINGS3, DNS_SERVER_PROPERTY,
    DNS_SERVER_PROPERTY_TYPES, DNS_SERVER_PROPERTY_VERSION1, DNS_SETTING_DOH, DNS_SETTING_IPV6,
    DNS_SETTING_NAMESERVER, DnsServerDohProperty, FreeInterfaceDnsSettings, FreeMibTable,
    GetIfTable2, GetInterfaceDnsSettings, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211, MIB_IF_ROW2,
    SetInterfaceDnsSettings,
};
use windows::core::{GUID, HSTRING, PWSTR};

use crate::{Adapter, Dns, Encrypted, Servers};

pub struct ThisPc;

impl Dns for ThisPc {
    fn adapters(&self) -> Result<Vec<Adapter>, Problem> {
        let encrypts = self.can_encrypt();
        hardware()?
            .into_iter()
            .map(|id| {
                Ok(Adapter {
                    id: format!("{id:?}"),
                    v4: read(id, false, encrypts)?,
                    v6: read(id, true, encrypts)?,
                })
            })
            .collect()
    }

    fn set(&self, adapter: &Adapter) -> Result<(), Problem> {
        // Only an adapter that is there. The id could have come from a file.
        let id = hardware()?
            .into_iter()
            .find(|id| format!("{id:?}") == adapter.id)
            .ok_or_else(|| Problem::failed("the network adapter isn't there any more"))?;
        let encrypts = self.can_encrypt();
        write(id, false, &adapter.v4, encrypts)?;
        write(id, true, &adapter.v6, encrypts)
    }

    fn can_encrypt(&self) -> bool {
        // Windows 10 refuses the newer version of the structure.
        hardware().is_ok_and(|ids| ids.first().is_some_and(|id| read(*id, false, true).is_ok()))
    }
}

/// Every cable and Wi-Fi adapter that is a real device. That leaves out the
/// adapters of VPNs, which bring their own DNS.
fn hardware() -> Result<Vec<GUID>, Problem> {
    /// The first bit of `InterfaceAndOperStatusFlags` is "hardware", and the
    /// second "filter", which is a helper on top of a real adapter.
    const HARDWARE_NOT_FILTER: (u8, u8) = (0b11, 0b01);
    let mut table = ptr::null_mut();
    // SAFETY: Windows sets `table` to a list with `NumEntries` rows, which is only
    // read until it is freed.
    unsafe {
        check(GetIfTable2(&mut table))?;
        let first = (&raw const (*table).Table).cast::<MIB_IF_ROW2>();
        let rows = std::slice::from_raw_parts(first, (*table).NumEntries as usize);
        let ids = rows
            .iter()
            .filter(|row| {
                let (mask, wanted) = HARDWARE_NOT_FILTER;
                row.InterfaceAndOperStatusFlags._bitfield & mask == wanted
                    && [IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211].contains(&row.Type)
            })
            .map(|row| row.InterfaceGuid)
            .collect();
        FreeMibTable(table.cast());
        Ok(ids)
    }
}

fn read(id: GUID, v6: bool, encrypts: bool) -> Result<Servers, Problem> {
    let stack = if v6 { u64::from(DNS_SETTING_IPV6) } else { 0 };
    let mut settings = DNS_INTERFACE_SETTINGS3 {
        Version: if encrypts {
            DNS_INTERFACE_SETTINGS_VERSION3
        } else {
            DNS_INTERFACE_SETTINGS_VERSION1
        },
        Flags: stack,
        ..Default::default()
    };
    let settings: *mut DNS_INTERFACE_SETTINGS = (&raw mut settings).cast();
    // SAFETY: the structure is the largest version, so the one named in `Version`
    // fits. Windows fills it with texts and lists that stay until they are freed.
    unsafe {
        check(GetInterfaceDnsSettings(id, settings))?;
        let filled = &*settings.cast::<DNS_INTERFACE_SETTINGS3>();
        let servers = Servers {
            addresses: text(filled.NameServer)
                .split([',', ' '])
                .filter(|address| !address.is_empty())
                .map(str::to_owned)
                .collect(),
            encrypted: if encrypts && !filled.ServerProperties.is_null() {
                let count = filled.cServerProperties as usize;
                std::slice::from_raw_parts(filled.ServerProperties, count)
                    .iter()
                    .filter(|property| {
                        property.Type == DnsServerDohProperty
                            && !property.Property.DohSettings.is_null()
                    })
                    .map(|property| {
                        let doh = &*property.Property.DohSettings;
                        Encrypted {
                            server: property.ServerIndex,
                            template: text(doh.Template),
                            flags: doh.Flags,
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            },
        };
        FreeInterfaceDnsSettings(settings);
        Ok(servers)
    }
}

/// # Safety
///
/// The text has to be null, or end in a zero.
unsafe fn text(text: PWSTR) -> String {
    if text.is_null() {
        String::new()
    } else {
        // SAFETY: the caller promises it.
        String::from_utf16_lossy(unsafe { text.as_wide() })
    }
}

fn write(id: GUID, v6: bool, servers: &Servers, encrypts: bool) -> Result<(), Problem> {
    let names = HSTRING::from(servers.addresses.join(","));
    let templates: Vec<HSTRING> =
        servers.encrypted.iter().map(|encrypted| HSTRING::from(&encrypted.template)).collect();
    let mut doh: Vec<DNS_DOH_SERVER_SETTINGS> = servers
        .encrypted
        .iter()
        .zip(&templates)
        .map(|(encrypted, template)| DNS_DOH_SERVER_SETTINGS {
            Template: if template.is_empty() {
                PWSTR::null()
            } else {
                PWSTR(template.as_ptr().cast_mut())
            },
            Flags: encrypted.flags,
        })
        .collect();
    let mut properties: Vec<DNS_SERVER_PROPERTY> = servers
        .encrypted
        .iter()
        .zip(&mut doh)
        .map(|(encrypted, doh)| DNS_SERVER_PROPERTY {
            Version: DNS_SERVER_PROPERTY_VERSION1,
            ServerIndex: encrypted.server,
            Type: DnsServerDohProperty,
            Property: DNS_SERVER_PROPERTY_TYPES { DohSettings: doh },
        })
        .collect();
    let mut flags = DNS_SETTING_NAMESERVER;
    if v6 {
        flags |= DNS_SETTING_IPV6;
    }
    if !properties.is_empty() {
        flags |= DNS_SETTING_DOH;
    }
    let settings = DNS_INTERFACE_SETTINGS3 {
        Version: if encrypts {
            DNS_INTERFACE_SETTINGS_VERSION3
        } else {
            DNS_INTERFACE_SETTINGS_VERSION1
        },
        Flags: flags.into(),
        NameServer: PWSTR(names.as_ptr().cast_mut()),
        cServerProperties: properties.len() as u32,
        ServerProperties: if properties.is_empty() {
            ptr::null_mut()
        } else {
            properties.as_mut_ptr()
        },
        ..Default::default()
    };
    // SAFETY: the structure is the one named in `Version`. Every text and list it
    // points to is alive until the end of this function, and Windows only reads
    // them.
    check(unsafe { SetInterfaceDnsSettings(id, (&raw const settings).cast()) })
}

fn check(result: WIN32_ERROR) -> Result<(), Problem> {
    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(Problem::failed(io::Error::from_raw_os_error(result.0 as i32)))
    }
}
