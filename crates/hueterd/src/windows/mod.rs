//! The service on Windows.

mod folder;

use std::ffi::OsString;
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use hu_fix::{Engine, Journal};
use hu_ipc::{Client, Service, Ticket};
use tokio::sync::Notify;
use windows_service::service::{
    ServiceAccess, ServiceAction, ServiceActionType, ServiceControl, ServiceControlAccept,
    ServiceErrorControl, ServiceExitCode, ServiceFailureActions, ServiceFailureResetPeriod,
    ServiceInfo, ServiceStartType, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_service::{define_windows_service, service_dispatcher};

use crate::Outcome;

const NAME: &str = "hueterd";
const TITLE: &str = "Hueter Home service";
const ABOUT: &str = "Makes the changes to this PC that you approve in Hueter Home, and keeps the way back. Without it, Hueter Home can still check this PC.";

const ERROR_SERVICE_DOES_NOT_EXIST: i32 = 1060;
const ERROR_SERVICE_NOT_ACTIVE: i32 = 1062;
const ERROR_SERVICE_ALREADY_RUNNING: i32 = 1056;

define_windows_service!(ffi_service_main, service_main);

pub fn run() -> Outcome {
    Ok(service_dispatcher::start(NAME, ffi_service_main)?)
}

fn service_main(_: Vec<OsString>) {
    let stop = Arc::new(Notify::new());
    let on_event = {
        let stop = Arc::clone(&stop);
        move |event| match event {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                stop.notify_one();
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        }
    };
    // Without a handle there is nobody to tell.
    let Ok(handle) = service_control_handler::register(NAME, on_event) else { return };
    let status = |state, exit_code| ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: if state == ServiceState::Running {
            ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
        } else {
            ServiceControlAccept::empty()
        },
        exit_code: ServiceExitCode::Win32(exit_code),
        checkpoint: 0,
        wait_hint: Duration::from_secs(10),
        process_id: None,
    };
    let _ = handle.set_service_status(status(ServiceState::StartPending, 0));
    let ready = || {
        let _ = handle.set_service_status(status(ServiceState::Running, 0));
    };
    let code = match answer_requests(&stop, ready) {
        Ok(()) => 0,
        Err(error) => error.raw_os_error().unwrap_or(1).unsigned_abs(),
    };
    let _ = handle.set_service_status(status(ServiceState::Stopped, code));
}

fn answer_requests(stop: &Notify, ready: impl FnOnce()) -> io::Result<()> {
    let undo = folder::data()?.join("undo");
    folder::make_private(&folder::data()?)?;
    std::fs::create_dir_all(&undo)?;
    let engine = Engine::new(crate::actions(), Journal::open(undo)?);
    // A change that can't be sorted out now is still in the history.
    let _ = engine.recover();
    let service = Arc::new(Service::new(engine, env!("CARGO_PKG_VERSION")));
    let runtime =
        tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    let result = runtime.block_on(async {
        ready();
        hu_ipc::listen(service, stop.notified()).await
    });
    // A change that is being made gets time to finish or to be put back.
    runtime.shutdown_timeout(Duration::from_secs(20));
    result
}

/// Registers the service with Windows and starts it. If it is there already, it
/// is brought up to date.
pub fn install() -> Outcome {
    let program = std::env::current_exe()?;
    if !folder::is_in_program_files(&program)? {
        return Err("the service only runs from the Program Files folder, where other programs can't replace it".into());
    }
    folder::make_private(&folder::data()?)?;
    let info = ServiceInfo {
        name: NAME.into(),
        display_name: TITLE.into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: program,
        launch_arguments: vec!["run".into()],
        dependencies: vec![],
        account_name: None, // the system
        account_password: None,
    };
    let access = ServiceAccess::CHANGE_CONFIG | ServiceAccess::START;
    let manager = ServiceManager::local_computer(
        None::<&str>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )?;
    let service = match manager.open_service(NAME, access) {
        Ok(service) => {
            service.change_config(&info)?;
            service
        }
        Err(error) if code(&error) == Some(ERROR_SERVICE_DOES_NOT_EXIST) => {
            manager.create_service(&info, access)?
        }
        Err(error) => return Err(error.into()),
    };
    service.set_description(ABOUT)?;
    let restart = |seconds| ServiceAction {
        action_type: ServiceActionType::Restart,
        delay: Duration::from_secs(seconds),
    };
    service.update_failure_actions(ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(24 * 60 * 60)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![restart(5), restart(60), restart(600)]),
    })?;
    match service.start::<&str>(&[]) {
        Err(error) if code(&error) != Some(ERROR_SERVICE_ALREADY_RUNNING) => Err(error.into()),
        _ => Ok(()),
    }
}

/// Stops the service and takes it out. The undo history stays.
pub fn uninstall() -> Outcome {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let access = ServiceAccess::STOP | ServiceAccess::QUERY_STATUS | ServiceAccess::DELETE;
    let service = match manager.open_service(NAME, access) {
        Err(error) if code(&error) == Some(ERROR_SERVICE_DOES_NOT_EXIST) => return Ok(()),
        other => other?,
    };
    match service.stop() {
        Err(error) if code(&error) != Some(ERROR_SERVICE_NOT_ACTIVE) => return Err(error.into()),
        _ => {}
    }
    let start = Instant::now();
    while service.query_status()?.current_state != ServiceState::Stopped {
        if start.elapsed() > Duration::from_secs(30) {
            return Err("the service didn't stop".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(service.delete()?)
}

fn code(error: &windows_service::Error) -> Option<i32> {
    match error {
        windows_service::Error::Winapi(error) => error.raw_os_error(),
        _ => None,
    }
}

pub fn approve(ticket: &str) -> Outcome {
    Ok(Client.approve(Ticket::try_from(ticket.to_owned())?)?)
}
