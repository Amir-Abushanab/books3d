//! The fixed clock. The page physics always steps at `hz`, whatever the display's refresh rate or a
//! frame's hiccup, so a turn feels the same on a 60 Hz laptop, a 120 Hz phone and a throttled tab.
//! Frames carry the leftover time; the renderer blends the last two steps by `alpha`.

/// The longest stretch one `advance` will simulate. A tab that was hidden for a minute resumes from
/// where it was instead of running a minute of physics in one frame.
const MAX_CATCH_UP: f64 = 0.1;

pub(crate) struct Clock {
    hz: f64,
    /// When step 0 happened, in seconds; `None` before the first `advance`.
    origin: Option<f64>,
    /// Steps run since `origin`.
    done: u64,
    /// Where `now` was, in steps since `origin` (fractional).
    at: f64,
}

impl Clock {
    pub(crate) fn new(hz: f64) -> Self {
        Self { hz, origin: None, done: 0, at: 0.0 }
    }

    pub(crate) fn step(&self) -> f64 {
        1.0 / self.hz
    }

    /// How many fixed steps to run to reach `now` (seconds). Counted from a fixed origin rather than
    /// summed frame by frame, so every frame rate lands on exactly the same steps.
    pub(crate) fn advance(&mut self, now: f64) -> u32 {
        let origin = *self.origin.get_or_insert(now);
        let mut at = (now - origin) * self.hz;
        let max = MAX_CATCH_UP * self.hz;
        if at - self.done as f64 > max {
            // Skip the gap: move the origin so `now` is `max` steps ahead.
            let skip = at - self.done as f64 - max;
            self.origin = Some(origin + skip / self.hz);
            at -= skip;
        }
        self.at = at.max(self.done as f64);
        let target = (self.at + 1e-9).floor() as u64;
        let n = target.saturating_sub(self.done);
        self.done = self.done.max(target);
        n as u32
    }

    /// How far between the last two steps `now` is, 0 to 1.
    pub(crate) fn alpha(&self) -> f32 {
        (self.at - self.done as f64).clamp(0.0, 1.0) as f32
    }

    /// The time the last completed step stands for (seconds).
    pub(crate) fn sim_time(&self) -> f64 {
        self.origin.unwrap_or(0.0) + self.done as f64 / self.hz
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_add_up_whatever_the_frame_rate() {
        for fps in [30.0, 60.0, 90.0, 120.0, 144.0, 240.0] {
            let mut c = Clock::new(120.0);
            let mut steps = 0;
            let frames = (fps * 2.0) as u32;
            for f in 0..=frames {
                steps += c.advance(f64::from(f) / fps);
            }
            assert_eq!(steps, 240, "{fps} fps");
        }
    }

    #[test]
    fn a_long_pause_is_not_replayed() {
        let mut c = Clock::new(120.0);
        c.advance(0.0);
        assert_eq!(c.advance(60.0), 12);
    }
}
