//! Atomic `0600` file writes and `0700` parent directory creation.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

pub const PRIVATE_FILE_MODE: u32 = 0o600;
pub const PRIVATE_DIR_MODE: u32 = 0o700;

/// Atomically write `data` to `path` with mode `0600` regardless of process umask.
pub fn write_private_bytes(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    if !parent.as_os_str().is_empty() && !parent.exists() {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        builder.mode(PRIVATE_DIR_MODE);
        builder.create(parent)?;
    }

    let mut rand_bytes = [0u8; 8];
    getrandom::getrandom(&mut rand_bytes).map_err(|e| io::Error::other(e.to_string()))?;
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("mapping");
    let tmp_name = format!(".{stem}.{}.tmp", hex::encode(rand_bytes));
    let tmp_path = parent.join(tmp_name);

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    opts.mode(PRIVATE_FILE_MODE);

    let result = (|| -> io::Result<()> {
        let mut file = opts.open(&tmp_path)?;
        #[cfg(unix)]
        {
            file.set_permissions(fs::Permissions::from_mode(PRIVATE_FILE_MODE))?;
        }
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp_path, path)?;
        #[cfg(unix)]
        {
            fs::set_permissions(path, fs::Permissions::from_mode(PRIVATE_FILE_MODE))?;
        }
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    result
}
