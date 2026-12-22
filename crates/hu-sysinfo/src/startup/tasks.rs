//! Startup folders and scheduled tasks, straight from Windows.
#![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::TaskScheduler::{
    IExecAction, IRegisteredTask, ITaskFolder, ITaskService, TASK_ACTION_EXEC, TASK_ENUM_HIDDEN,
    TASK_TRIGGER_BOOT, TASK_TRIGGER_LOGON, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonStartup, FOLDERID_Startup, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath,
};
use windows::core::{BSTR, GUID, Interface, Result};

use super::{Folders, Item, Source};
use crate::probe::{Read, ReadError};

pub(super) fn startup_folders() -> Folders {
    Folders { user: known_folder(&FOLDERID_Startup), pc: known_folder(&FOLDERID_CommonStartup) }
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows returns a null-terminated string that we copy and then
    // free exactly once.
    unsafe {
        let text = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let path = PathBuf::from(OsString::from_wide(text.as_wide()));
        CoTaskMemFree(Some(text.0.cast()));
        Some(path)
    }
}

/// Tasks that run at start or sign-in, other than Windows' own.
pub(super) fn at_sign_in() -> Read<Vec<Item>> {
    crate::probe::use_com()?;
    let mut items = Vec::new();
    // SAFETY: COM is running; every pointer comes from Windows and is held by
    // a type that releases it.
    unsafe {
        let service: ITaskService =
            CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(failure)?;
        let this_pc = VARIANT::default();
        service.Connect(&this_pc, &this_pc, &this_pc, &this_pc).map_err(failure)?;
        let root = service.GetFolder(&BSTR::from("\\")).map_err(failure)?;
        collect(&root, &mut items).map_err(failure)?;
    }
    Ok(items)
}

/// # Safety
/// COM must be running on this thread.
unsafe fn collect(folder: &ITaskFolder, items: &mut Vec<Item>) -> Result<()> {
    // SAFETY: as above. Collections in this API count from 1.
    unsafe {
        let tasks = folder.GetTasks(TASK_ENUM_HIDDEN.0)?;
        for index in 1..=tasks.Count()? {
            // A task whose definition can't be read is left out rather than
            // stopping the whole list.
            if let Ok(Some(item)) = tasks.get_Item(&VARIANT::from(index)).and_then(|t| read(&t)) {
                items.push(item);
            }
        }
        let folders = folder.GetFolders(0)?;
        for index in 1..=folders.Count()? {
            let below = folders.get_Item(&VARIANT::from(index))?;
            if !below.Path()?.to_string().eq_ignore_ascii_case(r"\Microsoft\Windows") {
                collect(&below, items)?;
            }
        }
    }
    Ok(())
}

/// # Safety
/// COM must be running on this thread.
unsafe fn read(task: &IRegisteredTask) -> Result<Option<Item>> {
    // SAFETY: as above.
    unsafe {
        let definition = task.Definition()?;
        let triggers = definition.Triggers()?;
        let mut count = 0;
        triggers.Count(&mut count)?;
        let mut at_sign_in = false;
        for index in 1..=count {
            let mut kind = Default::default();
            triggers.get_Item(index)?.Type(&mut kind)?;
            at_sign_in |= kind == TASK_TRIGGER_LOGON || kind == TASK_TRIGGER_BOOT;
        }
        if !at_sign_in {
            return Ok(None);
        }
        let actions = definition.Actions()?;
        let mut count = 0;
        actions.Count(&mut count)?;
        let mut command = String::new();
        for index in 1..=count {
            let action = actions.get_Item(index)?;
            let mut kind = Default::default();
            action.Type(&mut kind)?;
            if kind == TASK_ACTION_EXEC {
                let mut path = BSTR::new();
                action.cast::<IExecAction>()?.Path(&mut path)?;
                command = path.to_string();
                break;
            }
        }
        Ok(Some(Item {
            source: Source::Task,
            name: task.Path()?.to_string(),
            command,
            enabled: task.Enabled()?.as_bool(),
            needs_admin: true,
            slowed_by_ms: None,
        }))
    }
}

fn failure(error: windows::core::Error) -> ReadError {
    crate::probe::failure(error)
}
