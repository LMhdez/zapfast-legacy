//! Generation-guarded reconnect/action queue, pairing code invalidation, and non-destructive
//! atomic session quarantine (TASK-0005 / TASK-0007 / DEF-0002 / DEF-0016 / DEF-0059 / DEF-0060).

use std::fs;
use std::path::{Path, PathBuf};

/// Invalidates pairing codes on timeout (180s), retirement/replacement, or stream error 515 reconnect (DEF-0016).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairingState {
    Idle,
    ShowingQR {
        ref_token: String,
        issued_epoch: u64,
    },
    ShowingPhoneCode {
        code: String,
        issued_epoch: u64,
        expires_at_epoch: u64,
    },
    PostPair515Reconnecting,
    Connected,
    Failed {
        reason: String,
        retryable: bool,
    },
}

impl PairingState {
    pub fn issue_phone_code(code: &str, now_epoch: u64) -> Option<Self> {
        let clean: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if clean.len() != 8 {
            return None;
        }
        Some(Self::ShowingPhoneCode {
            code: clean,
            issued_epoch: now_epoch,
            expires_at_epoch: now_epoch.saturating_add(180),
        })
    }

    pub fn active_code(&self, now_epoch: u64) -> Option<&str> {
        match self {
            Self::ShowingPhoneCode {
                code,
                expires_at_epoch,
                ..
            } if now_epoch < *expires_at_epoch => Some(code.as_str()),
            _ => None,
        }
    }

    pub fn retire(&mut self) {
        *self = Self::Idle;
    }

    pub fn on_stream_515(&mut self) {
        *self = Self::PostPair515Reconnecting;
    }

    pub fn on_connected(&mut self) {
        *self = Self::Connected;
    }
}

/// Generation-guarded reconnect & action queue preventing stale commands from executing across
/// background/foreground transitions or account switches (DEF-0059).
#[derive(Debug)]
pub struct ReconnectActionQueue {
    generation: u64,
    foreground: bool,
    connected: bool,
    resume_pending: bool,
    queued: Vec<(u64, String)>,
}

impl Default for ReconnectActionQueue {
    fn default() -> Self {
        Self {
            generation: 1,
            foreground: true,
            connected: false,
            resume_pending: false,
            queued: Vec::new(),
        }
    }
}

impl ReconnectActionQueue {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn enqueue(&mut self, action_id: &str) -> u64 {
        let current_gen = self.generation;
        self.queued.push((current_gen, action_id.to_owned()));
        current_gen
    }

    /// Backgrounding bumps generation and preserves seamless-resume eligibility without executing stale blocks.
    pub fn on_background(&mut self, authenticated_session: bool) {
        self.foreground = false;
        self.connected = false;
        self.generation = self.generation.saturating_add(1);
        self.resume_pending = authenticated_session;
        self.queued.retain(|(g, _)| *g == self.generation);
    }

    pub fn on_foreground(&mut self) -> bool {
        self.foreground = true;
        if self.resume_pending {
            self.resume_pending = false;
            true // trigger seamless foreground resume
        } else {
            false
        }
    }

    pub fn on_connected(&mut self) {
        self.connected = true;
    }

    pub fn take_ready_action(&mut self) -> Option<String> {
        if !self.foreground || !self.connected {
            return None;
        }
        while let Some((g, id)) = self.queued.first().cloned() {
            self.queued.remove(0);
            if g == self.generation {
                return Some(id);
            }
        }
        None
    }
}

/// Inspects session SQLite file & checks whether credentials look provisioned (without mutating files).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionProbe {
    EmptyReadyToPair,
    ValidProvisioned,
    CorruptOrIncomplete,
    SymlinkUnsafe,
}

pub fn probe_session_file(path: &Path) -> SessionProbe {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => SessionProbe::EmptyReadyToPair,
        Err(_) => SessionProbe::CorruptOrIncomplete,
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return SessionProbe::SymlinkUnsafe;
            }
            if meta.len() < 4096 {
                return SessionProbe::CorruptOrIncomplete;
            }
            // SQLite header magic check ("SQLite format 3\0")
            match fs::read(path) {
                Ok(bytes) if bytes.len() >= 16 && &bytes[..16] == b"SQLite format 3\0" => {
                    SessionProbe::ValidProvisioned
                }
                _ => SessionProbe::CorruptOrIncomplete,
            }
        }
    }
}

/// Non-destructively moves `session.sqlite` (+ `-wal` / `-shm`) into a timestamped `0700` quarantine dir
/// atomically (`rename`), refusing symlinks and returning the exact quarantine path on success (DEF-0060).
pub fn quarantine_session_atomic(session_db: &Path, stamp: u64) -> Result<PathBuf, &'static str> {
    let parent = session_db.parent().ok_or("missing parent directory")?;
    if let Ok(m) = fs::symlink_metadata(session_db)
        && m.file_type().is_symlink()
    {
        return Err("refusing symlink session path");
    }
    let qdir = parent.join(format!("quarantine-{stamp}"));
    if !qdir.exists() {
        fs::create_dir(&qdir).map_err(|_| "failed creating quarantine dir")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&qdir, fs::Permissions::from_mode(0o700));
        }
    }
    let mut moved_any = false;
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let name = format!(
            "{}{suffix}",
            session_db
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("invalid session name")?
        );
        let src = parent.join(&name);
        if let Ok(m) = fs::symlink_metadata(&src) {
            if m.file_type().is_symlink() {
                return Err("symlink sidecar encountered");
            }
            let dst = qdir.join(&name);
            fs::rename(&src, &dst).map_err(|_| "atomic rename into quarantine failed")?;
            moved_any = true;
        }
    }
    if !moved_any {
        return Err("no session files present to quarantine");
    }
    Ok(qdir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_code_expires_and_retires_explicitly() {
        let mut st = PairingState::issue_phone_code("ABCD-1234", 1000).unwrap();
        assert_eq!(st.active_code(1100), Some("ABCD1234"));
        assert_eq!(st.active_code(1200), None);
        st.retire();
        assert_eq!(st.active_code(1001), None);
        st.on_stream_515();
        assert_eq!(st, PairingState::PostPair515Reconnecting);
    }

    #[test]
    fn generation_guard_drops_stale_queued_actions_across_background() {
        let mut q = ReconnectActionQueue::default();
        q.on_connected();
        let g1 = q.enqueue("stale_send");
        q.on_background(true);
        assert!(q.generation() > g1);
        assert!(q.on_foreground());
        q.on_connected();
        assert_eq!(q.take_ready_action(), None);
        q.enqueue("fresh_send");
        assert_eq!(q.take_ready_action().as_deref(), Some("fresh_send"));
    }

    #[test]
    fn quarantine_moves_session_and_sidecars_atomically() {
        let dir = std::env::temp_dir().join(format!("zfl-quarantine-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let db = dir.join("session.sqlite");
        fs::write(&db, vec![0u8; 64]).unwrap();
        assert_eq!(probe_session_file(&db), SessionProbe::CorruptOrIncomplete);
        fs::write(dir.join("session.sqlite-wal"), b"wal").unwrap();

        let qdir = quarantine_session_atomic(&db, 42).unwrap();
        assert!(!db.exists());
        assert!(qdir.join("session.sqlite").exists());
        assert!(qdir.join("session.sqlite-wal").exists());
        assert_eq!(probe_session_file(&db), SessionProbe::EmptyReadyToPair);
        let _ = fs::remove_dir_all(&dir);
    }
}
