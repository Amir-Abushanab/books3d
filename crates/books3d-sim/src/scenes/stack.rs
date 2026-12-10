//! A stack: the books lie flat in piles on a table, spines to the viewer, a few to a pile. The track
//! runs up each pile and on to the next; the chosen book slides out of its pile toward the viewer and
//! the books above it settle into the gap, one after another; the view pans to the pile in hand.

use super::{carry, critical, ease, jitter, stance, Dims, Placed};
use crate::curve::within;
use crate::shelf::{Shelved, BACK_Z, ROW_Z};
use glam::{Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

/// Books to a pile at most.
const PILE: usize = 7;
/// Between neighbouring piles, beyond a book's height (world).
const PILE_GAP: f32 = 3.0;
/// Between books in a pile along the track, and between piles (world).
const TRACK_GAP: f32 = 0.4;
const TRACK_PILE: f32 = 6.0;
/// How far the chosen book slides out beyond its depth, and a hovered one.
const OUT: f32 = 2.0;
const HOVER: f32 = 2.5;
/// The chosen book tips its cover toward the viewer as it comes out (radians), and rises.
const TIP: f32 = 0.34;
const RISE: f32 = 2.4;
/// How briskly a book settles onto the one below it (a critically damped spring's angular frequency).
const SETTLE: f32 = 16.0;
/// The view follows the book in hand up its pile by this share of its height.
const FOLLOW: f32 = 0.35;
/// The table's top under a pile's first book when the view is on the middle of a full pile.
const TABLE_Y: f32 = -7.4;
/// The books' middles in depth.
const PILE_Z: f32 = ROW_Z - BACK_Z;

/// A stack's layout and the books above the chosen one settling.
#[derive(Clone, Debug)]
pub struct Stack {
    dims: Vec<Dims>,
    /// Each book's pile and its middle's height above the table.
    pile: Vec<usize>,
    lift: Vec<f32>,
    /// Each pile's middle across (world, from the first's) and the widest book in it.
    piles: Vec<f32>,
    /// How far each book has settled (world, down) into gaps below it, and how fast.
    drop: Vec<f32>,
    vel: Vec<f32>,
    /// The view at the books' plane: half its width.
    half: f32,
}

impl Stack {
    pub fn new(dims: Vec<Dims>) -> Self {
        let n = dims.len();
        let count = n.div_ceil(PILE).max(1);
        // Balanced: the first piles take one more where they don't share evenly.
        let pile: Vec<usize> = (0..n).map(|i| (0..count).find(|p| i < (p + 1) * (n / count) + (p + 1).min(n % count)).unwrap_or(0)).collect();
        let tallest = |p: usize| dims.iter().zip(&pile).filter(|(_, q)| **q == p).fold(0.0f32, |m, (d, _)| m.max(d.height));
        let mut x = 0.0;
        let piles: Vec<f32> = (0..count)
            .map(|p| {
                if p > 0 {
                    x += 0.5 * (tallest(p - 1) + tallest(p)) + PILE_GAP;
                }
                x
            })
            .collect();
        let mut y = 0.0;
        let lift: Vec<f32> = (0..n)
            .map(|i| {
                if i > 0 && pile[i] != pile[i - 1] {
                    y = 0.0;
                }
                y += dims[i].width;
                y - 0.5 * dims[i].width
            })
            .collect();
        Self { pile, lift, piles, drop: vec![0.0; n], vel: vec![0.0; n], half: 0.0, dims }
    }

    /// The track: up each pile (its books' widths and a little more), and a longer step to the next.
    pub fn slots(&self) -> Vec<f32> {
        let mut t = 0.0;
        (0..self.dims.len())
            .map(|i| {
                if i > 0 {
                    t += 0.5 * (self.dims[i - 1].width + self.dims[i].width) + if self.pile[i] != self.pile[i - 1] { TRACK_PILE } else { TRACK_GAP };
                }
                t
            })
            .collect()
    }

    /// The view at the books' plane: half its width. Returns how far a view too narrow for a pile
    /// (a phone's) zooms out to show one whole (1: not at all).
    pub fn view(&mut self, half: f32) -> f32 {
        let pile = 0.5 * self.dims.iter().fold(0.0f32, |m, d| m.max(d.height)) + 3.0;
        let zoom = (half / pile).min(1.0);
        self.half = half / zoom.max(1e-3);
        zoom
    }

    /// One frame: the books above a book sliding out settle into its gap, one after another: each
    /// rests on the one below it, so it follows that one's settling (a critically damped spring)
    /// down by the gap that book leaves. Returns whether any is still settling.
    pub fn update(&mut self, shelved: &[Shelved], dt: f32) -> bool {
        let mut moving = false;
        for i in 0..self.drop.len().min(shelved.len()) {
            let target = if i > 0 && self.pile[i] == self.pile[i - 1] {
                let s = shelved[i - 1].share;
                self.drop[i - 1] + self.dims[i - 1].width * s * s
            } else {
                0.0
            };
            moving |= critical(&mut self.drop[i], &mut self.vel[i], target, SETTLE, dt);
        }
        moving
    }

    /// Where the view is: across (from the first pile's middle) and up (above the table), following the
    /// book in hand and its neighbour's share as the track moves, its ends kept in view.
    fn pan(&self, shelved: &[Shelved]) -> (f32, f32) {
        let (mut x, mut y) = (0.0, 0.0);
        for (i, b) in shelved.iter().enumerate() {
            x += b.share * self.piles[self.pile[i]];
            y += b.share * self.lift[i];
        }
        let last = self.piles.last().copied().unwrap_or(0.0);
        let reach = 0.5 * self.dims.iter().fold(0.0f32, |m, d| m.max(d.height)) + 2.0;
        let (lo, hi) = (reach - self.half, last - reach + self.half);
        let x = if lo > hi { 0.5 * last } else { within(x, lo, hi) };
        (x, FOLLOW * y)
    }

    /// The table's top (its middle across, its height) and how far it reaches either side.
    pub fn table(&self, shelved: &[Shelved], centre: f32) -> (Vec3, f32) {
        let (px, py) = self.pan(shelved);
        let last = self.piles.last().copied().unwrap_or(0.0);
        let reach = 0.5 * self.dims.iter().fold(0.0f32, |m, d| m.max(d.height)) + 9.0;
        (Vec3::new(centre + 0.5 * last - px, TABLE_Y - py, PILE_Z), 0.5 * last + reach)
    }

    /// Each book's place: in its pile, the chosen one slid out (a hovered one a little), the rest
    /// settled; the book in hand carried to the row's place as it comes forward to open.
    pub fn place(&self, shelved: &[Shelved], centre: f32, out: &mut Vec<Placed>) {
        out.clear();
        let (px, py) = self.pan(shelved);
        for (i, b) in shelved.iter().enumerate() {
            let d = self.dims[i];
            let s = ease(b.share);
            let slide = (d.depth + OUT) * s + HOVER * b.pop;
            let x = centre + self.piles[self.pile[i]] - px + 0.3 * jitter(i, 1);
            let y = TABLE_Y - py + self.lift[i] - self.drop[i] + RISE * s;
            let frame = Quat::from_rotation_y(0.05 * jitter(i, 2)) * Quat::from_rotation_z(FRAC_PI_2) * Quat::from_rotation_y(-TIP * s);
            let own = Placed { at: Vec3::new(x, y, PILE_Z + slide), frame, turn: 0.0, pick: true, seat: 1.0 };
            out.push(carry(own, stance(b), b.lead));
        }
    }
}
