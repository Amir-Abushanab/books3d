//! Reading on a phone: the open book is zoomed so one page fills the screen, and a finger pans
//! between the two pages. Past the ends the view gives like rubber; let go and it springs to the
//! nearer page (looking ahead along the finger's speed). Two fingers zoom. Each axis follows its
//! target on a damped spring.

/// The spring: stiffness, and damping ratio.
const STIFFNESS: f32 = 140.0;
const DAMPING_RATIO: f32 = 0.75;
/// Beyond the bounds a pan moves 0.28 of the finger, a zoom 0.35.
const PAN_RUBBER: f32 = 0.28;
const ZOOM_RUBBER: f32 = 0.35;
/// Zoom relative to fitting a page: from half to twice.
const ZOOM_MIN: f32 = 0.5;
const ZOOM_MAX: f32 = 2.0;
/// The release looks this far ahead along the finger's speed to pick a page.
const LOOK_AHEAD: f32 = 0.18;
/// Opening, the view eases onto the page over 250 ms.
const FRAME_MS: f32 = 250.0;
/// A press held this long without moving more than the slop takes the page instead.
pub const HOLD_MS: f64 = 300.0;
pub const SLOP: f32 = 8.0;

/// One axis on its spring.
#[derive(Clone, Copy, Debug, Default)]
struct Axis {
    x: f32,
    v: f32,
    target: f32,
}

impl Axis {
    /// Semi-implicit Euler, `dt` clamped to 0.1 ms … 50 ms.
    fn step(&mut self, dt: f32) {
        let dt = dt.clamp(1e-4, 0.05);
        let a = -STIFFNESS * (self.x - self.target) - 2.0 * DAMPING_RATIO * STIFFNESS.sqrt() * self.v;
        self.v += a * dt;
        self.x += self.v * dt;
    }
}

/// Past `lo`…`hi`, a value moves only `k` of the way.
fn rubber(x: f32, lo: f32, hi: f32, k: f32) -> f32 {
    if x < lo {
        lo + (x - lo) * k
    } else if x > hi {
        hi + (x - hi) * k
    } else {
        x
    }
}

#[derive(Clone, Copy, Debug)]
enum Touch {
    /// One finger panning: where the pan and the finger were when it started.
    Pan { pan0: f32, x0: f32, last_x: f32, last_t: f64 },
    /// Two fingers: the zoom and their spread when the second came down, and the pan then.
    Pinch { zoom0: f32, spread0: f32, pan0: f32, mid0: f32 },
}

/// The read view: a zoom (1 fits one page to the screen's width) and a horizontal pan in pixels
/// (0 centres the spine; the left page at `+page`, the right at `−page`).
#[derive(Clone, Debug, Default)]
pub struct ReadView {
    zoom: Axis,
    pan: Axis,
    /// How far each page's middle is from the spine on screen at zoom 1 (pixels).
    page: f32,
    /// Which page is in view: −1 left, +1 right.
    side: f32,
    touch: Option<Touch>,
    /// Pixels per second of the finger, smoothed.
    vel: f32,
    framing: Option<f32>,
}

impl ReadView {
    /// A view on the right page at fit, framing in from zoom `from` over 250 ms.
    pub fn new(page: f32, from: f32) -> Self {
        let mut r = Self { page, side: 1.0, ..Default::default() };
        r.zoom = Axis { x: from, v: 0.0, target: 1.0 };
        r.pan = Axis { x: 0.0, v: 0.0, target: -page };
        r.framing = Some(0.0);
        r
    }

    pub fn zoom(&self) -> f32 {
        self.zoom.x.max(0.05)
    }

    pub fn pan(&self) -> f32 {
        self.pan.x
    }

    /// Which page is in view: −1 the left, +1 the right.
    pub fn side(&self) -> f32 {
        self.side
    }

    /// The page middles moved (a resize, the book rolling as it is read).
    pub fn set_page(&mut self, page: f32) {
        self.page = page;
        if self.touch.is_none() {
            self.pan.target = -self.side * page * self.zoom.target;
        }
    }

    /// Shows the left (−1) or right (+1) page.
    pub fn show(&mut self, side: f32) {
        self.side = side.signum();
        self.pan.target = -self.side * self.page * self.zoom.target;
    }

    /// The pan's bounds at the current zoom: from the right page's middle to the left's.
    fn bounds(&self) -> (f32, f32) {
        let p = self.page * self.zoom.x.max(ZOOM_MIN);
        (-p, p)
    }

    /// Whether the pan rests at its bound on the side a finger moving `dx` pixels is pushing
    /// toward (so a swipe that way turns the page instead).
    pub fn at_edge(&self, dx: f32) -> bool {
        let (lo, hi) = self.bounds();
        if dx < 0.0 {
            self.pan.x <= lo + 1.0
        } else {
            self.pan.x >= hi - 1.0
        }
    }

    /// A finger came down at `x`, `t` ms.
    pub fn press(&mut self, x: f32, t: f64) {
        self.framing = None;
        self.touch = Some(Touch::Pan { pan0: self.pan.x, x0: x, last_x: x, last_t: t });
        self.vel = 0.0;
        self.pan.v = 0.0;
    }

    /// A second finger came down: `spread` pixels from the first, their middle at `mid`.
    pub fn pinch(&mut self, spread: f32, mid: f32) {
        self.framing = None;
        self.touch = Some(Touch::Pinch { zoom0: self.zoom.x, spread0: spread.max(1.0), pan0: self.pan.x, mid0: mid });
    }

    /// The finger(s) moved: one at `x`, or two `spread` apart around `mid`.
    pub fn drag(&mut self, x: f32, spread: Option<f32>, t: f64) {
        match (self.touch, spread) {
            (Some(Touch::Pan { pan0, x0, last_x, last_t }), None) => {
                let (lo, hi) = self.bounds();
                self.pan.x = rubber(pan0 + x - x0, lo, hi, PAN_RUBBER);
                self.pan.target = self.pan.x;
                let dt = (t - last_t) as f32;
                if dt > 0.0 {
                    self.vel = 0.4 * self.vel + (x - last_x) / dt * 600.0;
                }
                self.touch = Some(Touch::Pan { pan0, x0, last_x: x, last_t: t });
            }
            (Some(Touch::Pinch { zoom0, spread0, pan0, mid0 }), Some(spread)) => {
                let z = rubber(zoom0 * spread / spread0, ZOOM_MIN, ZOOM_MAX, ZOOM_RUBBER);
                self.zoom.x = z;
                self.zoom.target = z;
                // The point under the fingers stays under them.
                self.pan.x = pan0 * z / zoom0 + (x - mid0);
                self.pan.target = self.pan.x;
            }
            _ => {}
        }
    }

    /// The fingers lifted: the zoom springs back into range, the pan to the nearer page looking
    /// ahead along the finger's speed.
    pub fn release(&mut self) {
        let Some(touch) = self.touch.take() else { return };
        self.zoom.target = self.zoom.x.clamp(ZOOM_MIN, ZOOM_MAX);
        let ahead = self.pan.x + if matches!(touch, Touch::Pan { .. }) { self.vel * LOOK_AHEAD } else { 0.0 };
        self.side = if ahead > 0.0 { -1.0 } else { 1.0 };
        self.pan.target = -self.side * self.page * self.zoom.target;
        self.pan.v = if matches!(touch, Touch::Pan { .. }) { self.vel } else { 0.0 };
    }

    /// The finger went to the page (held, or swiping on past the end of the pan): the view lets go
    /// of it where it is, without the finger's throw, and settles on the page it shows.
    pub fn hand_over(&mut self) {
        self.vel = 0.0;
        self.release();
    }

    /// Whether fingers are on it.
    pub fn touched(&self) -> bool {
        self.touch.is_some()
    }

    /// One frame of `dt` seconds. Returns whether it is still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        if let Some(ms) = &mut self.framing {
            // Opening: tracks the framing with a smoothstep over 250 ms.
            *ms += dt * 1000.0;
            let k = crate::curve::smoothstep01(*ms / FRAME_MS);
            self.zoom.x += (self.zoom.target - self.zoom.x) * k;
            self.pan.x += (self.pan.target - self.pan.x) * k;
            if *ms >= FRAME_MS {
                self.framing = None;
            }
            return true;
        }
        if self.touch.is_some() {
            return true;
        }
        let (z0, p0) = (self.zoom.x, self.pan.x);
        self.zoom.step(dt);
        self.pan.step(dt);
        let settled = (self.zoom.x - z0).abs() < 1e-4 && (self.pan.x - p0).abs() < 0.05 && self.pan.v.abs() < 0.5 && self.zoom.v.abs() < 0.5;
        if settled {
            self.zoom.x = self.zoom.target;
            self.pan.x = self.pan.target;
            self.zoom.v = 0.0;
            self.pan.v = 0.0;
        }
        !settled
    }
}
