//! State that has to outlive one request. `alder ui` is one long process and keeps it in memory.
//! The browser build starts a new process for every request, so it names a folder in
//! `ALDER_STATE_DIR` and the state is also kept in files there.
use serde::{de::DeserializeOwned, Serialize};
use std::path::PathBuf;

fn file(name: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("ALDER_STATE_DIR")?).join(name))
}

/// The saved value, or `None` on the desktop, on first use, or if the file cannot be read.
pub(crate) fn load<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_slice(&std::fs::read(file(name)?).ok()?).ok()
}

/// Keep `value` for the next request. Does nothing on the desktop.
pub(crate) fn save<T: Serialize>(name: &str, value: &T) {
    let Some(f) = file(name) else { return };
    if let (Some(dir), Ok(bytes)) = (f.parent(), serde_json::to_vec(value)) {
        let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&f, bytes));
    }
}

/// Where the input files of one analysis run are written. The browser build has no temporary
/// folder, so it uses the state folder.
pub(crate) fn scratch_dir() -> PathBuf {
    std::env::var_os("ALDER_STATE_DIR").map_or_else(std::env::temp_dir, PathBuf::from)
}
