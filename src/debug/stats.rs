//! Polling stats: frequency, jitter, dropped frames.

use std::collections::VecDeque;
use std::time::Instant;

pub struct PollStats {
    timestamps: VecDeque<Instant>,
    max_samples: usize,
}

impl PollStats {
    pub fn new(max_samples: usize) -> Self {
        Self {
            timestamps: VecDeque::with_capacity(max_samples),
            max_samples,
        }
    }

    pub fn push(&mut self, now: Instant) {
        if self.timestamps.len() >= self.max_samples {
            self.timestamps.pop_front();
        }
        self.timestamps.push_back(now);
    }

    pub fn frequency_hz(&self) -> f32 {
        if self.timestamps.len() < 2 {
            return 0.0;
        }
        let first = self.timestamps.front().unwrap();
        let last = self.timestamps.back().unwrap();
        let dur = last.duration_since(*first).as_secs_f32();
        if dur <= 0.0 {
            return 0.0;
        }
        (self.timestamps.len() - 1) as f32 / dur
    }
}
