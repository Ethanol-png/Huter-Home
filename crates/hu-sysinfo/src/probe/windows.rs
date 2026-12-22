#![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

use std::collections::{BTreeMap, HashMap};
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use windows::Devices::Power::Battery;
use windows::Foundation::IReference;
use windows::System::Power::BatteryStatus;
use windows::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SystemCodeIntegrityInformation,
};
use windows::Win32::Foundation::{
    E_ACCESSDENIED, ERROR_ACCESS_DENIED, ERROR_EVT_CHANNEL_NOT_FOUND, ERROR_FILE_NOT_FOUND,
    ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS, ERROR_PATH_NOT_FOUND, HANDLE, PROPERTYKEY,
    TBS_E_TPM_NOT_FOUND,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::System::EventLog::{
    EVT_HANDLE, EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection,
    EvtRender, EvtRenderEventXml,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::IOCTL_STORAGE_QUERY_PROPERTY;
use windows::Win32::System::SystemInformation::GetSystemDEPPolicy;
use windows::Win32::System::TpmBaseServices::{TPM_DEVICE_INFO, Tbsi_GetDeviceInfo};
use windows::Win32::System::UpdateAgent::{AutomaticUpdates, IAutomaticUpdates2};
use windows::Win32::System::Variant::{VT_DATE, VT_EMPTY, VT_NULL, VariantClear};
use windows::Win32::System::WindowsProgramming::SYSTEM_CODEINTEGRITY_INFORMATION;
use windows::Win32::UI::Shell::PropertiesSystem::{
    GPS_DEFAULT, IPropertyStore, PSGetPropertyKeyFromName, SHGetPropertyStoreFromParsingName,
};
use windows::core::{HRESULT, HSTRING, w};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type};
use wmi::{Variant, WMIConnection, WMIError};

use super::{
    BatteryReport, Charging, DriveEncryption, EventXml, Hive, Probe, Read, ReadError, Row, Tpm,
    Value,
};

pub(super) struct ThisPc;

impl Probe for ThisPc {
    fn value(&self, hive: Hive, key: &str, name: &str) -> Read<Option<Value>> {
        let Some(key) = open(hive, key)? else {
            return Ok(None);
        };
        Ok(optional(key.get_value(name))?.map(|value| convert(&value)))
    }

    fn values(&self, hive: Hive, key: &str) -> Read<Option<BTreeMap<String, Value>>> {
        let Some(key) = open(hive, key)? else {
            return Ok(None);
        };
        let values = key.values().map_err(failure)?;
        Ok(Some(values.map(|(name, value)| (name, convert(&value))).collect()))
    }

    fn subkeys(&self, hive: Hive, key: &str) -> Read<Option<Vec<String>>> {
        let Some(key) = open(hive, key)? else {
            return Ok(None);
        };
        Ok(Some(key.keys().map_err(failure)?.collect()))
    }

    fn query(&self, namespace: &str, wql: &str) -> Read<Vec<Row>> {
        let connection = WMIConnection::with_namespace_path(namespace).map_err(wmi_failure)?;
        let rows: Vec<HashMap<String, Variant>> = connection.raw_query(wql).map_err(wmi_failure)?;
        Ok(rows
            .into_iter()
            .map(|row| Row(row.into_iter().map(|(name, value)| (name, from_wmi(value))).collect()))
            .collect())
    }

    fn tpm(&self) -> Read<Option<Tpm>> {
        let mut info = TPM_DEVICE_INFO { structVersion: 1, ..Default::default() };
        // SAFETY: `info` is a TPM_DEVICE_INFO and its size is passed along.
        let result = HRESULT(unsafe {
            Tbsi_GetDeviceInfo(size_of::<TPM_DEVICE_INFO>() as u32, (&raw mut info).cast())
        } as i32);
        match (result, info.tpmVersion) {
            (TBS_E_TPM_NOT_FOUND, _) => Ok(None),
            (HRESULT(0), 1) => Ok(Some(Tpm::V1)),
            (HRESULT(0), 2) => Ok(Some(Tpm::V2)),
            (HRESULT(0), other) => Err(ReadError::Failed(format!("TPM version {other}"))),
            (error, _) => Err(failure(error.into())),
        }
    }

    fn drive_encryption(&self, drive: char) -> Read<DriveEncryption> {
        use_com()?;
        let path = HSTRING::from(format!("{drive}:\\"));
        let mut key = PROPERTYKEY::default();
        // SAFETY: COM is running, the strings outlive the calls, and `key` is
        // written before it is used.
        let state = unsafe {
            PSGetPropertyKeyFromName(w!("System.Volume.BitLockerProtection"), &mut key)
                .map_err(failure)?;
            let store: IPropertyStore =
                SHGetPropertyStoreFromParsingName(&path, None, GPS_DEFAULT).map_err(failure)?;
            store.GetValue(&key).map_err(failure)?
        };
        match i32::try_from(&state).unwrap_or_default() {
            1 => Ok(DriveEncryption::On),
            2 => Ok(DriveEncryption::Off),
            3 => Ok(DriveEncryption::Encrypting),
            4 => Ok(DriveEncryption::Decrypting),
            5 => Ok(DriveEncryption::Suspended),
            6 => Ok(DriveEncryption::Locked),
            7 => Ok(DriveEncryption::NotEncryptable),
            8 => Ok(DriveEncryption::WaitingForActivation),
            _ => Err(ReadError::Unsupported),
        }
    }

    fn drive_property(&self, drive: u32, query: &[u8], length: usize) -> Read<Vec<u8>> {
        let path = HSTRING::from(format!(r"\\.\PhysicalDrive{drive}"));
        // Without read or write access, Windows only answers questions about
        // the drive itself, and lets everyone ask them.
        // SAFETY: the path outlives the call and `File` closes the handle.
        let handle = unsafe {
            CreateFileW(
                &path,
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
            .map_err(failure)?
        };
        // SAFETY: the handle is open and nothing else owns it.
        let file = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        let mut answer = vec![0u8; length];
        let mut returned = 0;
        // SAFETY: both buffers are passed with their real sizes, the call only
        // reads the first, and the handle is open until after it.
        unsafe {
            DeviceIoControl(
                HANDLE(file.as_raw_handle()),
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some(query.as_ptr().cast()),
                query.len() as u32,
                Some(answer.as_mut_ptr().cast()),
                length as u32,
                Some(&mut returned),
                None,
            )
            .map_err(failure)?;
        }
        answer.truncate(returned as usize);
        Ok(answer)
    }

    fn battery(&self) -> Read<Option<BatteryReport>> {
        use_com()?;
        let report =
            Battery::AggregateBattery().and_then(|battery| battery.GetReport()).map_err(failure)?;
        let charging = match report.Status().map_err(failure)? {
            BatteryStatus::NotPresent => return Ok(None),
            BatteryStatus::Charging => Charging::Charging,
            BatteryStatus::Discharging => Charging::Discharging,
            _ => Charging::Idle,
        };
        // Windows answers with "nothing" for what the battery doesn't say.
        let amount = |value: windows::core::Result<IReference<i32>>| {
            value.and_then(|value| value.Value()).ok().and_then(|value| u32::try_from(value).ok())
        };
        Ok(Some(BatteryReport {
            design: amount(report.DesignCapacityInMilliwattHours()),
            full: amount(report.FullChargeCapacityInMilliwattHours()),
            left: amount(report.RemainingCapacityInMilliwattHours()),
            charging,
        }))
    }

    fn memory_integrity_running(&self) -> Read<bool> {
        /// CODEINTEGRITY_OPTION_HVCI_KMCI_ENABLED
        const HVCI_RUNNING: u32 = 0x400;
        let mut info = SYSTEM_CODEINTEGRITY_INFORMATION {
            Length: size_of::<SYSTEM_CODEINTEGRITY_INFORMATION>() as u32,
            CodeIntegrityOptions: 0,
        };
        // SAFETY: `info` is the structure this class fills in, with its size.
        unsafe {
            NtQuerySystemInformation(
                SystemCodeIntegrityInformation,
                (&raw mut info).cast(),
                info.Length,
                std::ptr::null_mut(),
            )
        }
        .ok()
        .map_err(failure)?;
        Ok(info.CodeIntegrityOptions & HVCI_RUNNING != 0)
    }

    fn dep_enabled(&self) -> Read<bool> {
        // SAFETY: takes nothing and returns a number. 0 is "always off".
        Ok(unsafe { GetSystemDEPPolicy() }.0 != 0)
    }

    fn last_update(&self) -> Read<Option<SystemTime>> {
        use_com()?;
        // SAFETY: COM is running and the variant is only read as the type it
        // says it holds.
        unsafe {
            let updates: IAutomaticUpdates2 =
                CoCreateInstance(&AutomaticUpdates, None, CLSCTX_INPROC_SERVER).map_err(failure)?;
            let results = updates.Results().map_err(failure)?;
            let mut date = results.LastInstallationSuccessDate().map_err(failure)?;
            let kind = date.Anonymous.Anonymous.vt;
            let days = date.Anonymous.Anonymous.Anonymous.date;
            let _ = VariantClear(&mut date);
            match kind {
                VT_EMPTY | VT_NULL => Ok(None),
                VT_DATE => Ok(from_ole_date(days)),
                other => Err(ReadError::Failed(format!("the date has type {}", other.0))),
            }
        }
    }

    fn events(&self, log: &str, filter: &str, count: usize) -> Read<Vec<EventXml>> {
        // SAFETY: the strings outlive the call, and `Event` closes the handle.
        let query = Event(unsafe {
            EvtQuery(
                None,
                &HSTRING::from(log),
                &HSTRING::from(filter),
                EvtQueryChannelPath.0 | EvtQueryReverseDirection.0,
            )
            .map_err(failure)?
        });
        let mut found = Vec::new();
        while found.len() < count {
            let mut next = [0isize];
            let mut returned = 0;
            // SAFETY: the slice's length limits how many handles are written.
            match unsafe { EvtNext(query.0, &mut next, 2000, 0, &mut returned) } {
                Ok(()) => found.push(render(&Event(EVT_HANDLE(next[0])))?),
                Err(error) if error.code() == ERROR_NO_MORE_ITEMS.to_hresult() => break,
                Err(error) => return Err(failure(error)),
            }
        }
        Ok(found)
    }
}

/// An event log handle that closes itself.
struct Event(EVT_HANDLE);

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: the handle came from Windows and is closed only here.
        let _ = unsafe { EvtClose(self.0) };
    }
}

fn render(event: &Event) -> Read<EventXml> {
    let mut buffer = vec![0u16; 4096];
    loop {
        let bytes = size_of_val(buffer.as_slice()) as u32;
        let (mut used, mut properties) = (0, 0);
        // SAFETY: the buffer's size in bytes is passed with it.
        let result = unsafe {
            EvtRender(
                None,
                event.0,
                EvtRenderEventXml.0,
                bytes,
                Some(buffer.as_mut_ptr().cast()),
                &mut used,
                &mut properties,
            )
        };
        match result {
            Ok(()) => {
                let text = &buffer[..used as usize / 2];
                return Ok(String::from_utf16_lossy(text).trim_end_matches('\0').to_owned());
            }
            Err(error)
                if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() && used > bytes =>
            {
                buffer.resize(used as usize / 2 + 1, 0);
            }
            Err(error) => return Err(failure(error)),
        }
    }
}

fn open(hive: Hive, path: &str) -> Read<Option<Key>> {
    let hive = match hive {
        Hive::LocalMachine => LOCAL_MACHINE,
        Hive::CurrentUser => CURRENT_USER,
    };
    optional(hive.open(path))
}

/// Turns "not found" into `None` and keeps every other error.
fn optional<T>(result: windows_registry::Result<T>) -> Read<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error)
            if [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND]
                .iter()
                .any(|code| error.code() == code.to_hresult()) =>
        {
            Ok(None)
        }
        Err(error) => Err(failure(error)),
    }
}

fn convert(value: &windows_registry::Value) -> Value {
    let bytes: &[u8] = value;
    match value.ty() {
        Type::U32 => match u32::try_from(value.clone()) {
            Ok(number) => Value::Number(number.into()),
            Err(_) => Value::Bytes(bytes.to_vec()),
        },
        Type::U64 => match u64::try_from(value.clone()).map(i64::try_from) {
            Ok(Ok(number)) => Value::Number(number),
            _ => Value::Bytes(bytes.to_vec()),
        },
        Type::String | Type::ExpandString => match String::try_from(value.clone()) {
            Ok(text) => Value::Text(text),
            Err(_) => Value::Bytes(bytes.to_vec()),
        },
        _ => Value::Bytes(bytes.to_vec()),
    }
}

fn from_wmi(value: Variant) -> Value {
    match value {
        Variant::String(text) => Value::Text(text),
        Variant::I1(number) => Value::Number(number.into()),
        Variant::I2(number) => Value::Number(number.into()),
        Variant::I4(number) => Value::Number(number.into()),
        Variant::I8(number) => Value::Number(number),
        Variant::UI1(number) => Value::Number(number.into()),
        Variant::UI2(number) => Value::Number(number.into()),
        Variant::UI4(number) => Value::Number(number.into()),
        Variant::UI8(number) => {
            i64::try_from(number).map_or_else(|_| Value::Real(number as f64), Value::Number)
        }
        Variant::R4(number) => Value::Real(number.into()),
        Variant::R8(number) => Value::Real(number),
        Variant::Bool(flag) => Value::Bool(flag),
        Variant::Array(values) => Value::List(values.into_iter().map(from_wmi).collect()),
        _ => Value::Empty,
    }
}

/// Keeps COM running for the whole process, so any thread can use it.
pub(crate) fn use_com() -> Read<()> {
    static STARTED: OnceLock<Result<(), ReadError>> = OnceLock::new();
    STARTED
        // SAFETY: this only adds a reference that is never taken back.
        .get_or_init(|| unsafe { CoIncrementMTAUsage() }.map(|_| ()).map_err(failure))
        .clone()
}

/// Days since 30 December 1899. `None` for dates before 1970, which Windows
/// uses for "never".
fn from_ole_date(days: f64) -> Option<SystemTime> {
    const DAYS_TO_1970: f64 = 25_569.0;
    let seconds = (days - DAYS_TO_1970) * 86_400.0;
    let since = Duration::try_from_secs_f64(seconds).ok().filter(|since| !since.is_zero())?;
    SystemTime::UNIX_EPOCH.checked_add(since)
}

pub(crate) fn failure(error: windows::core::Error) -> ReadError {
    let code = error.code();
    if code == E_ACCESSDENIED || code == ERROR_ACCESS_DENIED.to_hresult() {
        ReadError::Denied
    } else if code == ERROR_EVT_CHANNEL_NOT_FOUND.to_hresult() {
        ReadError::Unsupported
    } else {
        ReadError::Failed(error.to_string())
    }
}

fn wmi_failure(error: WMIError) -> ReadError {
    const ACCESS_DENIED: i32 = 0x8004_1003_u32 as i32;
    const INVALID_NAMESPACE: i32 = 0x8004_100E_u32 as i32;
    const INVALID_CLASS: i32 = 0x8004_1010_u32 as i32;
    match error {
        WMIError::HResultError { hres: ACCESS_DENIED } => ReadError::Denied,
        WMIError::HResultError { hres } if hres == E_ACCESSDENIED.0 => ReadError::Denied,
        WMIError::HResultError { hres: INVALID_NAMESPACE | INVALID_CLASS } => {
            ReadError::Unsupported
        }
        other => ReadError::Failed(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_before_1970_mean_never() {
        assert_eq!(from_ole_date(0.0), None);
        assert_eq!(
            from_ole_date(25_569.5),
            Some(SystemTime::UNIX_EPOCH + Duration::from_secs(43_200))
        );
    }

    #[test]
    fn this_pc_answers() {
        const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let build = ThisPc.text(Hive::LocalMachine, VERSION, "CurrentBuildNumber").unwrap();
        assert!(build.unwrap().parse::<u32>().unwrap() >= 10_000);
        assert_eq!(ThisPc.text(Hive::LocalMachine, VERSION, "No such value"), Ok(None));
        assert_eq!(ThisPc.text(Hive::LocalMachine, r"SOFTWARE\No such key", "x"), Ok(None));
        let systems =
            ThisPc.query(r"ROOT\CIMV2", "SELECT Caption FROM Win32_OperatingSystem").unwrap();
        assert!(systems[0].text("Caption").unwrap().contains("Windows"));
        assert_eq!(
            ThisPc.query(r"ROOT\NoSuchNamespace", "SELECT * FROM X"),
            Err(ReadError::Unsupported)
        );
    }
}
