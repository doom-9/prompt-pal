//! Files that survive a crash and are never lost to a parse error.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::Utc;

/// Who may read a file this app writes (Unix only; elsewhere the user's
/// profile folder already restricts it).
#[derive(Clone, Copy, PartialEq)]
pub enum Access {
    /// As the file it replaces, or the system's default.
    Default,
    /// The user only: the file holds secrets.
    Private,
}

/// Replaces `path` in one step, making its folder if needed.
pub fn write_atomic(path: &Path, bytes: &[u8], access: Access) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = with_suffix(path, &format!(".{}.tmp", uuid::Uuid::new_v4().simple()));
    let written = write_temp(&temp, path, bytes, access).and_then(|()| fs::rename(&temp, path));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

fn write_temp(temp: &Path, target: &Path, bytes: &[u8], access: Access) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if access == Access::Private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(temp)?;
    if access == Access::Default
        && let Ok(existing) = fs::metadata(target)
    {
        file.set_permissions(existing.permissions())?;
    }
    file.write_all(bytes)?;
    file.sync_all()
}

/// Moves an unreadable file aside, to `<name>.<seconds>.bak`.
pub fn back_up(path: &Path) -> io::Result<PathBuf> {
    let backup = with_suffix(path, &format!(".{}.bak", Utc::now().timestamp()));
    fs::rename(path, &backup)?;
    Ok(backup)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path.file_name().unwrap_or_default());
    name.push(suffix);
    path.with_file_name(name)
}
