//! Helpers for integration tests that must not see the real environment of the machine.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

/// A scratch directory under the system temp dir, removed on drop (also when a test fails).
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("ff-cli-{name}-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Removes every variable that selects the data path, the config file or the editor and points `HOME` at
/// `home`, so the environment of the machine never leaks into the child process.
pub fn isolate_environment(command: &mut Command, home: &Path) {
    for name in [
        "PHRASEFORGE_PATH",
        "FF_CONFIG",
        "XDG_CONFIG_HOME",
        "APPDATA",
        "FF_EDITOR",
        "VISUAL",
        "EDITOR",
    ] {
        command.env_remove(name);
    }
    command.env("HOME", home);
}
