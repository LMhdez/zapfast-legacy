//! Adaptive VoIP video bitrate, RTT queue detection, FEC share & camera decimation (crmne/zapfast src/video_rate.rs).

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tier {
    pub long_side: usize,
    pub short_side: usize,
    pub fps: u32,
    pub max_bitrate: u32,
    pub name: &'static str,
}

pub const TIERS: [Tier; 3] = [
    Tier {
        long_side: 854,
        short_side: 480,
        fps: 25,
        max_bitrate: 600_000,
        name: "480p",
    },
    Tier {
        long_side: 960,
        short_side: 540,
        fps: 25,
        max_bitrate: 1_300_000,
        name: "540p",
    },
    Tier {
        long_side: 1280,
        short_side: 720,
        fps: 25,
        max_bitrate: 1_800_000,
        name: "720p",
    },
];

pub const MIN_BITRATE: u32 = 200_000;
pub const START_BITRATE: u32 = 700_000;

const STEP_UP: [u32; 2] = [TIERS[0].max_bitrate, TIERS[1].max_bitrate];
const STEP_DOWN: [u32; 2] = [450_000, 1_100_000];
const STEP_UP_HOLD: Duration = Duration::from_secs(4);
const STEP_UP_PROBATION: Duration = Duration::from_secs(10);
const MAX_STEP_UP_HOLD: Duration = Duration::from_secs(64);
const CONGESTION_HOLD: Duration = Duration::from_secs(3);
const RISE: f64 = 1.08;
const RISE_EVERY: Duration = Duration::from_secs(1);
const LOSS_CEILING: f64 = 0.9;
const PROBE_RISE: f64 = 1.02;
const LOSS_CONGESTED: f64 = 0.10;
const LOSS_CLEAN: f64 = 0.02;
const DROP_CUT: f64 = 0.7;
const REMB_TTL: Duration = Duration::from_secs(10);
const RECEIVING_AFTER_BYTES: u32 = 500_000;
const RECEIVING_SHORT: f64 = 0.75;
const SENT_SPAN: Duration = Duration::from_secs(3);
const SENT_SPAN_MIN: Duration = Duration::from_secs(1);
const RECEIVING_CAP: f64 = 0.9;
const AUDIO_SSRC_MEMORY: usize = 4;
const QUEUE_DELAY: Duration = Duration::from_millis(250);
const RISE_DELAY: Duration = Duration::from_millis(100);
const DELAY_CUT: f64 = 0.85;
const DELAY_CUT_EVERY: Duration = Duration::from_secs(1);
const MIN_VIDEO_SHARE: f64 = 2.0 / 3.0;
const FEC_MEASURE_BYTES: u64 = 32 * 1024;
const NTP_UNIX_OFFSET: u64 = 2_208_988_800;

#[derive(Debug)]
pub struct RateShare {
    bitrate: AtomicU32,
    tier: AtomicUsize,
    video_share: AtomicU32,
    queue_drops: AtomicU32,
    sent_bytes: AtomicU64,
}

impl Default for RateShare {
    fn default() -> Self {
        let start = Setting::start();
        Self {
            bitrate: AtomicU32::new(start.bitrate),
            tier: AtomicUsize::new(start.tier),
            video_share: AtomicU32::new(millionths(8.0 / 9.0)),
            queue_drops: AtomicU32::new(0),
            sent_bytes: AtomicU64::new(0),
        }
    }
}

fn millionths(share: f64) -> u32 {
    (share.clamp(0.0, 1.0) * 1e6).round() as u32
}

impl RateShare {
    pub fn load(&self) -> Setting {
        Setting {
            bitrate: self.bitrate.load(Ordering::Relaxed),
            tier: self.tier.load(Ordering::Relaxed).min(TIERS.len() - 1),
        }
    }

    fn store(&self, setting: Setting) {
        self.bitrate.store(setting.bitrate, Ordering::Relaxed);
        self.tier.store(setting.tier, Ordering::Relaxed);
    }

    pub fn note_queue_drop(&self) {
        self.queue_drops.fetch_add(1, Ordering::Relaxed);
    }

    pub fn take_queue_drops(&self) -> u32 {
        self.queue_drops.swap(0, Ordering::Relaxed)
    }

    pub fn note_sent(&self, bytes: usize) {
        let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        self.sent_bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn sent_bytes(&self) -> u64 {
        self.sent_bytes.load(Ordering::Relaxed)
    }

    pub fn video_share(&self) -> f64 {
        f64::from(self.video_share.load(Ordering::Relaxed)) / 1e6
    }

    pub fn encoder_bitrate(&self, setting: Setting) -> u32 {
        scale(setting.bitrate, self.video_share())
    }
}

#[derive(Debug, Default)]
struct FecBudget {
    video: u64,
    fec: u64,
}

impl FecBudget {
    fn observe(&mut self, video_total: u64, fec_total: u64) -> Option<f64> {
        let video = video_total.saturating_sub(self.video);
        let fec = fec_total.saturating_sub(self.fec);
        if video < FEC_MEASURE_BYTES {
            return None;
        }
        self.video = video_total;
        self.fec = fec_total;
        let share = video as f64 / (video as f64 + fec as f64);
        Some(share.clamp(MIN_VIDEO_SHARE, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    pub bitrate: u32,
    pub tier: usize,
}

impl Setting {
    pub fn start() -> Self {
        Self {
            bitrate: START_BITRATE,
            tier: tier_for(START_BITRATE),
        }
    }

    pub fn tier(self) -> Tier {
        TIERS[self.tier]
    }
}

fn tier_for(bitrate: u32) -> usize {
    STEP_UP.iter().filter(|step| bitrate >= **step).count()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reason {
    Loss(f64),
    Clean,
    SendDrops,
    CaptureDrops,
    Estimate(u32),
    Receiving(u32),
    Delay(Duration),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub from: Setting,
    pub to: Setting,
    pub reason: Reason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeerReceiving {
    pub bytes: u32,
    pub bitrate: u32,
}

#[derive(Debug)]
pub struct RateControl {
    setting: Setting,
    above_since: Option<Instant>,
    step_up_hold: Duration,
    stepped_up_at: Option<Instant>,
    congested_at: Option<Instant>,
    raised_at: Option<Instant>,
    loss_ceiling: Option<u32>,
    estimate: Option<(u32, Instant)>,
    round_trip_floor: Option<Duration>,
    round_trip: Option<Duration>,
    delay_cut_at: Option<Instant>,
    sent: VecDeque<(Instant, u64)>,
    audio_ssrcs: Vec<u32>,
    fec: FecBudget,
    share: Arc<RateShare>,
}

impl RateControl {
    pub fn new(share: Arc<RateShare>) -> Self {
        let setting = Setting::start();
        share.store(setting);
        Self {
            setting,
            above_since: None,
            step_up_hold: STEP_UP_HOLD,
            stepped_up_at: None,
            congested_at: None,
            raised_at: None,
            loss_ceiling: None,
            estimate: None,
            round_trip_floor: None,
            round_trip: None,
            delay_cut_at: None,
            sent: VecDeque::new(),
            audio_ssrcs: Vec::new(),
            fec: FecBudget::default(),
            share,
        }
    }

    pub fn setting(&self) -> Setting {
        self.setting
    }

    pub fn on_fec_sent(&mut self, fec_total: u64) -> Option<f64> {
        let share = self.fec.observe(self.share.sent_bytes(), fec_total)?;
        self.share
            .video_share
            .store(millionths(share), Ordering::Relaxed);
        Some(share)
    }

    pub fn on_rtcp(
        &mut self,
        reports_audio: bool,
        reports_video: bool,
        blocks: &[(u32, u8)],
        estimates: &[u32],
        now: Instant,
    ) -> Option<Change> {
        let mut change = None;
        for &estimate in estimates {
            change = self.on_estimate(estimate, now).or(change);
        }
        if reports_audio && !reports_video {
            for &(ssrc, _) in blocks {
                if !self.audio_ssrcs.contains(&ssrc) {
                    if self.audio_ssrcs.len() == AUDIO_SSRC_MEMORY {
                        self.audio_ssrcs.remove(0);
                    }
                    self.audio_ssrcs.push(ssrc);
                }
            }
            return change;
        }
        if !reports_video || blocks.is_empty() {
            return change;
        }
        let video = blocks
            .iter()
            .filter(|(ssrc, _)| !self.audio_ssrcs.contains(ssrc))
            .map(|&(_, lost)| lost)
            .max();
        let lost = video.or_else(|| blocks.iter().map(|&(_, lost)| lost).max())?;
        self.on_loss(lost, now).or(change)
    }

    pub fn on_loss(&mut self, fraction_lost: u8, now: Instant) -> Option<Change> {
        let loss = f64::from(fraction_lost) / 256.0;
        let before = self.setting;
        let reason = if loss > LOSS_CONGESTED {
            self.congested(now);
            self.loss_ceiling = Some(scale(self.setting.bitrate, LOSS_CEILING).max(MIN_BITRATE));
            self.setting.bitrate = scale(self.setting.bitrate, 1.0 - loss / 2.0);
            Reason::Loss(loss)
        } else if loss < LOSS_CLEAN && self.may_rise(now) {
            self.raised_at = Some(now);
            self.setting.bitrate = self.risen(self.setting.bitrate);
            Reason::Clean
        } else {
            if loss >= LOSS_CLEAN {
                self.congested_at = Some(now);
            }
            return self.restep(now, before, Reason::Loss(loss));
        };
        self.restep(now, before, reason)
    }

    pub fn on_round_trip(&mut self, round_trip: Duration, now: Instant) -> Option<Change> {
        let floor = self
            .round_trip_floor
            .map_or(round_trip, |floor| floor.min(round_trip));
        self.round_trip_floor = Some(floor);
        self.round_trip = Some(round_trip);
        let queued = round_trip.saturating_sub(floor);
        if queued < RISE_DELAY {
            return None;
        }
        let before = self.setting;
        if queued < QUEUE_DELAY
            || self
                .delay_cut_at
                .is_some_and(|at| now.duration_since(at) < DELAY_CUT_EVERY)
        {
            self.congested_at = Some(now);
            return None;
        }
        self.delay_cut_at = Some(now);
        self.congested(now);
        self.setting.bitrate = scale(self.setting.bitrate, DELAY_CUT);
        self.restep(now, before, Reason::Delay(queued))
    }

    pub fn on_send_drops(&mut self, now: Instant) -> Option<Change> {
        let before = self.setting;
        self.congested(now);
        self.setting.bitrate = scale(self.setting.bitrate, DROP_CUT);
        self.restep(now, before, Reason::SendDrops)
    }

    pub fn on_capture_drops(&mut self, now: Instant) -> Option<Change> {
        let before = self.setting;
        self.congested(now);
        self.setting.bitrate = scale(self.setting.bitrate, DROP_CUT);
        self.restep(now, before, Reason::CaptureDrops)
    }

    pub fn on_estimate(&mut self, bitrate: u32, now: Instant) -> Option<Change> {
        let before = self.setting;
        self.estimate = Some((bitrate, now));
        self.restep(now, before, Reason::Estimate(bitrate))
    }

    pub fn on_peer_receiving(&mut self, receiving: PeerReceiving, now: Instant) -> Option<Change> {
        let sent = self.sent_rate(now)?;
        if receiving.bytes <= RECEIVING_AFTER_BYTES
            || receiving.bitrate == 0
            || f64::from(receiving.bitrate) >= sent * RECEIVING_SHORT
        {
            return None;
        }
        let before = self.setting;
        self.estimate = Some((scale(receiving.bitrate, RECEIVING_CAP), now));
        self.restep(now, before, Reason::Receiving(receiving.bitrate))
    }

    fn sent_rate(&mut self, now: Instant) -> Option<f64> {
        self.sent.push_back((now, self.share.sent_bytes()));
        while self
            .sent
            .get(1)
            .is_some_and(|&(at, _)| now.duration_since(at) >= SENT_SPAN)
        {
            self.sent.pop_front();
        }
        let &(since, before) = self.sent.front()?;
        let span = now.duration_since(since);
        (span >= SENT_SPAN_MIN)
            .then(|| (self.share.sent_bytes() - before) as f64 * 8.0 / span.as_secs_f64())
    }

    fn congested(&mut self, now: Instant) {
        self.congested_at = Some(now);
        if let Some(at) = self.stepped_up_at.take()
            && now.duration_since(at) < STEP_UP_PROBATION
        {
            self.step_up_hold = (self.step_up_hold * 2).min(MAX_STEP_UP_HOLD);
        }
    }

    fn risen(&self, bitrate: u32) -> u32 {
        match self.loss_ceiling {
            Some(ceiling) if bitrate >= ceiling => scale(bitrate, PROBE_RISE),
            Some(ceiling) => scale(bitrate, RISE).min(ceiling.max(scale(bitrate, PROBE_RISE))),
            None => scale(bitrate, RISE),
        }
    }

    fn may_rise(&self, now: Instant) -> bool {
        self.congested_at
            .is_none_or(|at| now.duration_since(at) >= CONGESTION_HOLD)
            && self
                .raised_at
                .is_none_or(|at| now.duration_since(at) >= RISE_EVERY)
    }

    fn clamp(&mut self, now: Instant) {
        let mut ceiling = self.setting.tier().max_bitrate;
        if let Some((estimate, at)) = self.estimate
            && now.duration_since(at) < REMB_TTL
        {
            ceiling = ceiling.min(estimate);
        }
        self.setting.bitrate = self
            .setting
            .bitrate
            .clamp(MIN_BITRATE, ceiling.max(MIN_BITRATE));
    }

    fn restep(&mut self, now: Instant, before: Setting, reason: Reason) -> Option<Change> {
        self.clamp(now);
        while self.setting.tier > 0 && self.setting.bitrate < STEP_DOWN[self.setting.tier - 1] {
            self.setting.tier -= 1;
            self.above_since = None;
        }
        if self.setting.tier + 1 < TIERS.len() && self.setting.bitrate >= STEP_UP[self.setting.tier]
        {
            let since = *self.above_since.get_or_insert(now);
            if now.duration_since(since) >= self.step_up_hold {
                self.setting.tier += 1;
                self.above_since = None;
                self.stepped_up_at = Some(now);
            }
        } else {
            self.above_since = None;
        }
        self.clamp(now);
        if self.setting == before {
            return None;
        }
        self.share.store(self.setting);
        Some(Change {
            from: before,
            to: self.setting,
            reason,
        })
    }
}

fn scale(bitrate: u32, factor: f64) -> u32 {
    (f64::from(bitrate) * factor)
        .round()
        .clamp(0.0, f64::from(u32::MAX)) as u32
}

pub fn round_trip(last_sender_report: u32, delay_since: u32, now: u32) -> Option<Duration> {
    if last_sender_report == 0 {
        return None;
    }
    let units = now
        .wrapping_sub(last_sender_report)
        .wrapping_sub(delay_since);
    if units >= 0x8000_0000 {
        return None;
    }
    let _ = NTP_UNIX_OFFSET;
    Some(Duration::from_micros(u64::from(units) * 1_000_000 / 65_536))
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct RateStepInput {
    pub call_id: String,
    #[serde(default)]
    pub event: String,
    #[serde(default)]
    pub elapsed_ms: u64,
    #[serde(default)]
    pub fraction_lost: u8,
    #[serde(default)]
    pub rtt_ms: u64,
    #[serde(default)]
    pub estimate_bps: u32,
    #[serde(default)]
    pub sent_bytes: usize,
    #[serde(default)]
    pub fec_total_bytes: u64,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct RateStepOutput {
    pub bitrate: u32,
    pub encoder_bitrate: u32,
    pub tier_index: usize,
    pub tier_name: &'static str,
    pub long_side: usize,
    pub short_side: usize,
    pub fps: u32,
    pub video_share: f64,
    pub changed: bool,
}

struct SessionEntry {
    t0: Instant,
    share: Arc<RateShare>,
    ctrl: RateControl,
}

static RATE_SESSIONS: std::sync::OnceLock<std::sync::Mutex<std::collections::BTreeMap<String, SessionEntry>>> =
    std::sync::OnceLock::new();

pub fn step_rate_session(input: &RateStepInput) -> RateStepOutput {
    let map_lock = RATE_SESSIONS.get_or_init(|| std::sync::Mutex::new(std::collections::BTreeMap::new()));
    let mut map = map_lock.lock().unwrap_or_else(|p| p.into_inner());
    if input.event == "reset" {
        map.remove(&input.call_id);
    }
    let entry = map.entry(input.call_id.clone()).or_insert_with(|| {
        let share = Arc::new(RateShare::default());
        let ctrl = RateControl::new(Arc::clone(&share));
        SessionEntry {
            t0: Instant::now(),
            share,
            ctrl,
        }
    });
    if input.sent_bytes > 0 {
        entry.share.note_sent(input.sent_bytes);
    }
    let now = entry.t0 + Duration::from_millis(input.elapsed_ms);
    let mut changed = false;
    match input.event.as_str() {
        "loss" => changed = entry.ctrl.on_loss(input.fraction_lost, now).is_some(),
        "rtt" => changed = entry.ctrl.on_round_trip(Duration::from_millis(input.rtt_ms), now).is_some(),
        "send_drops" => changed = entry.ctrl.on_send_drops(now).is_some(),
        "capture_drops" => changed = entry.ctrl.on_capture_drops(now).is_some(),
        "estimate" => changed = entry.ctrl.on_estimate(input.estimate_bps, now).is_some(),
        "fec" => changed = entry.ctrl.on_fec_sent(input.fec_total_bytes).is_some(),
        "end" => {
            let s = entry.ctrl.setting();
            let t = s.tier();
            let enc = entry.share.encoder_bitrate(s);
            let vs = entry.share.video_share();
            map.remove(&input.call_id);
            return RateStepOutput {
                bitrate: s.bitrate,
                encoder_bitrate: enc,
                tier_index: s.tier,
                tier_name: t.name,
                long_side: t.long_side,
                short_side: t.short_side,
                fps: t.fps,
                video_share: vs,
                changed: false,
            };
        }
        _ => {}
    }
    let s = entry.ctrl.setting();
    let t = s.tier();
    RateStepOutput {
        bitrate: s.bitrate,
        encoder_bitrate: entry.share.encoder_bitrate(s),
        tier_index: s.tier,
        tier_name: t.name,
        long_side: t.long_side,
        short_side: t.short_side,
        fps: t.fps,
        video_share: entry.share.video_share(),
        changed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_rate_drops_on_loss_and_steps_tiers_cleanly() {
        let share = Arc::new(RateShare::default());
        let mut rc = RateControl::new(Arc::clone(&share));
        assert_eq!(rc.setting().tier().name, "540p");
        let t0 = Instant::now();
        // Heavy packet loss forces step-down to 480p.
        let _ = rc.on_loss(128, t0);
        let ch = rc.on_send_drops(t0 + Duration::from_secs(1)).unwrap();
        assert_eq!(ch.to.tier().name, "480p");
        assert!(ch.to.bitrate >= MIN_BITRATE);
    }
}
