//! A stack: the books lie flat in piles on a board, their spines to the viewer, the first of each
//! pile on top. Every book rests on the one under it by its own thickness; their spines' edges are
//! in line along the front and they are centred across, so each book's weight, and that of all the
//! books on it, is over the one below. The track runs down each pile and on to the next.
//!
//! The book in hand is drawn straight out of its pile toward the viewer, flat, between the books
//! over and under it; once it is clear of their spines the books that were on it come down onto the
//! one that was under it (the nearest first), and it is turned up and stood on the board before its
//! pile, leaning back against the pile's front, its cover to the viewer. Going back, the pile opens
//! for it first. A hovered book comes a little way out. Opening, the book in hand is lifted off its
//! pile and carried to the row's place while the piles swing down out of the view.
//!
//! The view holds all the piles, their board and its shadow, or (too narrow for that) one pile at a
//! time, the others set off out of it along the board.
//!
//! In the piles' own frame x runs across them, y up from the board's top and z toward the viewer from
//! the line of the spines' edges.

use super::{carry, ease, jitter, stance, Dims, Placed, Slab, Solid};
use crate::curve::{smoothstep, within};
use crate::shelf::{Shelved, FACE_Z, ROW_Y, ROW_Z};
use crate::PAGE_WIDTH;
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

/// Books to a pile at most; between neighbouring piles (world).
const PILE: usize = 11;
const BETWEEN: f32 = 3.0;
/// The track: this far from one book to the next in a pile, and from a pile to the next (the row's
/// units; a drag's pixels follow them).
const STEP: f32 = 2.6;
const NEXT: f32 = 6.0;
/// Drawn out, the book in hand's fore-edge is this far clear of the spines; a hovered book comes
/// this far out.
const CLEAR: f32 = 0.8;
const HOVER: f32 = 2.0;
/// Stood before its pile it leans back this far (radians); turning up, it swings out this far
/// from the pile on its way.
const LEAN: f32 = 0.48;
const SWEEP: f32 = 5.0;
/// Coming out to open, it is first lifted this far up and toward the viewer off its pile.
const LIFT: (f32, f32) = (4.0, 7.0);
/// The board under the piles: its thickness, how far it reaches past them at the sides and the
/// back, and before the spines (the book in hand stands there).
pub const BOARD: f32 = 1.2;
const MARGIN: f32 = 3.0;
const BEFORE: f32 = 14.5;
/// The view: the piles are tipped this far toward the viewer (their tops show), zoomed to show
/// them all, board and shadow, where that leaves them `SMALL` or more of their size, else one pile
/// between two mists (each `MIST` of the way in from the view's edge); as a book comes out to open
/// they swing down out of the view about the eye by this much.
const TIP: f32 = 0.3;
const LARGE: f32 = 0.8;
const SMALL: f32 = 0.36;
const MIST: f32 = 0.2;
const SWING: f32 = 0.62;
/// The piles are tipped about this point of their frame (and held by it).
const PIVOT: Vec3 = Vec3::new(0.0, 10.0, 3.0);
/// The planks' kind, as the scenery draws it: sawn wood.
const PLANKS: u8 = 7;

/// The piles' layout.
#[derive(Clone, Debug)]
pub struct Stack {
    dims: Vec<Dims>,
    /// Each book's box lying spine out (from its fore-edge to its spine, up its spine, through it),
    /// about its pose's middle, and its box stood face-out.
    flat: Vec<Solid>,
    faced: Vec<Solid>,
    /// Each book's pile, how far its spine's back stands out past the line of the spines' edges, and
    /// how far its foremost corner does (it lies a little askew).
    pile: Vec<usize>,
    bulge: Vec<f32>,
    front: Vec<f32>,
    /// Each pile's middle across (from the first's), and the first and one past the last of its books.
    piles: Vec<f32>,
    spans: Vec<(usize, usize)>,
    /// The view at the row's plane: half its width and height; and the eye.
    half: f32,
    high: f32,
    eye: Vec3,
    /// How the piles are framed in it: how far the view zooms out, how high they are held, and
    /// whether they all show (else one pile does).
    zoom: f32,
    lift: f32,
    whole: bool,
}

impl Stack {
    pub fn new(dims: Vec<Dims>) -> Self {
        let n = dims.len();
        let flat: Vec<Solid> = dims.iter().map(Dims::solid).collect();
        let faced: Vec<Solid> = dims.iter().map(Dims::faced).collect();
        let count = n.div_ceil(PILE).max(1);
        // Balanced: the first piles take one more where they don't share evenly.
        let pile: Vec<usize> = (0..n).map(|i| (0..count).find(|p| i < (p + 1) * (n / count) + (p + 1).min(n % count)).unwrap_or(0)).collect();
        let spans: Vec<(usize, usize)> =
            (0..count).map(|p| (pile.iter().position(|q| *q == p).unwrap_or(0), pile.iter().rposition(|q| *q == p).map_or(0, |i| i + 1))).collect();
        // The spine's edge is where the block begins: the back's bulge, the headbands or a coil stand
        // out past it.
        let bulge = (0..n).map(|i| (-flat[i].lo.x - 0.5 * PAGE_WIDTH * dims[i].depth / (PAGE_WIDTH + crate::BOARD_OVERHANG)).max(0.0)).collect();
        let bulge: Vec<f32> = bulge;
        let front = (0..n)
            .map(|i| {
                let (sin, cos) = Self::askew(i).abs().sin_cos();
                let s = flat[i].size();
                bulge[i] - 0.5 * s.x + 0.5 * s.x * cos + 0.5 * s.y * sin
            })
            .collect();
        let mut new = Self {
            dims,
            flat,
            faced,
            pile,
            bulge,
            front,
            piles: Vec::new(),
            spans,
            half: 26.8,
            high: 16.75,
            eye: Vec3::new(0.0, ROW_Y, 54.0),
            zoom: 1.0,
            lift: 0.0,
            whole: true,
        };
        new.frame();
        new
    }

    /// How far askew book `i` lies in its pile (radians, about the upright).
    fn askew(i: usize) -> f32 {
        0.03 * jitter(i, 2)
    }

    /// The track: down each pile, and a longer step to the next.
    pub fn slots(&self) -> Vec<f32> {
        let mut t = 0.0;
        (0..self.dims.len())
            .map(|i| {
                if i > 0 {
                    t += if self.pile[i] != self.pile[i - 1] { NEXT } else { STEP };
                }
                t
            })
            .collect()
    }

    /// How long pile `p` is: as its longest book (they lie along it).
    fn long(&self, p: usize) -> f32 {
        self.flat.iter().take(self.spans[p].1).skip(self.spans[p].0).fold(0.0f32, |m, b| m.max(b.size().y))
    }

    /// Sets the piles along the board, `gap(a, b)` between the middles of two neighbours as long as
    /// `a` and `b`.
    fn space(&mut self, gap: impl Fn(f32, f32) -> f32) {
        let mut x = 0.0;
        self.piles = (0..self.spans.len())
            .map(|p| {
                if p > 0 {
                    x += gap(self.long(p - 1), self.long(p));
                }
                x
            })
            .collect();
    }

    /// The piles' whole width, and the widest pile's.
    fn widths(&self) -> (f32, f32) {
        let last = self.piles.len().saturating_sub(1);
        let widest = (0..self.piles.len()).map(|p| self.long(p)).fold(0.0f32, f32::max);
        (self.piles.last().copied().unwrap_or(0.0) + 0.5 * (self.long(0) + self.long(last)), widest)
    }

    /// The view at the row's plane (half its width and height) and the eye. Returns how far it zooms
    /// out.
    pub fn view(&mut self, half: f32, high: f32, eye: Vec3) -> f32 {
        (self.half, self.high, self.eye) = (half, high, eye);
        self.frame();
        self.zoom
    }

    /// Frames the piles in the view: all of them with their board and its shadow, or (where that
    /// would leave them too small) one pile between the mists, its neighbours set off out of the
    /// view; up the view, the board's near edge and the tallest thing on it are as far from its
    /// edges.
    fn frame(&mut self) {
        self.space(|a, b| 0.5 * (a + b) + BETWEEN);
        let (all, one) = self.widths();
        let deepest = self.flat.iter().map(|b| b.size().x).fold(0.0f32, f32::max);
        let tip = Quat::from_rotation_x(TIP);
        // A point of the piles' frame (across from the view's middle) as the eye sees it at the
        // row's own size: across and up from the piles' anchor, and how far off.
        let depth = self.eye.z - ROW_Z - FACE_Z;
        let seen = |x: f32, y: f32, z: f32| {
            let r = tip * (Vec3::new(x, y, z) - PIVOT);
            (r.x, r.y, depth - r.z)
        };
        let unit = self.eye.z - ROW_Z;
        // Up the view: the board's edges with the shadow under them, every pile's top, and the
        // tallest book of each stood before it or on its way up (cornerwise).
        let mut ups = vec![seen(0.0, -BOARD - 1.0, BEFORE + 0.5), seen(0.0, -BOARD, -deepest - MARGIN)];
        for &(from, to) in &self.spans {
            let top: f32 = self.flat.iter().take(to).skip(from).map(|b| b.size().z).sum();
            let cornerwise = self.faced.iter().take(to).skip(from).map(|b| b.size().x.hypot(b.size().y)).fold(0.0f32, f32::max);
            ups.extend([seen(0.0, top, 0.5), seen(0.0, top, -deepest), seen(0.0, 0.92 * cornerwise, 9.0)]);
        }
        let mut lift = ROW_Y;
        let mut tall = 1.0f32;
        for _ in 0..4 {
            let v = |&(_, y, d): &(f32, f32, f32)| (lift + y - self.eye.y) / d;
            let (lo, hi) = ups.iter().map(v).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
            lift -= 0.5 * (lo + hi) * depth;
            tall = 0.5 * (hi - lo);
        }
        let up = 0.94 * self.high / unit / tall;
        // Across: the board's near corners and their shadow; or one pile's ends, inside the mists.
        let across = |x: f32, z: f32| {
            let (x, _, d) = seen(x, 0.0, z);
            self.half / unit / (x / d)
        };
        let whole = 0.97 * across(0.5 * all + MARGIN + 1.2, BEFORE);
        self.whole = whole >= SMALL;
        let wide = if self.whole { whole } else { (1.0 - MIST) * across(0.5 * one + 1.0, 2.5) };
        (self.zoom, self.lift) = (wide.min(up).min(LARGE), lift);
        if !self.whole {
            // Half the view across, at a pile's front, in the piles' own measure.
            let half = across(1.0, 0.5) / self.zoom;
            self.space(|a, b| half + 0.5 * a.max(b) + 1.0);
        }
    }

    /// How far the view is zoomed out now: back to the row's own as the book in hand comes out.
    pub fn scale(&self, lead: f32) -> f32 {
        self.zoom + (1.0 - self.zoom) * ease(lead)
    }

    /// How far book `i` is drawn out of its pile (0 … 1), how far it is turned up and stood before it
    /// (0 … 1), and how far the pile has closed over its place (0 … 1) for a book `over` places above
    /// it: by its share `s` of the row's face-out turn. It turns up only once it is out and no other
    /// book has the share that starts one out; the pile closes after it is out, the nearest book
    /// first, and is open again before it starts back in.
    fn out(s: f32) -> (f32, f32) {
        (ease(smoothstep(0.3, 0.6, s)), ease(smoothstep(0.62, 1.0, s)))
    }

    fn closed(s: f32, over: usize) -> f32 {
        let m = over.min(6) as f32;
        // (Not before it has 0.7 of the turn: until then another book may be part of the way out.)
        ease(smoothstep(0.7 + 0.01 * m, 0.8 + 0.025 * m, s))
    }

    /// Each book's height (its underside above the board) as the piles stand now.
    fn heights(&self, shelved: &[Shelved]) -> Vec<f32> {
        let mut out = vec![0.0f32; self.dims.len()];
        for &(from, to) in &self.spans {
            (from..to).for_each(|i| {
                // On every book under it: less what the pile has closed over one that is out.
                out[i] = (i + 1..to).map(|j| self.flat[j].size().z * (1.0 - Self::closed(shelved.get(j).map_or(0.0, |b| b.share), j - i - 1))).sum();
            });
        }
        out
    }

    /// Where the view is across the piles (from the first's middle): on their middle where they all
    /// show, else on the pile in hand (and its neighbour's by its share).
    fn pan(&self, shelved: &[Shelved]) -> f32 {
        if self.whole {
            return 0.5 * self.piles.last().copied().unwrap_or(0.0);
        }
        shelved.iter().enumerate().map(|(i, b)| b.share * self.piles[self.pile[i]]).sum()
    }

    /// The piles in the world as they are gone through: tipped a little toward the viewer, the pile
    /// in hand (or all of them) in the middle of the view.
    fn held(&self, shelved: &[Shelved], centre: f32) -> Affine3A {
        let anchor = Vec3::new(centre, self.lift, ROW_Z + FACE_Z);
        Affine3A::from_translation(anchor)
            * Affine3A::from_quat(Quat::from_rotation_x(TIP))
            * Affine3A::from_translation(-Vec3::new(self.pan(shelved), PIVOT.y, PIVOT.z))
    }

    /// The piles in the world: as `held`, and swung down about the eye out of the view as the book in
    /// hand comes out to open.
    pub fn world(&self, shelved: &[Shelved], centre: f32, eye: Vec3) -> Affine3A {
        let lead = shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let swing = Quat::from_rotation_x(-SWING * ease((lead - 0.1) / 0.9));
        Affine3A::from_translation(eye) * Affine3A::from_quat(swing) * Affine3A::from_translation(-eye) * self.held(shelved, centre)
    }

    /// How far before the line of the spines' edges book `j`'s front comes, lying askew as it does,
    /// between `from` and `to` across its pile (from the pile's middle).
    fn fore(&self, j: usize, from: f32, to: f32) -> f32 {
        let (sin, cos) = Self::askew(j).sin_cos();
        let s = self.flat[j].size();
        let (cx, cz) = (0.3 * jitter(j, 1), self.bulge[j] - 0.5 * s.x);
        // Along its front edge, from its middle: where it is across, and how far forward.
        let at = |x: f32| within((x - cx - 0.5 * s.x * sin) / cos, -0.5 * s.y, 0.5 * s.y);
        let fore = |u: f32| cz - u * sin + 0.5 * s.x * cos;
        fore(at(from)).max(fore(at(to)))
    }

    /// How far before the line of the spines' edges book `i`'s back foot must be, stood leaning before
    /// its pile, for book `j` of that pile (its underside at `under`, `out` further out than it lies):
    /// its back on that book's top edge, its top corner against that book's spine, or its top sloping
    /// up under it.
    fn needs(&self, i: usize, j: usize, under: f32, out: f32) -> f32 {
        let t = self.faced[i].size();
        let (sin, cos) = LEAN.sin_cos();
        let (fore, top) = (self.fore(j, -0.5 * t.x, 0.5 * t.x) + out, under + self.flat[j].size().z);
        if top <= t.y * cos {
            fore + top * sin / cos
        } else {
            fore + t.y * sin - (under - t.y * cos).max(0.0) * cos / sin
        }
    }

    /// Where book `i` stands before its pile, leaning back on it: how far before the line of the
    /// spines' edges its back foot is, for the pile as it is without it (`heights`: every book's
    /// underside): against whichever book it meets first.
    fn stood(&self, i: usize, heights: &[f32]) -> f32 {
        let (from, to) = self.spans[self.pile[i]];
        (from..to).filter(|j| *j != i).map(|j| self.needs(i, j, heights[j], 0.0)).fold(0.0f32, f32::max)
    }

    /// Each book's place: lying in its pile; a hovered one a little way out; the book in hand drawn
    /// out, turned up and stood leaning on its pile; carried to the row's place as it comes forward
    /// to open.
    pub fn place(&self, shelved: &[Shelved], centre: f32, eye: Vec3, out: &mut Vec<Placed>) {
        out.clear();
        let (swung, held) = (self.world(shelved, centre, eye), self.held(shelved, centre));
        let heights = self.heights(shelved);
        // The book turned up before each pile (if one is), and where its back foot is.
        let stood: Vec<Option<(usize, f32)>> =
            self.spans.iter().map(|&(from, to)| (from..to).find(|i| Self::out(shelved[*i].share).1 > 0.0).map(|i| (i, self.stood(i, &heights)))).collect();
        for (i, b) in shelved.iter().enumerate() {
            let d = &self.dims[i];
            // The book coming out stays in the hand: it doesn't swing away with the piles.
            let world = if b.lead > 0.0 { held } else { swung };
            let (_, tip, _) = world.to_scale_rotation_translation();
            let (slide, turn) = Self::out(b.share);
            let (from, to) = self.spans[self.pile[i]];
            let across = self.piles[self.pile[i]] + 0.3 * jitter(i, 1);
            // Lying: its spine to the viewer and its head to the left, so every spine reads the same
            // way up (a right-to-left book lies on its face for that: its spine is its cover's other
            // side).
            let lying = Quat::from_rotation_y(Self::askew(i)) * Quat::from_rotation_z(FRAC_PI_2);
            let leaning = Quat::from_rotation_x(-LEAN);
            // It is turned up over the first part of its way, well out before its pile, and then set
            // back against it as it stands.
            let (up_by, back_by) = (ease(turn / 0.6), ease((turn - 0.6) / 0.4));
            let (own, solid, hand) = d.turned(tip * lying.slerp(leaning, up_by), up_by);
            let half = 0.5 * solid.size();
            let reach = |dir: Vec3| (own * Vec3::X).dot(dir).abs() * half.x + (own * Vec3::Y).dot(dir).abs() * half.y + (own * Vec3::Z).dot(dir).abs() * half.z;
            // Drawn out: its fore-edge clear of every spine in its pile.
            let fronts = (from..to).filter(|j| *j != i).map(|j| self.front[j]).fold(0.0f32, f32::max);
            let clear = fronts.max(self.front[i]) + CLEAR;
            let deep = self.flat[i].size().x;
            // Its middle, lying (as far out as it is): on what is under it, its spine's edge on the
            // line or its fore-edge clear of it.
            // (A hovered book comes out no further than a book stood before its pile lets it.)
            let room = stood[self.pile[i]].filter(|(k, _)| *k != i).map_or(HOVER, |(k, foot)| foot - self.needs(k, i, heights[i], 0.0) - 0.15);
            let hover = (HOVER * b.pop).min(room).max(0.0);
            let lain = Vec3::new(across, heights[i] + 0.5 * self.flat[i].size().z, self.bulge[i] - 0.5 * deep + (clear + deep - self.bulge[i]) * slide + hover);
            let middle = if turn > 0.0 {
                // Stood: its back foot on the board where it leans, leaning back by `LEAN` about it.
                let t = self.faced[i].size();
                let (sin, cos) = LEAN.sin_cos();
                let stood = Vec3::new(
                    self.piles[self.pile[i]],
                    0.5 * (t.y * cos + t.z * sin),
                    stood[self.pile[i]].map_or(0.0, |(_, foot)| foot) - 0.5 * t.y * sin + 0.5 * t.z * cos,
                );
                // On its way: out before the pile, clear of every spine however it is turned, and
                // never lower than the board lets it be.
                let way = Vec3::new(stood.x, stood.y, (stood.z + SWEEP).max(fronts + 0.3 + 0.5 * (t.y * sin + t.z * cos)));
                let mut m = lain.lerp(way, up_by);
                m.y = m.y.max(reach(tip * Vec3::Y));
                m.z = m.z.max(fronts + 0.3 + reach(tip * Vec3::Z));
                // (Coming out to open, it is first lifted off its pile, up and toward the viewer.)
                world.transform_point3(m.lerp(stood, back_by) + Vec3::new(0.0, LIFT.0, LIFT.1) * ease(b.lead / 0.4))
            } else {
                world.transform_point3(lain)
            };
            let turn = up_by;
            let own = Placed { at: middle - own * solid.middle(), frame: hand, turn, pick: true, seat: 0.0 };
            out.push(carry(own, stance(b), ease((b.lead - 0.2) / 0.8)));
        }
    }

    /// The board under the piles, in their own frame (`world` puts it in the world): three planks
    /// along it.
    pub fn board(&self) -> Vec<Slab> {
        let (all, _) = self.widths();
        let last = self.piles.last().copied().unwrap_or(0.0);
        let deepest = self.flat.iter().map(|b| b.size().x).fold(0.0f32, f32::max);
        let (back, fore) = (-deepest - MARGIN, BEFORE);
        let wide = (fore - back) / 3.0;
        (0..3)
            .map(|k| {
                Slab::new(
                    Vec3::new(0.5 * last, -0.5 * BOARD, back + (k as f32 + 0.5) * wide),
                    Vec3::new(0.5 * all + MARGIN, 0.5 * BOARD, 0.5 * wide),
                    PLANKS,
                    0.7 * jitter(k, 7),
                )
            })
            .collect()
    }

    /// Under the board: the floor's place (its middle, in the piles' frame) and half the board's
    /// width and depth.
    pub fn floor(&self) -> (Vec3, [f32; 2]) {
        let (all, _) = self.widths();
        let last = self.piles.last().copied().unwrap_or(0.0);
        let deepest = self.flat.iter().map(|b| b.size().x).fold(0.0f32, f32::max);
        (Vec3::new(0.5 * last, -BOARD - 0.02, 0.5 * (BEFORE - deepest - MARGIN)), [0.5 * all + MARGIN, 0.5 * (BEFORE + deepest + MARGIN)])
    }

    /// The mists the piles leave the view through: at its bottom as they swing down out of it, and at
    /// its sides where it shows one pile of several. Each is slid out of the view where the board and
    /// its shadow end inside it, and they are gone when the piles are.
    pub fn mists(&self, shelved: &[Shelved], centre: f32, eye: Vec3) -> [Slab; 3] {
        let lead = shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let world = self.world(shelved, centre, eye);
        let slope = self.high / (eye.z - ROW_Z) / self.scale(lead);
        let wide = self.half / self.high.max(1e-3);
        let (all, _) = self.widths();
        let middle = 0.5 * self.piles.last().copied().unwrap_or(0.0);
        let past = |x: f32, y: f32, z: f32, up: f32, across: f32| super::past(eye, slope, wide, world.transform_point3(Vec3::new(x, y, z)), up, across);
        // Gone: the tallest pile's top is below the view.
        let tallest = self.spans.iter().map(|&(from, to)| self.flat.iter().take(to).skip(from).map(|b| b.size().z).sum::<f32>()).fold(0.0f32, f32::max);
        let deepest = self.flat.iter().map(|b| b.size().x).fold(0.0f32, f32::max);
        let gone = smoothstep(0.0, 0.2, past(self.pan(shelved), tallest + 1.0, -deepest, -1.0, 0.0));
        let on = |past: f32| smoothstep(0.0, 0.25, past) * (1.0 - gone);
        let reach = 0.5 * all + MARGIN + 2.5;
        // (Each is whole by the time the board's own edge is at the view's.)
        [
            super::mist(eye, slope, wide, -Vec3::Y, MIST, on(2.0 * (past(self.pan(shelved), -BOARD - 1.0, BEFORE, -1.0, 0.0) + 0.06))),
            super::mist(eye, slope, wide, Vec3::X, MIST, on(2.0 * past(middle + reach, 0.0, BEFORE, 0.0, 1.0))),
            super::mist(eye, slope, wide, -Vec3::X, MIST, on(2.0 * past(middle - reach, 0.0, BEFORE, 0.0, -1.0))),
        ]
    }

    /// Whether the view shows all the piles (else the one in hand).
    pub fn whole(&self) -> bool {
        self.whole
    }

    /// Book `i`'s pile and its place in it from the top.
    pub fn pile_of(&self, i: usize) -> (usize, usize) {
        (self.pile[i], i - self.spans[self.pile[i]].0)
    }
}
