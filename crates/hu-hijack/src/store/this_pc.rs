use std::io;
use std::path::PathBuf;

use hu_fix::Problem;
use hu_sysinfo::Hive;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type};

use super::{Data, Store};

pub(super) struct ThisPc;

impl Store for ThisPc {
    fn values(&self, hive: Hive, key: &str) -> Result<Vec<(String, Data)>, Problem> {
        let Some(key) = optional(root(hive)?.open(key))? else { return Ok(Vec::new()) };
        let values = key.values().map_err(Problem::failed)?;
        Ok(values
            .map(|(name, value)| {
                let bytes: &[u8] = &value;
                let other = || Data::Other { kind: value.ty().into(), bytes: bytes.to_vec() };
                let data = match value.ty() {
                    Type::U32 => {
                        u32::try_from(value.clone()).map_or_else(|_| other(), Data::Number)
                    }
                    Type::String => {
                        String::try_from(value.clone()).map_or_else(|_| other(), Data::Text)
                    }
                    _ => other(),
                };
                (name, data)
            })
            .collect())
    }

    fn set(&self, hive: Hive, key: &str, name: &str, data: Option<&Data>) -> Result<(), Problem> {
        let Some(data) = data else {
            let open = root(hive)?.options().read().write().open(key);
            let Some(key) = optional(open)? else { return Ok(()) };
            return optional(key.remove_value(name)).map(drop);
        };
        let key = root(hive)?.create(key).map_err(Problem::failed)?;
        match data {
            Data::Number(number) => key.set_u32(name, *number),
            Data::Text(text) => key.set_string(name, text),
            Data::Other { kind, bytes } => key.set_bytes(name, Type::from(*kind), bytes),
        }
        .map_err(Problem::failed)
    }

    fn hosts(&self) -> Result<PathBuf, Problem> {
        let windows = std::env::var_os("SystemRoot").ok_or(Problem::Unsupported)?;
        Ok(PathBuf::from(windows).join(r"System32\drivers\etc\hosts"))
    }
}

fn root(hive: Hive) -> Result<&'static Key, Problem> {
    match hive {
        Hive::LocalMachine => Ok(LOCAL_MACHINE),
        Hive::CurrentUser => Ok(CURRENT_USER),
        #[allow(unreachable_patterns)]
        _ => Err(Problem::Unsupported),
    }
}

/// A key or value that isn't there is not a problem.
fn optional<T>(result: windows_registry::Result<T>) -> Result<Option<T>, Problem> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) => match io::Error::from(error.clone()).kind() {
            io::ErrorKind::NotFound => Ok(None),
            io::ErrorKind::PermissionDenied => Err(Problem::NotAllowed),
            _ => Err(Problem::failed(error)),
        },
    }
}
