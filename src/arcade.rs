use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Tracks rolling typing speed (WPM) and arcade keystroke combos.
#[derive(Debug)]
pub struct ArcadeTracker {
    timestamps: VecDeque<Instant>,
    last_key: Option<Instant>,
    pub combo: u32,
    pub best_combo: u32,
}

impl Default for ArcadeTracker {
    fn default() -> Self {
        Self {
            timestamps: VecDeque::with_capacity(128),
            last_key: None,
            combo: 0,
            best_combo: 0,
        }
    }
}

impl ArcadeTracker {
    pub fn record_keystroke(&mut self, now: Instant) {
        self.timestamps.push_back(now);
        while let Some(&front) = self.timestamps.front() {
            if now.duration_since(front) > Duration::from_secs(6) {
                self.timestamps.pop_front();
            } else {
                break;
            }
        }
        if let Some(prev) = self.last_key {
            if now.duration_since(prev) <= Duration::from_millis(900) {
                self.combo += 1;
            } else {
                self.combo = 1;
            }
        } else {
            self.combo = 1;
        }
        if self.combo > self.best_combo {
            self.best_combo = self.combo;
        }
        self.last_key = Some(now);
    }

    /// Approximate rolling words-per-minute over the last 6 seconds.
    pub fn wpm(&mut self, now: Instant) -> u32 {
        while let Some(&front) = self.timestamps.front() {
            if now.duration_since(front) > Duration::from_secs(6) {
                self.timestamps.pop_front();
            } else {
                break;
            }
        }
        if let Some(prev) = self.last_key {
            if now.duration_since(prev) > Duration::from_millis(1200) {
                self.combo = 0;
            }
        }
        let chars = self.timestamps.len() as f32;
        ((chars / 5.0) * 10.0).round() as u32
    }

    pub fn hud_label(&mut self, now: Instant) -> Option<String> {
        let wpm = self.wpm(now);
        if self.combo >= 3 || wpm >= 20 {
            Some(format!("⚡ {wpm} WPM · x{}", self.combo.max(1)))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_builds_on_fast_keys_and_resets_after_pause() {
        let mut a = ArcadeTracker::default();
        let t0 = Instant::now();
        a.record_keystroke(t0);
        a.record_keystroke(t0 + Duration::from_millis(100));
        a.record_keystroke(t0 + Duration::from_millis(200));
        assert_eq!(a.combo, 3);
        assert_eq!(a.best_combo, 3);
        assert!(a.hud_label(t0 + Duration::from_millis(250)).is_some());

        a.record_keystroke(t0 + Duration::from_secs(3));
        assert_eq!(a.combo, 1);
    }
}
