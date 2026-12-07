// SPDX-License-Identifier: MPL-2.0

//! Tells whether this is the first applet process of the login session, for clearing
//! timers when they should not outlive a session. The marker lives in
//! `$XDG_RUNTIME_DIR`, which systemd removes when the user's last session ends.

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// True for the first process of a session; creates the marker. Without a runtime
/// directory every process answers no: losing timers is worse than keeping them.
pub fn first_in_session(app_id: &str) -> bool {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .is_some_and(|dir| create_marker(&dir.join(format!("{app_id}.session"))))
}

fn create_marker(path: &Path) -> bool {
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(_) => true,
        Err(err) if err.kind() == ErrorKind::AlreadyExists => false,
        Err(err) => {
            tracing::warn!(%err, "cannot create session marker");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_call_wins() {
        let path = std::env::temp_dir().join(format!("timer-session-{}", std::process::id()));
        assert!(create_marker(&path));
        assert!(!create_marker(&path));
        std::fs::remove_file(path).unwrap();
    }
}
