//! 512 MB A5 Memory Budget, Bounded Caches, Viewport Animation Pause & Accurate Ogg Reserve (TASK-0003).

use std::collections::{HashMap, HashSet, VecDeque};

/// Total media/texture/animation budget on iPad2,4 (512 MB system RAM -> ~64 MiB active graphics cache ceiling).
pub const A5_TEXTURE_BUDGET_BYTES: usize = 48 * 1024 * 1024;
/// Ceiling for decoded animated sticker/GIF frame caches on A5.
pub const A5_ANIMATION_BUDGET_BYTES: usize = 16 * 1024 * 1024;
/// Maximum in-memory PCM decode cap for Ogg/Opus voice clips before streaming/rejection (~15 MiB -> ~160s stereo or ~320s mono at 48kHz PCM16).
pub const MAX_OGG_DECODED_PCM_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedEntry {
    pub key: String,
    pub bytes: usize,
    pub visible: bool,
    pub animated: bool,
}

/// Bounded LRU memory manager tracking offscreen pause state and memory warning trim.
#[derive(Debug)]
pub struct MemoryBudgetManager {
    texture_limit: usize,
    animation_limit: usize,
    texture_used: usize,
    animation_used: usize,
    order: VecDeque<String>,
    entries: HashMap<String, CachedEntry>,
    visible_keys: HashSet<String>,
}

impl Default for MemoryBudgetManager {
    fn default() -> Self {
        Self::new(A5_TEXTURE_BUDGET_BYTES, A5_ANIMATION_BUDGET_BYTES)
    }
}

impl MemoryBudgetManager {
    pub fn new(texture_limit: usize, animation_limit: usize) -> Self {
        Self {
            texture_limit,
            animation_limit,
            texture_used: 0,
            animation_used: 0,
            order: VecDeque::new(),
            entries: HashMap::new(),
            visible_keys: HashSet::new(),
        }
    }

    /// Update the set of currently visible message/sticker keys; returns keys whose animation decoders should pause.
    pub fn update_viewport<'a>(&mut self, visible: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let next_visible: HashSet<String> = visible.into_iter().map(str::to_owned).collect();
        let mut paused = Vec::new();
        for (key, entry) in &mut self.entries {
            let now_vis = next_visible.contains(key);
            if entry.animated && entry.visible && !now_vis {
                paused.push(key.clone());
            }
            entry.visible = now_vis;
        }
        self.visible_keys = next_visible;
        paused
    }

    pub fn should_animate(&self, key: &str) -> bool {
        self.entries
            .get(key)
            .is_some_and(|e| e.animated && e.visible)
    }

    /// Insert or refresh an entry, evicting LRU offscreen entries first (and oldest entries if needed)
    /// to enforce strict A5 budget bounds. Rejects single items larger than total pool cap.
    pub fn insert(&mut self, key: &str, bytes: usize, animated: bool) -> bool {
        let pool_cap = if animated { self.animation_limit } else { self.texture_limit };
        if bytes > pool_cap {
            return false;
        }
        self.remove(key);
        let visible = self.visible_keys.contains(key);
        while self.pool_used(animated).saturating_add(bytes) > pool_cap {
            if !self.evict_one(animated) {
                break;
            }
        }
        if self.pool_used(animated).saturating_add(bytes) > pool_cap {
            return false;
        }
        let entry = CachedEntry {
            key: key.to_owned(),
            bytes,
            visible,
            animated,
        };
        if animated {
            self.animation_used += bytes;
        } else {
            self.texture_used += bytes;
        }
        self.entries.insert(key.to_owned(), entry);
        self.order.push_back(key.to_owned());
        true
    }

    pub fn remove(&mut self, key: &str) -> bool {
        let Some(old) = self.entries.remove(key) else {
            return false;
        };
        if old.animated {
            self.animation_used = self.animation_used.saturating_sub(old.bytes);
        } else {
            self.texture_used = self.texture_used.saturating_sub(old.bytes);
        }
        self.order.retain(|k| k != key);
        true
    }

    /// Called on UIApplicationDidReceiveMemoryWarningNotification: drops all offscreen items immediately,
    /// then trims visible items down to 25% of normal cap.
    pub fn trim_on_memory_warning(&mut self) -> usize {
        let mut evicted_bytes = 0usize;
        let offscreen_keys: Vec<String> = self
            .entries
            .values()
            .filter(|e| !e.visible)
            .map(|e| e.key.clone())
            .collect();
        for key in offscreen_keys {
            if let Some(old) = self.entries.remove(&key) {
                evicted_bytes += old.bytes;
                if old.animated {
                    self.animation_used = self.animation_used.saturating_sub(old.bytes);
                } else {
                    self.texture_used = self.texture_used.saturating_sub(old.bytes);
                }
            }
        }
        self.order.retain(|k| self.entries.contains_key(k));

        let tex_target = self.texture_limit / 4;
        let anim_target = self.animation_limit / 4;
        while self.texture_used > tex_target {
            if !self.evict_one(false) {
                break;
            }
        }
        while self.animation_used > anim_target {
            if !self.evict_one(true) {
                break;
            }
        }
        evicted_bytes
    }

    fn pool_used(&self, animated: bool) -> usize {
        if animated {
            self.animation_used
        } else {
            self.texture_used
        }
    }

    fn evict_one(&mut self, animated: bool) -> bool {
        if let Some(pos) = self.order.iter().position(|k| {
            self.entries
                .get(k)
                .is_some_and(|e| e.animated == animated && !e.visible)
        }) {
            let key = self.order.remove(pos).unwrap();
            self.remove(&key);
            return true;
        }
        if let Some(pos) = self
            .order
            .iter()
            .position(|k| self.entries.get(k).is_some_and(|e| e.animated == animated))
        {
            let key = self.order.remove(pos).unwrap();
            self.remove(&key);
            return true;
        }
        false
    }

    pub fn texture_used(&self) -> usize {
        self.texture_used
    }

    pub fn animation_used(&self) -> usize {
        self.animation_used
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }
}

/// Computes Ogg/Opus decoded PCM16 byte reservation from duration & channels instead of hardcoded 12x compressed size (DEF-0097 / A13-030).
/// Falls back to bounded compressed ratio only if duration is absent.
pub fn ogg_decoded_reserve_bytes(
    compressed_bytes: u64,
    duration_secs: Option<f64>,
    channels: u8,
) -> Option<u64> {
    let ch = u64::from(channels.clamp(1, 2));
    let est = match duration_secs {
        Some(secs) if secs.is_finite() && secs >= 0.0 => {
            // 48 kHz * 2 bytes/sample * channels
            let samples = (secs.min(3600.0) * 48_000.0).ceil() as u64;
            samples.saturating_mul(2).saturating_mul(ch)
        }
        _ => compressed_bytes.saturating_mul(16).min(MAX_OGG_DECODED_PCM_BYTES),
    };
    (est <= MAX_OGG_DECODED_PCM_BYTES).then_some(est)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_512mb_a5_bounds_and_pauses_offscreen_animations() {
        let mut mgr = MemoryBudgetManager::new(1024, 512);
        mgr.update_viewport(["m1", "anim1"]);
        assert!(mgr.insert("m1", 600, false));
        assert!(mgr.insert("m2_offscreen", 400, false));
        assert!(mgr.insert("anim1", 300, true));
        assert!(mgr.should_animate("anim1"));

        // Inserting visible texture evicts offscreen m2 first, keeping m1.
        assert!(mgr.insert("m3", 400, false));
        assert_eq!(mgr.texture_used(), 1000);
        assert!(mgr.entries.contains_key("m1"));
        assert!(!mgr.entries.contains_key("m2_offscreen"));

        // Scrolling anim1 offscreen returns pause signal.
        let paused = mgr.update_viewport(["m1", "m3"]);
        assert_eq!(paused, vec!["anim1"]);
        assert!(!mgr.should_animate("anim1"));

        // Memory warning drops offscreen animations and trims visible cache down to <=25%.
        mgr.trim_on_memory_warning();
        assert_eq!(mgr.animation_used(), 0);
        assert!(mgr.texture_used() <= 256);
    }

    #[test]
    fn ogg_reserve_uses_decoded_duration_not_12x_compressed_size() {
        // A highly compressed 10 KB voice note lasting 30s at 48kHz mono PCM16 needs 2,880,000 bytes (not 120 KB!).
        let res = ogg_decoded_reserve_bytes(10_240, Some(30.0), 1);
        assert_eq!(res, Some(2_880_000));
        // A 500s stereo Ogg bomb exceeds 16 MiB PCM budget and is rejected.
        assert_eq!(ogg_decoded_reserve_bytes(100_000, Some(500.0), 2), None);
    }
}
