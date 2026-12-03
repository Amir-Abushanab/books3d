//! The pointer, as a straight line through its recent samples. Browsers deliver pointer events
//! unevenly (batched per frame, sometimes two in one millisecond), so the last two samples make a
//! noisy velocity. A least-squares line over the last `WINDOW` seconds gives the grab a smooth target
//! at every physics step and a release velocity that matches the flick.

use glam::Vec2;

/// How much history the fit uses, in seconds.
const WINDOW: f64 = 0.08;
/// How far past the newest sample the line may be read, in seconds (a step can land just after it).
const HORIZON: f64 = 0.016;

#[derive(Default)]
pub(crate) struct PointerTrack {
    samples: Vec<(f64, Vec2)>,
}

impl PointerTrack {
    pub(crate) fn clear(&mut self) {
        self.samples.clear();
    }

    pub(crate) fn push(&mut self, t: f64, p: Vec2) {
        // Out-of-order or duplicate timestamps: keep the newest position for that time.
        while let Some(&(last, _)) = self.samples.last() {
            if last >= t {
                self.samples.pop();
            } else {
                break;
            }
        }
        self.samples.push((t, p));
        let keep_from = t - WINDOW;
        let old = self.samples.iter().take_while(|s| s.0 < keep_from).count();
        // Keep at least two samples so a slow drag still has a line.
        let old = old.min(self.samples.len().saturating_sub(2));
        self.samples.drain(..old);
    }

    /// The fitted position and velocity at time `t` (clamped to the samples' span plus `HORIZON`).
    pub(crate) fn at(&self, t: f64) -> Option<(Vec2, Vec2)> {
        let &(t_last, p_last) = self.samples.last()?;
        if self.samples.len() < 2 {
            return Some((p_last, Vec2::ZERO));
        }
        let n = self.samples.len() as f64;
        let mean_t = self.samples.iter().map(|s| s.0).sum::<f64>() / n;
        let (mut sx, mut sy) = (0.0f64, 0.0f64);
        let mut stt = 0.0f64;
        let (mut mx, mut my) = (0.0f64, 0.0f64);
        for &(st, p) in &self.samples {
            mx += f64::from(p.x);
            my += f64::from(p.y);
            let dt = st - mean_t;
            stt += dt * dt;
            sx += dt * f64::from(p.x);
            sy += dt * f64::from(p.y);
        }
        mx /= n;
        my /= n;
        if stt <= 1e-12 {
            return Some((p_last, Vec2::ZERO));
        }
        let (vx, vy) = (sx / stt, sy / stt);
        let t = t.min(t_last + HORIZON);
        let dt = t - mean_t;
        Some((Vec2::new((mx + vx * dt) as f32, (my + vy * dt) as f32), Vec2::new(vx as f32, vy as f32)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_a_noisy_flick() {
        let mut p = PointerTrack::default();
        let v = Vec2::new(-3.0, 1.0);
        // Uneven timestamps and ±2 mm jitter, as coalesced pointer events arrive.
        let mut t = 0.0;
        for i in 0..20 {
            t += if i % 3 == 0 { 0.002 } else { 0.009 };
            let jitter = if i % 2 == 0 { 0.002 } else { -0.002 };
            p.push(t, v * t as f32 + Vec2::splat(jitter));
        }
        let (pos, vel) = p.at(t).unwrap();
        assert!((vel - v).length() < 0.15, "velocity {vel}");
        assert!((pos - v * t as f32).length() < 0.005, "position {pos}");
    }

    #[test]
    fn one_sample_is_a_still_point() {
        let mut p = PointerTrack::default();
        p.push(1.0, Vec2::new(0.5, 0.2));
        assert_eq!(p.at(2.0), Some((Vec2::new(0.5, 0.2), Vec2::ZERO)));
    }
}
