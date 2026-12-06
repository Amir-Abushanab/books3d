//! Opening and closing the book: two tweens, the boards' swing ("cover progress") and the pages'
//! reveal ("page progress"). The pages start once the boards are halfway; closing runs both back to 0
//! at once, with each frame's step capped at 34 ms so a slow frame can't snap the book shut.

/// How long the boards take to open (or close) all the way, and the pages.
const COVER_MS: f32 = 980.0;
const PAGE_MS: f32 = 900.0;
/// The pages start once the boards are this far open.
const PAGES_AFTER: f32 = 0.5;
/// The largest step of the closing clock.
const CLOSING_STEP_MS: f32 = 34.0;

pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t;
    1.0 - u * u * u
}

fn ease_in_quad(t: f32) -> f32 {
    t * t
}

/// Slow out of the gutter, then quick, then settling: `t^2.4 / (t^2.4 + (1−t)^1.1)`.
fn ease_reveal(t: f32) -> f32 {
    let a = t.powf(2.4);
    let b = (1.0 - t).powf(1.1);
    if a + b <= 0.0 {
        return t;
    }
    a / (a + b)
}

#[derive(Clone, Copy, Debug)]
struct Tween {
    from: f32,
    to: f32,
    ms: f32,
    duration: f32,
    ease: fn(f32) -> f32,
}

impl Tween {
    /// From `from` toward `to` over the share of `full` that the distance asks for (a part-open book
    /// closes in less time), never shorter than a quarter.
    fn new(from: f32, to: f32, full: f32, ease: fn(f32) -> f32) -> Self {
        Self { from, to, ms: 0.0, duration: full * (to - from).abs().max(0.25), ease }
    }

    fn value(&self) -> f32 {
        let t = (self.ms / self.duration.max(1.0)).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * (self.ease)(t)
    }

    fn done(&self) -> bool {
        self.ms >= self.duration
    }
}

#[derive(Clone, Debug)]
pub struct Look {
    /// The boards' swing, 0 closed … 1 open.
    pub cover: f32,
    /// The pages' reveal, 0 … 1.
    pub page: f32,
    opening: bool,
    cover_tween: Option<Tween>,
    page_tween: Option<Tween>,
    /// While set, an opening book's boards wait (a shelf's book coming forward out of the row first).
    pub hold: bool,
}

impl Look {
    pub fn new(open: bool) -> Self {
        let v = if open { 1.0 } else { 0.0 };
        Self { cover: v, page: v, opening: open, cover_tween: None, page_tween: None, hold: false }
    }

    /// Whether the book is opening or open (rather than closing or closed).
    pub fn opening(&self) -> bool {
        self.opening
    }

    pub fn open(&mut self) {
        if self.opening && (self.cover_tween.is_some() || self.cover >= 1.0) {
            return;
        }
        // The boards start swinging from the next step (unless held).
        self.opening = true;
        self.cover_tween = None;
        self.page_tween = None;
    }

    pub fn close(&mut self) {
        if !self.opening && (self.cover_tween.is_some() || self.cover <= 0.0) {
            return;
        }
        self.opening = false;
        self.cover_tween = (self.cover > 0.0).then(|| Tween::new(self.cover, 0.0, COVER_MS, ease_out_cubic));
        self.page_tween = (self.page > 0.0).then(|| Tween::new(self.page, 0.0, PAGE_MS, ease_out_cubic));
    }

    /// Jumps to open or closed (reduced motion).
    pub fn set(&mut self, open: bool) {
        *self = Self::new(open);
    }

    /// Whether a tween is still running.
    pub fn moving(&self) -> bool {
        self.cover_tween.is_some() || self.page_tween.is_some() || (self.opening && self.page < 1.0)
    }

    /// Advances the clocks by `ms` of wall time.
    pub fn step(&mut self, ms: f32) {
        if self.opening && self.cover_tween.is_none() && self.cover < 1.0 && !self.hold {
            self.cover_tween = Some(Tween::new(self.cover, 1.0, COVER_MS, ease_in_quad));
        }
        let ms = if self.opening { ms } else { ms.min(CLOSING_STEP_MS) };
        if let Some(t) = &mut self.cover_tween {
            t.ms += ms;
            self.cover = t.value();
            if t.done() {
                self.cover_tween = None;
            }
        }
        if self.opening && self.page_tween.is_none() && self.page < 1.0 && self.cover >= PAGES_AFTER {
            self.page_tween = Some(Tween::new(self.page, 1.0, PAGE_MS, ease_reveal));
        } else if let Some(t) = &mut self.page_tween {
            t.ms += ms;
            self.page = t.value();
            if t.done() {
                self.page_tween = None;
            }
        }
    }
}
