//! Private directory permissions (0o700), symlink guards, and safe legacy directory migration (TASK-0004).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MigrationOutcome {
    AlreadyScoped,
    MigratedFiles(usize),
    DestinationNotEmptyPreserved,
}

#[derive(Debug)]
pub enum DirError {
    SymlinkDetected(PathBuf),
    InvalidAccountId,
    Io(io::Error),
}

impl From<io::Error> for DirError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

/// Validates account namespace id (`^[a-zA-Z0-9._-]{1,64}$`, never `.` or `..`).
pub fn validate_account_id(id: &str) -> Result<(), DirError> {
    if id.is_empty()
        || id.len() > 64
        || id == "."
        || id == ".."
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(DirError::InvalidAccountId);
    }
    Ok(())
}

/// Ensures every component under `path` that exists is not a symlink and sets owner-only `0o700` on dir.
pub fn ensure_private_dir(path: &Path) -> Result<(), DirError> {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(DirError::SymlinkDetected(path.to_path_buf()));
        }
    } else {
        fs::create_dir_all(path)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Checks that `file` itself and its parent directory are not symlinks before opening SQLite/AEAD state.
pub fn reject_symlink(file: &Path) -> Result<(), DirError> {
    if let Some(parent) = file.parent()
        && let Ok(meta) = fs::symlink_metadata(parent)
        && meta.file_type().is_symlink()
    {
        return Err(DirError::SymlinkDetected(parent.to_path_buf()));
    }
    if let Ok(meta) = fs::symlink_metadata(file)
        && meta.file_type().is_symlink()
    {
        return Err(DirError::SymlinkDetected(file.to_path_buf()));
    }
    Ok(())
}

/// Migrates legacy unscoped top-level store files (`session.sqlite`, `archive.sqlite`, `settings.json`, etc.)
/// into `<root>/accounts/<account_id>/` without clobbering existing files or following symlinks.
pub fn migrate_legacy_account_dir(
    root: &Path,
    account_id: &str,
) -> Result<MigrationOutcome, DirError> {
    validate_account_id(account_id)?;
    ensure_private_dir(root)?;
    let accounts_root = root.join("accounts");
    ensure_private_dir(&accounts_root)?;
    let target = accounts_root.join(account_id);
    ensure_private_dir(&target)?;

    let mut target_has_files = false;
    for entry in fs::read_dir(&target)? {
        let entry = entry?;
        if entry.file_name() != "." && entry.file_name() != ".." {
            target_has_files = true;
            break;
        }
    }

    let legacy_names = [
        "session.sqlite",
        "session.sqlite-wal",
        "session.sqlite-shm",
        "archive.sqlite",
        "archive.sqlite-wal",
        "archive.sqlite-shm",
        "zfl-personal-archive.sqlite",
        "zfl-personal-archive.sqlite-wal",
        "zfl-personal-archive.sqlite-shm",
        "settings.json",
    ];
    let present_legacy: Vec<PathBuf> = legacy_names
        .iter()
        .map(|name| root.join(name))
        .filter(|p| fs::symlink_metadata(p).is_ok())
        .collect();

    if present_legacy.is_empty() {
        return Ok(MigrationOutcome::AlreadyScoped);
    }
    if target_has_files {
        return Ok(MigrationOutcome::DestinationNotEmptyPreserved);
    }

    let mut moved = 0usize;
    for src in present_legacy {
        let meta = fs::symlink_metadata(&src)?;
        if meta.file_type().is_symlink() {
            return Err(DirError::SymlinkDetected(src));
        }
        let name = src.file_name().ok_or(DirError::InvalidAccountId)?;
        let dst = target.join(name);
        reject_symlink(&dst)?;
        fs::rename(&src, &dst)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(0o600));
        }
        moved += 1;
    }
    Ok(MigrationOutcome::MigratedFiles(moved))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("zfl-dir-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn migrates_legacy_files_with_0700_and_never_clobbers() {
        let root = temp_dir("mig");
        fs::write(root.join("session.sqlite"), b"s").unwrap();
        fs::write(root.join("archive.sqlite"), b"a").unwrap();

        let res = migrate_legacy_account_dir(&root, "acct_1").unwrap();
        assert_eq!(res, MigrationOutcome::MigratedFiles(2));
        assert!(root.join("accounts/acct_1/session.sqlite").exists());
        assert!(!root.join("session.sqlite").exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(root.join("accounts/acct_1")).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700);
        }

        // Second file dropped in root when destination already non-empty must NOT clobber destination.
        fs::write(root.join("session.sqlite"), b"stale").unwrap();
        let res2 = migrate_legacy_account_dir(&root, "acct_1").unwrap();
        assert_eq!(res2, MigrationOutcome::DestinationNotEmptyPreserved);
        assert_eq!(fs::read(root.join("accounts/acct_1/session.sqlite")).unwrap(), b"s");
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_in_migration_or_open_path_is_rejected() {
        let root = temp_dir("sym");
        let victim = root.join("victim.txt");
        fs::write(&victim, b"secret").unwrap();
        std::os::unix::fs::symlink(&victim, root.join("session.sqlite")).unwrap();
        assert!(matches!(
            migrate_legacy_account_dir(&root, "acct_1"),
            Err(DirError::SymlinkDetected(_))
        ));
        assert!(matches!(
            reject_symlink(&root.join("session.sqlite")),
            Err(DirError::SymlinkDetected(_))
        ));
        let _ = fs::remove_dir_all(&root);
    }
}
