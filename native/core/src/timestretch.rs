//! Pitch-preserving WSOLA time-stretching for voice playback (crmne/zapfast src/timestretch.rs).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};

const FRAME: usize = 2048;
const HOP: usize = FRAME / 4;
const SEARCH: usize = 448;
const STEP: usize = 8;

pub fn speed_up(samples: &[f32], factor: f32) -> Vec<f32> {
    speed_up_unless(samples, factor, &AtomicBool::new(false)).expect("never cancelled")
}

pub fn speed_up_unless(samples: &[f32], factor: f32, cancelled: &AtomicBool) -> Option<Vec<f32>> {
    if !(factor.is_finite() && factor > 1.0) {
        return Some(samples.to_vec());
    }
    let target = ((samples.len() as f64) / f64::from(factor)).round() as usize;
    if samples.len() < FRAME * 2 {
        let last = samples.len().saturating_sub(1);
        return Some(
            (0..target)
                .map(|i| samples[(((i as f64) * f64::from(factor)) as usize).min(last)])
                .collect(),
        );
    }

    let dec: Vec<f32> = (0..samples.len() / STEP)
        .map(|i| {
            let start = i * STEP;
            samples[start..start + STEP].iter().sum::<f32>() / STEP as f32
        })
        .collect();
    let window: Vec<f32> = (0..FRAME)
        .map(|i| {
            (std::f32::consts::PI * i as f32 / FRAME as f32)
                .sin()
                .powi(2)
        })
        .collect();
    let analysis_hop = ((HOP as f64) * f64::from(factor)).round() as usize;

    let mut out = vec![0.0f32; target + FRAME];
    let mut weight = vec![0.0f32; target + FRAME];
    let mut nominal = 0usize;
    let mut written = 0usize;
    let mut previous: Option<usize> = None;
    while written + FRAME <= out.len() {
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let frame_end = (nominal + FRAME + SEARCH).min(samples.len());
        let last_start = samples.len() - FRAME;
        let read = if frame_end < samples.len() {
            nominal
        } else {
            last_start
        };
        let chosen = previous
            .filter(|_| read + FRAME + SEARCH <= samples.len())
            .map(|prev| {
                let shift = best_alignment(&dec, read, prev);
                (read as isize + shift).clamp(0, last_start as isize) as usize
            })
            .unwrap_or(read.min(last_start));
        for i in 0..FRAME {
            out[written + i] += samples[chosen + i] * window[i];
            weight[written + i] += window[i];
        }
        previous = Some(chosen);
        written += HOP;
        if read == last_start {
            break;
        }
        nominal += analysis_hop;
    }
    for i in 0..out.len() {
        out[i] /= weight[i].max(1e-3);
    }
    out.truncate(target);
    Some(out)
}

fn best_alignment(dec: &[f32], nominal: usize, previous: usize) -> isize {
    let width = FRAME / STEP;
    let template = previous / STEP + HOP / STEP;
    let centre = nominal / STEP;
    let reach = SEARCH / STEP;
    if template + width > dec.len() || centre < reach || centre + reach + width > dec.len() {
        return 0;
    }
    let mut best = 0isize;
    let mut best_score = f32::NEG_INFINITY;
    for shift in -(reach as isize)..=(reach as isize) {
        let at = (centre as isize + shift) as usize;
        let mut dot = 0.0;
        let mut left = 0.0;
        let mut right = 0.0;
        for i in 0..width {
            let a = dec[at + i];
            let b = dec[template + i];
            dot += a * b;
            left += a * a;
            right += b * b;
        }
        let score = dot / (left * right).sqrt().max(1e-9);
        if score > best_score {
            best_score = score;
            best = shift * STEP as isize;
        }
    }
    best
}

pub struct Stream<I> {
    input: I,
    channels: usize,
    analysis_hop: usize,
    window: Vec<f32>,
    held: VecDeque<f32>,
    offset: usize,
    read: usize,
    ended: bool,
    dec: VecDeque<f32>,
    dec_offset: usize,
    block: f32,
    nominal: usize,
    previous: Option<usize>,
    sum: VecDeque<f32>,
    weight: VecDeque<f32>,
    out: VecDeque<f32>,
    emitted: usize,
    factor: f64,
}

impl<I: Iterator<Item = f32>> Stream<I> {
    pub fn new(input: I, channels: usize, factor: f32) -> Self {
        let factor = if factor.is_finite() {
            f64::from(factor.max(1.0))
        } else {
            1.0
        };
        let channels = channels.max(1);
        Self {
            input,
            channels,
            analysis_hop: ((HOP as f64) * factor).round() as usize,
            window: (0..FRAME)
                .map(|i| {
                    (std::f32::consts::PI * i as f32 / FRAME as f32)
                        .sin()
                        .powi(2)
                })
                .collect(),
            held: VecDeque::new(),
            offset: 0,
            read: 0,
            ended: false,
            dec: VecDeque::new(),
            dec_offset: 0,
            block: 0.0,
            nominal: 0,
            previous: None,
            sum: std::iter::repeat_n(0.0, FRAME * channels).collect(),
            weight: std::iter::repeat_n(0.0, FRAME).collect(),
            out: VecDeque::new(),
            emitted: 0,
            factor,
        }
    }

    fn fill(&mut self, until: usize) {
        let mut frame = Vec::with_capacity(self.channels);
        while !self.ended && self.read < until {
            frame.clear();
            frame.extend(self.input.by_ref().take(self.channels));
            if frame.len() < self.channels {
                self.ended = true;
                break;
            }
            self.held.extend(&frame);
            self.block += frame.iter().sum::<f32>() / self.channels as f32;
            self.read += 1;
            if self.read.is_multiple_of(STEP) {
                self.dec.push_back(self.block / STEP as f32);
                self.block = 0.0;
            }
        }
    }

    fn sample(&self, frame: usize, channel: usize) -> f32 {
        frame
            .checked_sub(self.offset)
            .and_then(|at| self.held.get(at * self.channels + channel))
            .copied()
            .unwrap_or(0.0)
    }

    fn alignment(&self, previous: usize) -> isize {
        let width = FRAME / STEP;
        let reach = SEARCH / STEP;
        let template = previous / STEP + HOP / STEP;
        let centre = self.nominal / STEP;
        let available = self.dec_offset + self.dec.len();
        if centre < reach
            || template < self.dec_offset
            || centre - reach < self.dec_offset
            || template + width > available
            || centre + reach + width > available
        {
            return 0;
        }
        let dec = |block: usize| self.dec[block - self.dec_offset];
        let mut best = 0isize;
        let mut best_score = f32::NEG_INFINITY;
        for shift in -(reach as isize)..=(reach as isize) {
            let at = (centre as isize + shift) as usize;
            let (mut dot, mut left, mut right) = (0.0, 0.0, 0.0);
            for i in 0..width {
                let a = dec(at + i);
                let b = dec(template + i);
                dot += a * b;
                left += a * a;
                right += b * b;
            }
            let score = dot / (left * right).sqrt().max(1e-9);
            if score > best_score {
                best_score = score;
                best = shift * STEP as isize;
            }
        }
        best
    }

    fn target(&self) -> Option<usize> {
        self.ended
            .then(|| ((self.read as f64) / self.factor).round() as usize)
    }

    fn step(&mut self) {
        self.fill(self.nominal + FRAME + SEARCH);
        let chosen = self.previous.map_or(self.nominal, |previous| {
            (self.nominal as isize + self.alignment(previous)).max(0) as usize
        });
        for i in 0..FRAME {
            let gain = self.window[i];
            for channel in 0..self.channels {
                let sample = self.sample(chosen + i, channel);
                self.sum[i * self.channels + channel] += sample * gain;
            }
            self.weight[i] += gain;
        }
        for _ in 0..HOP {
            let weight = self.weight.pop_front().unwrap_or(0.0).max(1e-3);
            for _ in 0..self.channels {
                let sample = self.sum.pop_front().unwrap_or(0.0);
                self.out.push_back(sample / weight);
                self.sum.push_back(0.0);
            }
            self.weight.push_back(0.0);
        }
        self.emitted += HOP;
        self.previous = Some(chosen);
        self.nominal += self.analysis_hop;
        let keep = (self.nominal.saturating_sub(SEARCH)).min(chosen + HOP) / STEP * STEP;
        if keep > self.offset {
            let drop = (keep - self.offset).min(self.held.len() / self.channels);
            self.held.drain(..drop * self.channels);
            self.offset += drop;
        }
        let keep_blocks = keep / STEP;
        if keep_blocks > self.dec_offset {
            let drop = (keep_blocks - self.dec_offset).min(self.dec.len());
            self.dec.drain(..drop);
            self.dec_offset += drop;
        }
        if let Some(target) = self.target()
            && self.emitted > target
        {
            let extra = (self.emitted - target).min(self.out.len() / self.channels);
            self.out.truncate(self.out.len() - extra * self.channels);
            self.emitted -= extra;
        }
    }
}

impl<I: Iterator<Item = f32>> Iterator for Stream<I> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        loop {
            if let Some(sample) = self.out.pop_front() {
                return Some(sample);
            }
            if self.target().is_some_and(|target| self.emitted >= target) {
                return None;
            }
            self.step();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compresses_audio_without_changing_duration_ratio_or_panicking() {
        let freq = 220.0f32;
        let sr = 48_000.0f32;
        let samples: Vec<f32> = (0..48_000)
            .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / sr).sin() * 0.5)
            .collect();
        let faster = speed_up(&samples, 1.5);
        assert_eq!(faster.len(), 32_000);
        let cancel = AtomicBool::new(true);
        assert!(speed_up_unless(&samples, 1.5, &cancel).is_none());
        let streamed: Vec<f32> = Stream::new(samples.into_iter(), 1, 2.0).collect();
        assert_eq!(streamed.len(), 24_000);
    }
}
