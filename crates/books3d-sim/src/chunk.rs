//! Turning many leaves at once: one block of leaves posed with the same curve as a single leaf,
//! lifted off the stack at the spine while it goes. A jump of more than three leaves turns as one
//! chunk; so does a bunch gathered at the fore-edge with the mouse and flicked over.

use crate::curve::{clamp01, smoothstep};
use crate::CurlUniforms;
use std::f32::consts::PI;

/// How the chunk is moving.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// A jump: over its duration, after 120 ms.
    Turn,
    /// Gathered at the edge: lifting, waiting for a flick.
    Gather,
    /// Let go of a gather: on to the far side (`target` 1) or back (0).
    Release { target: f32 },
    /// Arrived: held a few frames while the leaves under it settle, then gone.
    Landed { frames: u32 },
}

#[derive(Clone, Debug)]
pub struct Chunk {
    /// The leaves turning together.
    pub lo: usize,
    pub hi: usize,
    pub forward: bool,
    pub phase: Phase,
    /// 0 lying where it started … 1 on the far side.
    pub progress: f32,
    /// How far it is lifted off the stack at the spine (0…1).
    pub lift: f32,
    /// A gesture's chunk lifts higher.
    pub gesture: bool,
    pub start_ms: f64,
    pub duration_ms: f32,
    /// A gathered chunk's top leaf stays live and turns on it with its own curl (see `handoff`): the
    /// roll the chunk takes on from it, and how high up the page it was held (0 at the foot).
    pub curl: CurlUniforms,
    pub grab_v: f32,
    /// A jump's chunk takes over from the live leaves it gathers up: it starts this far (in leaves)
    /// under its own place, the face it shows where the top leaf's was, and comes up as it lifts.
    pub seat: f32,
}

/// The lift at the spine at full lift: a jump's chunk, and a gathered one.
const LIFT_TURN: f32 = 7.0 * PI / 180.0;
const LIFT_GESTURE: f32 = 16.0 * PI / 180.0;
/// A gathered chunk's twist at full lift: the corner nearer the hand rises this much more than the
/// other.
const TWIST: f32 = 26.0 * PI / 180.0;

/// A face that takes over from another half a leaf away (a block's or a chunk's from a live leaf's, or
/// the other way) settles into its own place at this rate (1/s): most of the way in a tenth of a second.
pub(crate) const SEAT_RATE: f32 = 22.0;

/// Landed, what is left of a chunk's lift goes at this rate (1/s).
const LANDED_RATE: f32 = 18.0;

/// A jump of `count` leaves takes 700 ms, a little more the more there are, at most 1.1 s.
pub fn duration_ms(count: usize) -> f32 {
    (700.0 + 45.0 * (count.max(1) as f32).log2()).clamp(700.0, 1100.0)
}

/// A jump's progress at `t` (0…1 of its duration): quick through the middle (the inverse of a
/// smoothstep over a half-cosine), from 3% to 90%, then 1 on landing.
pub fn turn_progress(t: f32) -> f32 {
    if t >= 1.0 {
        return 1.0;
    }
    let c = 0.5 - 0.5 * (PI * clamp01(t)).cos();
    0.03 + 0.87 * (0.5 - ((1.0 - 2.0 * c).clamp(-1.0, 1.0).asin() / 3.0).sin())
}

impl Chunk {
    pub fn new(lo: usize, hi: usize, forward: bool, gesture: bool, now: f64) -> Self {
        Self {
            lo,
            hi,
            forward,
            phase: if gesture { Phase::Gather } else { Phase::Turn },
            progress: 0.0,
            lift: 0.0,
            gesture,
            start_ms: now,
            duration_ms: duration_ms(hi - lo),
            curl: CurlUniforms::default(),
            grab_v: 0.5,
            seat: 0.0,
        }
    }

    pub fn count(&self) -> usize {
        self.hi - self.lo
    }

    pub fn contains(&self, leaf: usize) -> bool {
        (self.lo..self.hi).contains(&leaf)
    }

    /// The reading index it lands on.
    pub fn to(&self) -> usize {
        if self.forward {
            self.hi
        } else {
            self.lo
        }
    }

    /// The reading index it left from.
    pub fn from(&self) -> usize {
        if self.forward {
            self.lo
        } else {
            self.hi
        }
    }

    /// Where the reading position is while it turns (a fraction of a leaf in between).
    pub fn split(&self) -> f32 {
        let s = smoothstep(0.03, 0.9, self.progress) * self.count() as f32;
        if self.forward {
            self.lo as f32 + s
        } else {
            self.hi as f32 - s
        }
    }

    /// Its angle at the spine: 0 lying on the right, π on the left.
    pub fn angle(&self) -> f32 {
        (if self.forward { self.progress } else { 1.0 - self.progress }) * PI
    }

    /// The lift at the spine (radians), lifting away from whichever side it lies on.
    pub fn spine_lift(&self, open2: f32) -> f32 {
        let k = smoothstep(0.03, 0.9, self.angle() / PI);
        let amp = if self.gesture { LIFT_GESTURE } else { LIFT_TURN };
        (1.0 - 2.0 * k) * amp * self.lift * open2
    }

    /// A gathered chunk's leaf toward the reader (its first going forward, its last going back): it
    /// stays live, drawn over the chunk, and the chunk curls with it.
    pub fn handoff(&self) -> Option<usize> {
        self.gesture.then(|| if self.forward { self.lo } else { self.hi - 1 })
    }

    /// The twist across the page's height (radians at the end nearer where it was held, none at the
    /// other end), lifting away from whichever side it lies on: a gathered chunk's only.
    pub fn twist(&self, open2: f32) -> f32 {
        let k = smoothstep(0.03, 0.9, self.angle() / PI);
        if self.gesture {
            (1.0 - 2.0 * k) * TWIST * self.lift * open2
        } else {
            0.0
        }
    }

    /// How far along the twist a height `v` (0 at the foot, 1 at the head) is: from the end away from
    /// the hand (0) to the end nearer it (1). Held near the middle of its height the two ends share
    /// it (both half way at the very middle), so the twist goes over from one end to the other as the
    /// hand moves along the edge, where it used to flip from the foot to the head in one frame.
    pub fn twist_at(&self, v: f32) -> f32 {
        let head = smoothstep(0.3, 0.7, self.grab_v);
        clamp01(v * head + (1.0 - v) * (1.0 - head))
    }

    /// One frame of `dt` seconds at `now` ms. Returns true on the frame it lands.
    pub fn step(&mut self, dt: f32, now: f64) -> bool {
        let dt = dt.min(0.05);
        let ms = (now - self.start_ms) as f32;
        self.seat *= (-SEAT_RATE * dt).exp();
        if self.seat < 0.01 {
            self.seat = 0.0;
        }
        match self.phase {
            Phase::Turn => {
                let t = clamp01((ms - 120.0) / self.duration_ms);
                self.progress = turn_progress(t);
                // (Landing, its progress steps from 0.9 to 1, where its lift would drop from a fifth to
                // nothing at once: it keeps the lift it came in with, which goes as it lies there.)
                if t >= 1.0 {
                    self.phase = Phase::Landed { frames: 0 };
                    return true;
                }
                self.lift = smoothstep(0.0, 150.0, ms) * (1.0 - smoothstep(0.65, 1.0, self.progress));
            }
            Phase::Gather => {
                self.lift += (1.0 - self.lift) * (1.0 - (-12.0 * dt).exp());
                self.progress += (0.0 - self.progress) * (1.0 - (-14.0 * dt).exp());
            }
            Phase::Release { target } => {
                let d = target - self.progress;
                let step = (d.abs() * (1.0 - (-7.0 * dt).exp())).max(0.9 * dt);
                self.progress = if d.abs() <= step { target } else { self.progress + step * d.signum() };
                let lift_target = if target >= 1.0 { 1.0 - smoothstep(0.55, 0.95, self.progress) } else { 0.0 };
                self.lift += (lift_target - self.lift) * (1.0 - (-10.0 * dt).exp());
                if self.progress == target && (target >= 1.0 || self.lift < 0.01) {
                    self.phase = Phase::Landed { frames: 0 };
                    return target >= 1.0;
                }
            }
            Phase::Landed { frames } => {
                // A bunch sent over lands while it is still a little lifted (its lift follows it down
                // at 10/s): it comes the rest of the way down here, and waits for that before it goes
                // (gone while lifted, the leaves under it showed a step down in one frame).
                self.lift *= (-LANDED_RATE * dt).exp();
                self.phase = Phase::Landed { frames: frames + 1 };
            }
        }
        false
    }

    /// Done: landed and held long enough.
    pub fn finished(&self) -> bool {
        matches!(self.phase, Phase::Landed { frames } if frames >= 4) && self.lift < 0.01
    }

    /// Lets go of a gather: on over (`commit`) or back down.
    pub fn release(&mut self, commit: bool) {
        if self.phase == Phase::Gather {
            self.phase = Phase::Release { target: if commit { 1.0 } else { 0.0 } };
        }
    }

    /// Whether it is a gathered bunch on its way back down, or just down, having turned nothing.
    pub fn settling(&self) -> bool {
        match self.phase {
            Phase::Release { target } => target < 0.5,
            Phase::Landed { .. } => !self.turned(),
            _ => false,
        }
    }

    /// Whether it went over (a cancelled gather lands back where it was).
    pub fn turned(&self) -> bool {
        self.progress >= 1.0
    }
}
