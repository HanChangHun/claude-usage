//! Finding and starting the command line tools that the Codex and Antigravity
//! limits are read with.

use std::{ffi::OsString, path::PathBuf, process::Stdio};
use tokio::process::Command;

/// Where to look for a tool: the folders of `PATH`, then `extra`.
pub fn folders(path: Option<OsString>, extra: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    std::env::split_paths(&path.unwrap_or_default())
        .chain(extra)
        // An empty or relative entry would mean the current folder.
        .filter(|folder| folder.is_absolute())
        .collect()
}

/// Runs without a window, lets its output be read, and does not outlive the
/// refresh that started it.
pub fn hidden(program: PathBuf) -> Command {
    let mut command = Command::new(program);
    command.stdout(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_folder_is_not_searched() {
        let here = env!("CARGO_MANIFEST_DIR");
        let path = std::env::join_paths(["", ".", "src", here, ""]).unwrap();
        let found = folders(Some(path), Some("npm".into()));
        assert_eq!(found, [PathBuf::from(here)]);
        assert!(folders(None, None).is_empty());
    }
}
