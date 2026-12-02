//! P3.1 offline engine lifecycle ABI; no network connection or account access.
use crate::prelude::*;
use std::{
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, SyncSender, TryRecvError}},
    thread::{self, JoinHandle},
    time::Duration,
};

const OK: i32 = 0;
const EMPTY: i32 = 1;
const BUSY: i32 = 2;
const INVALID: i32 = -1;
const STATE: i32 = -2;
const FAILED: i32 = -3;
const READY: u32 = 1;
const PROBE: u32 = 2;
const CANCELLED: u32 = 3;
const STOPPED: u32 = 4;
const ERROR: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZflEvent {
    pub kind: u32,
    pub request_id: u32,
    pub status: i32,
    pub value: u32,
}

fn event(kind: u32, request_id: u32, status: i32, value: u32) -> ZflEvent {
    ZflEvent { kind, request_id, status, value }
}

enum Command { Probe(u32, u32), Stop }
#[derive(PartialEq, Eq)]
enum State { Starting, Idle, Running(u32), Closing, Terminal }

pub struct ZflEngine {
    commands: SyncSender<Command>,
    events: Receiver<ZflEvent>,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    state: State,
    last_id: u32,
}

// The worker owns runtime and upstream client. No borrowed C memory or
// callback escapes into this thread. At most one command/event is pending.
fn worker(path: String, commands: Receiver<Command>, events: SyncSender<ZflEvent>, cancel: Arc<AtomicBool>) {
    let fail = || { let _ = events.send(event(ERROR, 0, FAILED, 0)); };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all().max_blocking_threads(4).build() else { fail(); return; };
    // Exclusive create: never open an existing session. Caller owns private
    // scratch directory and removes files after terminal shutdown.
    if std::fs::OpenOptions::new().write(true).create_new(true).open(&path).is_err() {
        fail(); return;
    }
    let built = runtime.block_on(async {
        let store = tokio::time::timeout(Duration::from_secs(25), SqliteStore::open(&path))
            .await.ok()?.ok()?;
        tokio::time::timeout(Duration::from_secs(25), Bot::builder()
            .with_backend(store)
            .with_runtime(crate::TokioRuntime)
            .with_transport_factory(crate::transport::TokioWebSocketTransportFactory::new()
                .with_url("wss://127.0.0.1:1"))
            .with_http_client(crate::http::UreqHttpClient::new())
            .with_noise_cert_policy(wacore::noise::NoiseCertPolicy::Strict)
            .with_presence_policy(crate::features::PresencePolicy::Manual)
            .skip_history_sync().build()).await.ok()?.ok()
    });
    let Some(bot) = built else { drop(runtime); fail(); return; };
    let client = bot.client();
    client.set_auto_reconnect(false);
    if client.is_logged_in() {
        drop(client); drop(bot); drop(runtime); fail(); return;
    }
    if events.send(event(READY, 0, OK, 0)).is_err() { return; }
    while let Ok(command) = commands.recv() {
        match command {
            Command::Probe(id, delay) => {
                let cancelled = runtime.block_on(async {
                    let until = tokio::time::Instant::now() + Duration::from_millis(u64::from(delay));
                    loop {
                        if cancel.load(Ordering::Acquire) { break true; }
                        if tokio::time::Instant::now() >= until { break false; }
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                });
                let answer = if cancelled { event(CANCELLED, id, OK, 0) }
                    else { event(PROBE, id, OK, u32::from(client.is_logged_in())) };
                if events.send(answer).is_err() { break; }
            }
            Command::Stop => break,
        }
    }
    drop(client);
    drop(bot);
    drop(runtime);
    let _ = events.send(event(STOPPED, 0, OK, 0));
}

#[unsafe(no_mangle)]
pub extern "C" fn zfl_abi_version() -> u32 { 1 }

// SAFETY: all exported handle calls serialized by one owner thread.
// Null pointers checked; non-null memory validity is caller responsibility.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_open_offline(path: *const u8, len: u32, out: *mut *mut ZflEngine) -> i32 {
    if path.is_null() || out.is_null() || len == 0 || len > 128 { return INVALID; }
    if !unsafe { *out }.is_null() { return STATE; }
    let bytes = unsafe { std::slice::from_raw_parts(path, len as usize) };
    let Ok(path) = std::str::from_utf8(bytes) else { return INVALID; };
    // Qualification-only basename; no directory traversal or account DB path.
    if !path.starts_with("p3-abi-") || !path.ends_with(".sqlite")
        || !path.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    { return INVALID; }
    let path = path.to_owned();
    let (tx, rx) = mpsc::sync_channel(1);
    let (etx, erx) = mpsc::sync_channel(1);
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let Ok(handle) = thread::Builder::new().name("zfl-engine".into())
        .spawn(move || worker(path, rx, etx, flag)) else { return FAILED; };
    let engine = Box::new(ZflEngine { commands: tx, events: erx, cancel,
        worker: Some(handle), state: State::Starting, last_id: 0 });
    unsafe { *out = Box::into_raw(engine); }
    OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_poll(engine: *mut ZflEngine, out: *mut ZflEvent) -> i32 {
    if out.is_null() { return INVALID; }
    let Some(e) = (unsafe { engine.as_mut() }) else { return INVALID; };
    if e.state == State::Terminal { return EMPTY; }
    let next = match e.events.try_recv() {
        Ok(v) => v,
        Err(TryRecvError::Empty) => return EMPTY,
        Err(TryRecvError::Disconnected) => event(ERROR, 0, FAILED, 0),
    };
    e.state = match next.kind {
        READY | PROBE | CANCELLED => State::Idle,
        STOPPED | ERROR => State::Terminal,
        _ => State::Terminal,
    };
    unsafe { out.write(next); }
    OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_probe(engine: *mut ZflEngine, id: u32, delay_ms: u32) -> i32 {
    let Some(e) = (unsafe { engine.as_mut() }) else { return INVALID; };
    if id == 0 || delay_ms > 500 { return INVALID; }
    if e.state == State::Terminal || e.state == State::Closing { return STATE; }
    if e.state != State::Idle { return BUSY; }
    if id <= e.last_id { return INVALID; }
    e.cancel.store(false, Ordering::Release);
    if e.commands.try_send(Command::Probe(id, delay_ms)).is_err() { return FAILED; }
    e.last_id = id;
    e.state = State::Running(id);
    OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_cancel(engine: *mut ZflEngine, id: u32) -> i32 {
    let Some(e) = (unsafe { engine.as_mut() }) else { return INVALID; };
    if e.state != State::Running(id) { return STATE; }
    e.cancel.store(true, Ordering::Release);
    OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_stop(engine: *mut ZflEngine) -> i32 {
    let Some(e) = (unsafe { engine.as_mut() }) else { return INVALID; };
    if e.state == State::Closing || e.state == State::Terminal { return STATE; }
    if e.state != State::Idle { return BUSY; }
    if e.commands.try_send(Command::Stop).is_err() { return FAILED; }
    e.state = State::Closing;
    OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_destroy(slot: *mut *mut ZflEngine) -> i32 {
    if slot.is_null() { return INVALID; }
    let ptr = unsafe { *slot };
    let Some(e) = (unsafe { ptr.as_mut() }) else { return OK; };
    if e.state != State::Terminal || !e.worker.as_ref().is_some_and(|w| w.is_finished()) { return BUSY; }
    let mut owned = unsafe { Box::from_raw(ptr) };
    unsafe { *slot = std::ptr::null_mut(); }
    let clean = owned.worker.take().is_some_and(|w| w.join().is_ok());
    if clean { OK } else { FAILED }
}
