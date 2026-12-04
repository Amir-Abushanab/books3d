//! A zine's own rules: its paper, its spread lying level, its fanned reveal. A book holds them by
//! reference (`Book::set_zine`), so a host can load them only when it shows a zine (the web build
//! downloads them as a part of the engine); `ZINE` is them.

use crate::curve::{clamp01, smoothstep01, Curve};
use crate::{Book, Params};
use std::f32::consts::PI;

/// A zine's paper: stiffer, more damped, bending half as far, its leaves rolled 45° as they turn.
const STIFFNESS: f32 = 1.111_683;
const DAMPING: f32 = 0.4;
const BEND: f32 = 0.5;
const ROLL: f32 = 45.0 * PI / 180.0;

/// What makes a book a zine, for `Book::set_zine`.
pub trait Zine: Sync {
    /// Its paper's stiffness and damping, over the feel's.
    fn paper(&self, params: &mut Params);
    /// Its leaves at rest, open: the angles their ends lie at on the left and the right, in the page
    /// frame (rolled 45°, bent half as far as a book's).
    fn ends(&self, book: &Book) -> [f32; 2];
    /// A block's curve (`left` mirrors it onto the left side).
    fn block_curve(&self, book: &Book, left: bool) -> Curve;
    /// Live leaf `i` of `w`: its extra curl and its roll at the spine. `since`: milliseconds since the
    /// reveal; `prog`: how far over it is (0…1); `side`: the book's own curl for it; `open2`: the
    /// page progress squared; `angle`: its angle.
    fn leaf(&self, i: usize, w: usize, since: Option<f32>, prog: f32, side: f32, open2: f32, angle: f32) -> (f32, f32);
}

pub struct Rules;

/// A zine's rules.
pub static ZINE: Rules = Rules;

impl Zine for Rules {
    fn paper(&self, params: &mut Params) {
        params.stiffness = STIFFNESS;
        params.damping = DAMPING;
    }

    fn ends(&self, book: &Book) -> [f32; 2] {
        let o2 = book.open * book.open;
        let s = book.params.sweep() * (1.0 - book.params.end_reverse) * BEND;
        let pushed = book.pushed();
        [o2 * (ROLL + s * (1.0 - pushed)), -o2 * (ROLL + s * pushed)]
    }

    fn block_curve(&self, book: &Book, left: bool) -> Curve {
        let o2 = book.open * book.open;
        let pushed = book.pushed();
        let a = clamp01(if left { 1.0 - pushed } else { pushed });
        let p = &book.params;
        let mut c = Curve::new(p.sweep(), p.stack_front_power, p.end_reverse, p.reverse_power, 0.0, book.thin(), (if left { a } else { -a }) * o2 * BEND);
        c.base = if left { ROLL } else { -ROLL } * o2;
        c
    }

    fn leaf(&self, i: usize, w: usize, since: Option<f32>, prog: f32, side: f32, open2: f32, angle: f32) -> (f32, f32) {
        // A zine opens fanned, then collapses leaf by leaf from the back: an extra curl that fades
        // 1.2 s × its share after the reveal, over 0.8 s, lifting each leaf toward upright from
        // whichever side it lies on.
        let r = if w > 1 { (w - 1 - i) as f32 / (w - 1) as f32 } else { 0.0 };
        let fan = since.map_or(0.0, |since| r * (1.0 - smoothstep01((since - 1200.0 * r) / 800.0)));
        let fan = fan * (1.0 - 2.0 * prog);
        ((side + fan) * open2 * BEND, -ROLL * angle.cos() * open2)
    }
}
