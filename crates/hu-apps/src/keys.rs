//! Registry keys of one app below `HKEY_CURRENT_USER\Software`: copied first,
//! then removed, and written back on undo.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Everything below a key, as raw bytes, so that it comes back exactly.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tree {
    /// Name, Windows' number for the kind of value, and the content in
    /// hexadecimal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<(String, u32, String)>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<String, Tree>,
}

impl Tree {
    /// How many values there are, those of the keys below included.
    pub fn count(&self) -> usize {
        self.values.len() + self.keys.values().map(Self::count).sum::<usize>()
    }

    fn size(&self) -> usize {
        let own: usize = self.values.iter().map(|(name, _, data)| name.len() + data.len()).sum();
        own + self.keys.iter().map(|(name, key)| name.len() + key.size()).sum::<usize>()
    }
}

/// What to write back to undo a removal. Belongs in `UndoRecord::before`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    /// Below `HKEY_CURRENT_USER`, always starting with `Software\`.
    path: String,
    tree: Tree,
}

impl Before {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }
}

/// More than this is kept by no undo list. An app that keeps so much in the
/// registry keeps its key.
const LARGEST: usize = 512 << 10;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error("it's shared with Windows or other apps")]
    Shared,
    #[error("it's too big to keep for undo")]
    TooBig,
    #[error("it's already gone")]
    Gone,
    #[error("something else is in its place by now")]
    Taken,
    #[error("it changed after you saw it")]
    Changed,
    #[error("this only works on Windows")]
    Unsupported,
    #[error("Windows refused: {0}")]
    Failed(String),
}

const SOFTWARE: &str = "Software";

/// The path of an app's key from the names below `Software`.
fn path_of(place: &[String]) -> Result<String, KeyError> {
    let is_plain = |name: &String| !name.is_empty() && !name.contains(['\\', '/', '\0']);
    let is_shared = |name: &String| {
        ["Microsoft", "Classes", "Policies", "Clients", "Wow6432Node", "RegisteredApplications"]
            .iter()
            .any(|shared| shared.eq_ignore_ascii_case(name))
    };
    if place.is_empty() || !place.iter().all(is_plain) || place.first().is_some_and(is_shared) {
        return Err(KeyError::Shared);
    }
    Ok(format!("{SOFTWARE}\\{}", place.join("\\")))
}

/// Copies a key. Changes nothing.
pub fn read(place: &[String]) -> Result<Before, KeyError> {
    let path = path_of(place)?;
    let tree = os::read(&path)?;
    if tree.size() > LARGEST {
        return Err(KeyError::TooBig);
    }
    Ok(Before { path, tree })
}

/// Removes a key that was copied with [`read`], unless it changed since.
pub fn remove(before: &Before) -> Result<(), KeyError> {
    check(before)?;
    if os::read(&before.path)? != before.tree {
        return Err(KeyError::Changed);
    }
    os::remove(&before.path).inspect_err(|_| {
        // Part of it may be gone already. Half a key helps nobody.
        let _ = os::write(&before.path, &before.tree);
    })
}

/// Writes a key back. Never replaces one that is there by now.
pub fn undo(before: &Before) -> Result<(), KeyError> {
    check(before)?;
    match os::read(&before.path) {
        Err(KeyError::Gone) => os::write(&before.path, &before.tree),
        Ok(tree) if tree == before.tree => Ok(()),
        Ok(_) => Err(KeyError::Taken),
        Err(error) => Err(error),
    }
}

/// The record comes from a file, so its path isn't trusted.
fn check(before: &Before) -> Result<(), KeyError> {
    let below = before.path.strip_prefix("Software\\").ok_or(KeyError::Shared)?;
    let place: Vec<String> = below.split('\\').map(str::to_owned).collect();
    path_of(&place).map(|_| ())
}

#[cfg(windows)]
use crate::windows::keys as os;

#[cfg(not(windows))]
mod os {
    use super::{KeyError, Tree};

    pub fn read(_: &str) -> Result<Tree, KeyError> {
        Err(KeyError::Unsupported)
    }
    pub fn remove(_: &str) -> Result<(), KeyError> {
        Err(KeyError::Unsupported)
    }
    pub fn write(_: &str, _: &Tree) -> Result<(), KeyError> {
        Err(KeyError::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn only_an_apps_own_key_has_a_path() {
        assert_eq!(path_of(&place(&["Example", "Paint"])).unwrap(), r"Software\Example\Paint");
        for bad in [
            &[][..],
            &[""],
            &["Microsoft"],
            &["microsoft", "Windows"],
            &["Classes", ".txt"],
            &["Example", ""],
            &[r"Example\..\Microsoft"],
        ] {
            assert_eq!(path_of(&place(bad)), Err(KeyError::Shared), "{bad:?}");
        }
    }

    #[test]
    fn a_tampered_record_writes_nowhere_else() {
        for path in [r"Software\Microsoft\Windows\CurrentVersion\Run", "Environment", "Software"] {
            let before = Before { path: path.to_owned(), tree: Tree::default() };
            assert_eq!(undo(&before), Err(KeyError::Shared), "{path}");
            assert_eq!(remove(&before), Err(KeyError::Shared), "{path}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_key_goes_and_comes_back_exactly() {
        use windows_registry::{CURRENT_USER, Type};
        const TOP: &str = r"Software\HueterKeyTest";
        let _ = CURRENT_USER.remove_tree(TOP);
        let key = CURRENT_USER.create(format!(r"{TOP}\Paint\Brushes")).unwrap();
        key.set_string("", "default").unwrap();
        key.set_u32("size", 7).unwrap();
        key.set_bytes("odd", Type::Other(0x1234), &[1, 2, 3]).unwrap();
        CURRENT_USER
            .create(format!(r"{TOP}\Paint"))
            .unwrap()
            .set_expand_string("p", "%TEMP%")
            .unwrap();

        let here = place(&["HueterKeyTest", "Paint"]);
        let before = read(&here).unwrap();
        assert_eq!(before.tree().count(), 4);
        // Through JSON, the way the undo list keeps it.
        let kept: Before = serde_json::from_str(&serde_json::to_string(&before).unwrap()).unwrap();
        key.set_u32("size", 8).unwrap();
        assert_eq!(remove(&kept), Err(KeyError::Changed));
        key.set_u32("size", 7).unwrap();
        remove(&kept).unwrap();
        assert_eq!(read(&here), Err(KeyError::Gone));
        undo(&kept).unwrap();
        assert_eq!(read(&here).unwrap(), before);
        undo(&kept).unwrap();
        // The old handle points at the removed key; open the one written back.
        let key = CURRENT_USER.create(format!(r"{TOP}\Paint\Brushes")).unwrap();
        key.set_u32("size", 9).unwrap();
        assert_eq!(undo(&kept), Err(KeyError::Taken));
        CURRENT_USER.remove_tree(TOP).unwrap();
    }
}
