#![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

use std::sync::OnceLock;

use hu_fix::{Problem, Tell};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, VARIANT_BOOL};
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, NET_FW_MODIFY_STATE_GP_OVERRIDE, NET_FW_PROFILE_TYPE2, NET_FW_PROFILE2_DOMAIN,
    NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC, NetFwPolicy2,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::System::Services::{
    ChangeServiceConfigW, CloseServiceHandle, ENUM_SERVICE_TYPE, OpenSCManagerW, OpenServiceW,
    QUERY_SERVICE_CONFIGW, QueryServiceConfigW, SC_HANDLE, SC_MANAGER_CONNECT,
    SERVICE_CHANGE_CONFIG, SERVICE_ERROR, SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG,
    SERVICE_START_TYPE,
};
use windows::core::HSTRING;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type};

use super::{Data, Hive, Place, Windows, dism};
use crate::{Feature, Firewall};

pub(super) struct ThisPc;

impl Windows for ThisPc {
    fn value(&self, place: Place) -> Result<Option<Data>, Problem> {
        let key = optional(hive(place).open(place.key))?;
        let Some(key) = key else { return Ok(None) };
        let Some(value) = optional(key.get_value(place.name))? else { return Ok(None) };
        let bytes: &[u8] = &value;
        let other = || Data::Other { kind: value.ty().into(), bytes: bytes.to_vec() };
        Ok(Some(match value.ty() {
            Type::U32 => u32::try_from(value.clone()).map_or_else(|_| other(), Data::Number),
            Type::String => String::try_from(value.clone()).map_or_else(|_| other(), Data::Text),
            _ => other(),
        }))
    }

    fn set_value(&self, place: Place, data: Option<&Data>) -> Result<(), Problem> {
        let Some(data) = data else {
            let key = optional(hive(place).options().read().write().open(place.key))?;
            let Some(key) = key else { return Ok(()) };
            return optional(key.remove_value(place.name)).map(drop);
        };
        let key = hive(place).create(place.key).map_err(Problem::failed)?;
        match data {
            Data::Number(number) => key.set_u32(place.name, *number),
            Data::Text(text) => key.set_string(place.name, text),
            Data::Other { kind, bytes } => key.set_bytes(place.name, Type::from(*kind), bytes),
        }
        .map_err(Problem::failed)
    }

    fn firewall(&self) -> Result<Firewall, Problem> {
        let policy = firewall_policy()?;
        // SAFETY: COM is running. The calls take numbers and return numbers.
        let is_on = |network| unsafe { policy.get_FirewallEnabled(network) };
        let read = || {
            windows::core::Result::Ok(Firewall {
                public: is_on(NET_FW_PROFILE2_PUBLIC)?.as_bool(),
                private: is_on(NET_FW_PROFILE2_PRIVATE)?.as_bool(),
                work: is_on(NET_FW_PROFILE2_DOMAIN)?.as_bool(),
            })
        };
        read().map_err(Problem::failed)
    }

    fn set_firewall(&self, firewall: Firewall) -> Result<(), Problem> {
        let policy = firewall_policy()?;
        // SAFETY: as in `firewall`.
        if unsafe { policy.LocalPolicyModifyState() }.map_err(Problem::failed)?
            == NET_FW_MODIFY_STATE_GP_OVERRIDE
        {
            return Err(Problem::Managed);
        }
        let before = self.firewall()?;
        let set = |network: NET_FW_PROFILE_TYPE2, old, new: bool| {
            if old == new {
                return Ok(());
            }
            // SAFETY: as in `firewall`.
            unsafe { policy.put_FirewallEnabled(network, VARIANT_BOOL::from(new)) }
        };
        set(NET_FW_PROFILE2_PUBLIC, before.public, firewall.public)
            .and_then(|()| set(NET_FW_PROFILE2_PRIVATE, before.private, firewall.private))
            .and_then(|()| set(NET_FW_PROFILE2_DOMAIN, before.work, firewall.work))
            .map_err(Problem::failed)
    }

    fn service_start(&self, service: &str) -> Result<u32, Problem> {
        let service = Service::open(service, SERVICE_QUERY_CONFIG)?;
        // The structure is followed by its texts. Windows never needs more than
        // 8 KiB for both. `u64` gives the alignment it wants.
        let mut buffer = vec![0_u64; 1024];
        let mut needed = 0;
        let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        // SAFETY: the buffer is as long as the size says, and is read only after
        // Windows has filled it.
        unsafe {
            QueryServiceConfigW(service.0, Some(config), 8 * 1024, &mut needed)
                .map_err(Problem::failed)?;
            Ok((*config).dwStartType.0)
        }
    }

    fn set_service_start(&self, service: &str, start: u32) -> Result<(), Problem> {
        let service = Service::open(service, SERVICE_CHANGE_CONFIG)?;
        // SAFETY: the handle is open, and everything but the start type is "no
        // change".
        unsafe {
            ChangeServiceConfigW(
                service.0,
                ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
                SERVICE_START_TYPE(start),
                SERVICE_ERROR(SERVICE_NO_CHANGE),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
        }
        .map_err(Problem::failed)
    }

    fn feature(&self, name: &str) -> Result<Feature, Problem> {
        dism::read(name)
    }

    fn set_feature(&self, name: &str, on: bool, tell: Tell<'_>) -> Result<(), Problem> {
        dism::set(name, on, tell)
    }
}

struct Service(SC_HANDLE);

impl Service {
    fn open(name: &str, access: u32) -> Result<Self, Problem> {
        // SAFETY: the name outlives the calls, and each handle is closed once by
        // the value that holds it.
        unsafe {
            let manager =
                Self(OpenSCManagerW(None, None, SC_MANAGER_CONNECT).map_err(Problem::failed)?);
            OpenServiceW(manager.0, &HSTRING::from(name), access).map(Self).map_err(Problem::failed)
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        // SAFETY: Windows gave us the handle, and it is closed only here.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

fn firewall_policy() -> Result<INetFwPolicy2, Problem> {
    static COM: OnceLock<bool> = OnceLock::new();
    // SAFETY: this keeps COM running until the program ends, so that any thread
    // can use it.
    if !COM.get_or_init(|| unsafe { CoIncrementMTAUsage() }.is_ok()) {
        return Err(Problem::failed("Windows' COM didn't start"));
    }
    // SAFETY: COM is running.
    unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }.map_err(Problem::failed)
}

fn hive(place: Place) -> &'static Key {
    match place.hive {
        Hive::LocalMachine => LOCAL_MACHINE,
        Hive::CurrentUser => CURRENT_USER,
    }
}

/// Turns "not there" into `None`.
fn optional<T>(result: windows_registry::Result<T>) -> Result<Option<T>, Problem> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error)
            if [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND]
                .iter()
                .any(|code| error.code() == code.to_hresult()) =>
        {
            Ok(None)
        }
        Err(error) => Err(Problem::failed(error)),
    }
}
