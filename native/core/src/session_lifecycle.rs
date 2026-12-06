//! Generation-guarded reconnect/action queue, pairing code invalidation, and non-destructive
//! atomic session quarantine (TASK-0005 / TASK-0007 / DEF-0002 / DEF-0016 / DEF-0059 / DEF-0060).

use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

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
            let mut prefix = [0;16];
            if fs::File::open(path).and_then(|mut file| file.read_exact(&mut prefix)).is_ok()
                && &prefix == b"SQLite format 3\0" {
                SessionProbe::ValidProvisioned
            } else {
                SessionProbe::CorruptOrIncomplete
            }
        }
    }
}

pub(crate) fn quarantine_destination(session_db: &Path, stamp: u64) -> Result<PathBuf, &'static str> {
    if !session_db.is_absolute() || session_db.file_name().and_then(|name|name.to_str()).is_none()
        || session_db.components().any(|part| matches!(part, Component::ParentDir)) || stamp==0 {
        return Err("invalid session path or quarantine identifier");
    }
    Ok(session_db.parent().ok_or("missing parent directory")?.join(format!("quarantine-{stamp}")))
}

/// Move the stopped session and its sidecars into a new private directory.
/// Preflight the complete file set and roll back completed renames on an I/O failure.
pub fn quarantine_session_atomic(session_db: &Path, stamp: u64) -> Result<PathBuf, &'static str> {
    let destination = quarantine_destination(session_db,stamp)?;
    let parent = session_db.parent().ok_or("missing parent directory")?;
    let directory = fs::symlink_metadata(parent).map_err(|_|"missing session directory")?;
    if !directory.is_dir() {
        return Err("unsafe session directory");
    }
    let filename = session_db.file_name().and_then(|name|name.to_str()).ok_or("invalid session name")?;
    let mut files=Vec::with_capacity(4);
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let name = format!("{filename}{suffix}");
        let source = parent.join(&name);
        match fs::symlink_metadata(&source) {
            Ok(metadata) if metadata.is_file() => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    if metadata.nlink()!=1 || metadata.uid()!=directory.uid() {
                        return Err("unsafe session file ownership");
                    }
                }
                files.push((source,destination.join(&name)));
            }
            Err(error) if error.kind()==ErrorKind::NotFound => {}
            _ => return Err("unsafe or unreadable session file"),
        }
    }
    if files.is_empty() {
        return Err("no session files present to quarantine");
    }
    let mut builder=fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&destination).map_err(|_|"private quarantine directory unavailable")?;
    for (index,(source,target)) in files.iter().enumerate(){
        if fs::rename(source,target).is_err(){
            let mut restored=true;
            for (original,quarantined) in files[..index].iter().rev(){
                restored &= fs::rename(quarantined,original).is_ok();
            }
            if restored {
                let _=fs::remove_dir(&destination);
                return Err("session files could not be moved");
            }
            return Err("session files preserved in quarantine after rollback failure");
        }
    }
    Ok(destination)
}

/// Cold-start and lifecycle connection state machine (A14-003).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColdStartState {
    AppLocked,
    ServerConfirmedUnlink,
    IncompleteOrCorrupt,
    Unlinked,
    StoredLinked,
    DisconnectedLinked,
    Reconnecting,
    NetworkUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ColdStartInput {
    pub app_locked: bool,
    pub session_status: i32,
    #[serde(default)]
    pub server_unlinked: bool,
    #[serde(default)]
    pub network_unavailable: bool,
    #[serde(default)]
    pub reconnecting: bool,
    #[serde(default)]
    pub auto_connect_authorized: bool,
    #[serde(default)]
    pub direct_consent: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ColdStartDecision {
    pub state: ColdStartState,
    pub restore_history: bool,
    pub auto_connect: bool,
    pub allow_direct: bool,
    pub can_reconnect: bool,
    pub requires_quarantine: bool,
    pub status_text: String,
}

pub fn evaluate_cold_start(input: &ColdStartInput) -> ColdStartDecision {
    if input.app_locked {
        return ColdStartDecision {
            state: ColdStartState::AppLocked,
            restore_history: false,
            auto_connect: false,
            allow_direct: false,
            can_reconnect: false,
            requires_quarantine: false,
            status_text: "Application locked — unlock to restore session".to_owned(),
        };
    }
    if input.server_unlinked {
        return ColdStartDecision {
            state: ColdStartState::ServerConfirmedUnlink,
            restore_history: false,
            auto_connect: false,
            allow_direct: false,
            can_reconnect: false,
            requires_quarantine: input.session_status != 0,
            status_text: "Session unlinked by WhatsApp — Quarantine & Reset to link again".to_owned(),
        };
    }
    if input.session_status == 2 || input.session_status < 0 {
        return ColdStartDecision {
            state: ColdStartState::IncompleteOrCorrupt,
            restore_history: false,
            auto_connect: false,
            allow_direct: false,
            can_reconnect: false,
            requires_quarantine: true,
            status_text: "Session incomplete or corrupt — Quarantine & Reset to link again".to_owned(),
        };
    }
    if input.session_status != 1 {
        return ColdStartDecision {
            state: ColdStartState::Unlinked,
            restore_history: false,
            auto_connect: false,
            allow_direct: false,
            can_reconnect: false,
            requires_quarantine: false,
            status_text: "Not linked — open Account to link this iPad".to_owned(),
        };
    }
    let allow_direct = input.direct_consent;
    if input.reconnecting {
        return ColdStartDecision {
            state: ColdStartState::Reconnecting,
            restore_history: true,
            auto_connect: false,
            allow_direct,
            can_reconnect: false,
            requires_quarantine: false,
            status_text: "Reconnecting…".to_owned(),
        };
    }
    if input.network_unavailable {
        return ColdStartDecision {
            state: ColdStartState::NetworkUnavailable,
            restore_history: true,
            auto_connect: false,
            allow_direct,
            can_reconnect: true,
            requires_quarantine: false,
            status_text: "Network unavailable — tap Reconnect when online".to_owned(),
        };
    }
    if input.auto_connect_authorized {
        return ColdStartDecision {
            state: ColdStartState::StoredLinked,
            restore_history: true,
            auto_connect: true,
            allow_direct,
            can_reconnect: true,
            requires_quarantine: false,
            status_text: "Restoring session & connecting…".to_owned(),
        };
    }
    ColdStartDecision {
        state: ColdStartState::DisconnectedLinked,
        restore_history: true,
        auto_connect: false,
        allow_direct,
        can_reconnect: true,
        requires_quarantine: false,
        status_text: "Session saved — tap Reconnect to connect".to_owned(),
    }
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

    #[cfg(unix)]
    #[test]
    fn quarantine_c99_preflight_and_unsafe_sidecar_keep_original_files() {
        use crate::ffi::zfl_core_quarantine_session_atomic;
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("zfl-quarantine-preflight-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let db=dir.join("session.sqlite");
        let wal=dir.join("session.sqlite-wal");
        let journal=dir.join("session.sqlite-journal");
        fs::write(&db,b"original database").unwrap();
        fs::write(&wal,b"original wal").unwrap();
        let path=db.to_str().unwrap().as_bytes();
        let mut written=0;
        let mut small=[0u8;2];
        let rc=unsafe {zfl_core_quarantine_session_atomic(path.as_ptr(),path.len() as u32,42,
            small.as_mut_ptr(),small.len() as u32,&mut written)};
        assert_eq!(rc,2);
        assert!(written>2);
        assert!(!dir.join("quarantine-42").exists());
        symlink(&db,&journal).unwrap();
        let mut output=[0u8;1024];
        let rc=unsafe {zfl_core_quarantine_session_atomic(path.as_ptr(),path.len() as u32,42,
            output.as_mut_ptr(),output.len() as u32,&mut written)};
        assert_eq!(rc,1);
        assert_eq!(written,0);
        assert_eq!(fs::read(&db).unwrap(),b"original database");
        assert_eq!(fs::read(&wal).unwrap(),b"original wal");
        assert!(!dir.join("quarantine-42").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cold_start_state_machine_covers_all_eight_states() {
        let base = ColdStartInput {
            app_locked: false,
            session_status: 1,
            server_unlinked: false,
            network_unavailable: false,
            reconnecting: false,
            auto_connect_authorized: false,
            direct_consent: false,
        };
        // 1. AppLocked blocks restore and auto-connect
        let locked = evaluate_cold_start(&ColdStartInput { app_locked: true, auto_connect_authorized: true, direct_consent: true, ..base });
        assert_eq!(locked.state, ColdStartState::AppLocked);
        assert!(!locked.restore_history && !locked.auto_connect && !locked.allow_direct);

        // 2. ServerConfirmedUnlink refuses auto-connect and requires quarantine
        let unlinked_srv = evaluate_cold_start(&ColdStartInput { server_unlinked: true, auto_connect_authorized: true, ..base });
        assert_eq!(unlinked_srv.state, ColdStartState::ServerConfirmedUnlink);
        assert!(!unlinked_srv.auto_connect && unlinked_srv.requires_quarantine);

        // 3. IncompleteOrCorrupt (status 2 or -2)
        for bad_st in [2, -2] {
            let corrupt = evaluate_cold_start(&ColdStartInput { session_status: bad_st, auto_connect_authorized: true, ..base });
            assert_eq!(corrupt.state, ColdStartState::IncompleteOrCorrupt);
            assert!(!corrupt.restore_history && !corrupt.auto_connect && corrupt.requires_quarantine);
        }

        // 4. Unlinked (status 0)
        let unlinked = evaluate_cold_start(&ColdStartInput { session_status: 0, auto_connect_authorized: true, ..base });
        assert_eq!(unlinked.state, ColdStartState::Unlinked);
        assert!(!unlinked.restore_history && !unlinked.auto_connect && !unlinked.requires_quarantine);

        // 5. StoredLinked with explicit auto_connect_authorized + direct_consent preserved (never fabricated)
        let stored_auto = evaluate_cold_start(&ColdStartInput { auto_connect_authorized: true, direct_consent: true, ..base });
        assert_eq!(stored_auto.state, ColdStartState::StoredLinked);
        assert!(stored_auto.restore_history && stored_auto.auto_connect && stored_auto.allow_direct);

        // 6. DisconnectedLinked (manual policy, no silent direct_consent grant)
        let disc = evaluate_cold_start(&base);
        assert_eq!(disc.state, ColdStartState::DisconnectedLinked);
        assert!(disc.restore_history && !disc.auto_connect && !disc.allow_direct && disc.can_reconnect);

        // 7. Reconnecting
        let reconn = evaluate_cold_start(&ColdStartInput { reconnecting: true, auto_connect_authorized: true, ..base });
        assert_eq!(reconn.state, ColdStartState::Reconnecting);
        assert!(reconn.restore_history && !reconn.auto_connect);

        // 8. NetworkUnavailable
        let net = evaluate_cold_start(&ColdStartInput { network_unavailable: true, auto_connect_authorized: true, ..base });
        assert_eq!(net.state, ColdStartState::NetworkUnavailable);
        assert!(net.restore_history && !net.auto_connect && net.can_reconnect);
    }
}
