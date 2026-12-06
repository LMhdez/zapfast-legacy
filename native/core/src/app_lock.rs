//! Salted PBKDF2-HMAC-SHA256 local App Lock & Chat Lock state machine (crmne/zapfast src/app_lock.rs).

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use crate::text_util::{hex, unhex};

pub const MIN_PASSWORD_CHARS: usize = 6;
pub const MAX_PASSWORD_BYTES: usize = 256;
pub const ROUNDS: u32 = 600_000;
const SCHEME: &str = "pbkdf2-sha256";
const FREE_TRIES: u32 = 3;
const MAX_WAIT: Duration = Duration::from_secs(30);

pub fn verifier(password: &str) -> String {
    verifier_with_rounds(password, ROUNDS)
}

pub fn verifier_with_rounds(password: &str, rounds: u32) -> String {
    try_verifier_with_rounds(password, rounds).expect("system RNG unavailable")
}

fn try_verifier_with_rounds(password: &str, rounds: u32) -> Option<String> {
    let rounds = std::num::NonZeroU32::new(rounds.max(1)).expect("at least one round");
    let salt: [u8; 16] = ring::rand::generate(&ring::rand::SystemRandom::new())
        .ok()?
        .expose();
    let mut hash = [0u8; 32];
    ring::pbkdf2::derive(
        ring::pbkdf2::PBKDF2_HMAC_SHA256,
        rounds,
        &salt,
        password.as_bytes(),
        &mut hash,
    );
    Some(format!("{SCHEME}${rounds}${}${}", hex(&salt), hex(&hash)))
}

pub fn verifies(stored: &str, password: &str) -> bool {
    verifies_at_minimum(stored, password, 1)
}

pub fn create_local_verifier(password: &str) -> Option<String> {
    if password.len() > MAX_PASSWORD_BYTES || password.chars().count() < MIN_PASSWORD_CHARS {
        return None;
    }
    try_verifier_with_rounds(password, ROUNDS)
}

pub fn verifies_local(stored: &str, password: &str) -> bool {
    password.len() <= MAX_PASSWORD_BYTES && verifies_at_minimum(stored, password, ROUNDS)
}

fn verifies_at_minimum(stored: &str, password: &str, minimum: u32) -> bool {
    if stored.len() > 128 {
        return false;
    }
    let mut parts = stored.split('$');
    let (Some(SCHEME), Some(rounds), Some(salt), Some(expected), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return false;
    };
    let Some(rounds) = rounds
        .parse::<u32>()
        .ok()
        .filter(|rounds| (minimum..=10 * ROUNDS).contains(rounds))
        .and_then(std::num::NonZeroU32::new)
    else {
        return false;
    };
    let (Some(salt), Some(expected)) = (unhex(salt), unhex(expected)) else {
        return false;
    };
    if salt.len() != 16 || expected.len() != 32 {
        return false;
    }
    ring::pbkdf2::verify(
        ring::pbkdf2::PBKDF2_HMAC_SHA256,
        rounds,
        &salt,
        password.as_bytes(),
        &expected,
    )
    .is_ok()
}

pub fn wait_after(failures: u32) -> Duration {
    match failures.checked_sub(FREE_TRIES) {
        None => Duration::ZERO,
        Some(extra) => Duration::from_secs(1u64 << extra.min(5)).min(MAX_WAIT),
    }
}

pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormMode {
    Set,
    Change,
    TurnOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormError {
    TooShort,
    Mismatch,
    WrongCurrent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub mode: FormMode,
    pub current: String,
    pub new: String,
    pub confirm: String,
    pub error: Option<FormError>,
    pub busy: bool,
}

impl Form {
    pub fn new(mode: FormMode) -> Self {
        Self {
            mode,
            current: String::new(),
            new: String::new(),
            confirm: String::new(),
            error: None,
            busy: false,
        }
    }

    pub fn check(&self) -> Result<(), FormError> {
        if self.mode == FormMode::TurnOff {
            return Ok(());
        }
        if self.new.chars().count() < MIN_PASSWORD_CHARS {
            Err(FormError::TooShort)
        } else if self.new != self.confirm {
            Err(FormError::Mismatch)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Forgetting {
    #[default]
    No,
    Confirming,
    Unlinking,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Unlock(bool),
    WrongCurrent,
    Set(String),
    TurnOff,
}

enum Work {
    Unlock {
        stored: String,
        password: String,
    },
    Form {
        mode: FormMode,
        stored: Option<String>,
        current: String,
        new: String,
    },
}

fn run(work: Work) -> Outcome {
    match work {
        Work::Unlock { stored, password } => Outcome::Unlock(verifies(&stored, &password)),
        Work::Form {
            mode,
            stored,
            current,
            new,
        } => {
            if let Some(stored) = stored
                && mode != FormMode::Set
                && !verifies(&stored, &current)
            {
                return Outcome::WrongCurrent;
            }
            match mode {
                FormMode::TurnOff => Outcome::TurnOff,
                FormMode::Set | FormMode::Change => Outcome::Set(verifier(&new)),
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deferred {
    Notification { account: String, chat: String, id: String },
    Chat(crate::target::Request),
    Invite(String),
}

pub struct AppLock {
    clock: Clock,
    locked: bool,
    last_input: Instant,
    failures: u32,
    retry_at: Option<Instant>,
    job: Option<Receiver<Outcome>>,
    pub entry: String,
    pub wrong: bool,
    pub forgetting: Forgetting,
    pub deferred: Vec<Deferred>,
    pub form: Option<Form>,
}

impl AppLock {
    pub fn new(locked: bool) -> Self {
        let clock: Clock = Arc::new(Instant::now);
        Self {
            last_input: clock(),
            clock,
            locked,
            failures: 0,
            retry_at: None,
            job: None,
            entry: String::new(),
            wrong: false,
            forgetting: Forgetting::No,
            deferred: Vec::new(),
            form: None,
        }
    }

    pub fn set_clock(&mut self, clock: Clock) {
        self.last_input = clock();
        self.clock = clock;
    }

    pub fn now(&self) -> Instant {
        (self.clock)()
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn defer(&mut self, request: Deferred) {
        let kind = std::mem::discriminant(&request);
        self.deferred
            .retain(|held| std::mem::discriminant(held) != kind);
        self.deferred.push(request);
    }

    pub fn note_input(&mut self) {
        self.last_input = self.now();
    }

    pub fn idle_left(&self, after: Duration) -> Duration {
        after.saturating_sub(self.now().saturating_duration_since(self.last_input))
    }

    pub fn lock(&mut self) {
        self.locked = true;
        self.entry.clear();
        self.wrong = false;
        self.forgetting = Forgetting::No;
        self.form = None;
    }

    pub fn release(&mut self) {
        self.locked = false;
        self.entry.clear();
        self.wrong = false;
        self.forgetting = Forgetting::No;
        self.failures = 0;
        self.retry_at = None;
        self.last_input = self.now();
    }

    pub fn wait_left(&self) -> Option<Duration> {
        let at = self.retry_at?;
        let left = at.saturating_duration_since(self.now());
        (!left.is_zero()).then_some(left)
    }

    pub fn checking(&self) -> bool {
        self.job.is_some()
    }

    pub fn can_try(&self) -> bool {
        self.locked && !self.checking() && self.wait_left().is_none() && !self.entry.is_empty()
    }

    pub fn try_unlock(&mut self, stored: &str, wake: impl Fn() + Send + 'static) {
        if !self.can_try() {
            return;
        }
        let password = std::mem::take(&mut self.entry);
        self.wrong = false;
        self.spawn(
            Work::Unlock {
                stored: stored.to_owned(),
                password,
            },
            wake,
        );
    }

    pub fn submit_form(&mut self, stored: Option<&str>, wake: impl Fn() + Send + 'static) {
        if self.checking() {
            return;
        }
        let Some(form) = self.form.as_mut() else {
            return;
        };
        if let Err(error) = form.check() {
            form.error = Some(error);
            return;
        }
        form.error = None;
        form.busy = true;
        let work = Work::Form {
            mode: form.mode,
            stored: stored.map(str::to_owned),
            current: std::mem::take(&mut form.current),
            new: std::mem::take(&mut form.new),
        };
        form.confirm.clear();
        self.spawn(work, wake);
    }

    pub fn poll(&mut self) -> Option<Outcome> {
        let receiver = self.job.as_ref()?;
        match receiver.try_recv() {
            Ok(outcome) => {
                self.job = None;
                Some(outcome)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                if let Some(form) = &mut self.form {
                    form.busy = false;
                }
                None
            }
        }
    }

    pub fn unlocked(&mut self, matched: bool) {
        if matched {
            self.release();
            return;
        }
        self.failures = self.failures.saturating_add(1);
        self.wrong = true;
        let wait = wait_after(self.failures);
        self.retry_at = (!wait.is_zero()).then(|| self.now() + wait);
    }

    fn spawn(&mut self, work: Work, wake: impl Fn() + Send + 'static) {
        let (sender, receiver) = std::sync::mpsc::channel();
        if std::thread::Builder::new()
            .name("app-lock".into())
            .spawn(move || {
                let _ = sender.send(run(work));
                wake();
            })
            .is_ok()
        {
            self.job = Some(receiver);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn verifier_salts_hashes_and_exponential_backoff() {
        let a = verifier_with_rounds("correct horse", 1000);
        let b = verifier_with_rounds("correct horse", 1000);
        assert_ne!(a, b);
        assert!(verifies(&a, "correct horse"));
        assert!(!verifies(&a, "wrong"));
        assert!(!verifies("pbkdf2-sha256$99999999$aa$bb", "wrong"));

        assert_eq!(wait_after(2), Duration::ZERO);
        assert_eq!(wait_after(3), Duration::from_secs(1));
        assert_eq!(wait_after(8), MAX_WAIT);

        let now = Arc::new(Mutex::new(Instant::now()));
        let clk = {
            let n = Arc::clone(&now);
            Arc::new(move || *n.lock().unwrap()) as Clock
        };
        let mut lock = AppLock::new(true);
        lock.set_clock(clk);
        lock.unlocked(false);
        lock.unlocked(false);
        lock.unlocked(false);
        assert_eq!(lock.wait_left(), Some(Duration::from_secs(1)));
        *now.lock().unwrap() += Duration::from_secs(2);
        assert_eq!(lock.wait_left(), None);
    }
}
