//! A spiral bookcase: a stair winding up round a newel, a book standing on every tread, spine out,
//! its fore-edge to the newel. The treads are flat, so every book stands on its own foot; the books
//! are set round the newel as closely as their fore-edges allow (they fan apart toward their spines),
//! and the stair rises, a turn, what the tallest book under a tread a turn above it needs (the book,
//! the tread, and some air). The case turns, sinking as it turns, to bring the book in hand round to
//! the front; that book slides straight out of its place along its tread, and once its fore-edge is
//! clear of every spine near it, turns its cover to the viewer in the air before the case. A hovered
//! book comes a little way out. Opening, the book in hand is carried to the row's place while the
//! case swings out of the view to the side.
//!
//! In the case's own frame y runs up its axis; a book at angle `a` stands out along (sin a, 0, cos a).

use super::{carry, ease, stance, Dims, Placed, Slab};
use crate::curve::smoothstep;
use crate::shelf::{Shelved, FACE_Z, ROW_Y, ROW_Z};
use glam::{Affine3A, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// The stair makes about this many turns for its books, the fore-edges' line no nearer the axis
/// than `NEAR` nor further than `FAR` for it.
const TURNS: f32 = 2.0;
const NEAR: f32 = 5.5;
const FAR: f32 = 9.0;
/// Beside a book's fore-edge, to the edge of its share of the turn; a tread's thickness, how far it
/// runs out past its book's spine, and how far it tucks under the next tread up; the air over a book
/// under the tread a turn above; between the fore-edges and the newel.
const BESIDE: f32 = 0.45;
pub const TREAD: f32 = 0.6;
const LIP: f32 = 0.9;
const TUCK: f32 = 2.6;
const AIR: f32 = 2.0;
const BEHIND: f32 = 0.2;
/// A hovered book comes this far out; the book in hand slides out until its fore-edge is this far
/// past the spines near it (a hovered one's too).
const HOVER: f32 = 2.0;
const CLEAR: f32 = HOVER + 0.7;
/// The base under the stair: this far below the first tread and this thick; the newel's cap this far
/// over the last book.
const FOOT: f32 = 3.0;
const BASE: f32 = 1.4;
/// A book further round than this (its cosine) is behind the newel: it can't be picked.
const HIDDEN: f32 = -0.2;
/// The track: this many of the row's units to a radian round the case.
pub const TRACK: f32 = 20.0;
/// The view: the case is tipped this far toward the viewer (its treads' tops show), and as the book
/// in hand comes out to open it swings this far round the eye, out of the view to the left.
const TIP: f32 = 0.13;
const SWING: f32 = 0.62;
/// The kinds of its wood, as the scenery draws them: sawn planks, and the turned newel.
const PLANKS: u8 = 7;
const TURNED: u8 = 8;

#[derive(Clone, Debug)]
pub struct Spiral {
    dims: Vec<Dims>,
    /// Each book's size spine out (from its fore-edge to its spine, up it, through it).
    sizes: Vec<[f32; 3]>,
    /// Where round the case each stands, how high its tread is, and how far out its fore-edge must
    /// come to clear the spines near it as it turns its cover out.
    angle: Vec<f32>,
    height: Vec<f32>,
    clear: Vec<f32>,
    /// The fore-edges' line (its distance from the axis) and the rise a turn.
    pub inner: f32,
    pub pitch: f32,
    /// The view at the row's plane: half its width and height.
    half: f32,
    high: f32,
}

impl Spiral {
    pub fn new(dims: Vec<Dims>) -> Self {
        let sizes: Vec<[f32; 3]> = dims.iter().map(|d| d.solid().size().to_array()).collect();
        let n = sizes.len();
        // Round the newel the books take their thickness at their fore-edges (and a margin).
        let arc: f32 = sizes.iter().map(|s| s[2] + 2.0 * BESIDE).sum();
        let inner = (arc / (TAU * TURNS)).clamp(NEAR, FAR);
        let share = |i: usize| ((0.5 * sizes[i][2] + BESIDE) / inner).atan();
        let mut angle = vec![0.0f32; n];
        for i in 1..n {
            angle[i] = angle[i - 1] + share(i - 1) + share(i);
        }
        // The rise a turn: every book clears whatever tread is over it a turn up (a tread reaches
        // from its book's lower side round under the next books').
        let over = (TUCK / inner).atan();
        let mut pitch = 0.0f32;
        for j in 0..n {
            for k in j + 1..n {
                let round = angle[k] - angle[j];
                if round + share(k) + share(j) >= TAU && round - over - share(j) <= TAU {
                    pitch = pitch.max((sizes[j][1] + TREAD + AIR) * TAU / round);
                }
            }
        }
        // (A stair of less than a turn rises as one of a turn would.)
        let tallest = sizes.iter().map(|s| s[1]).fold(0.0f32, f32::max);
        let pitch = pitch.max(tallest + TREAD + AIR);
        let height = angle.iter().map(|a| a * pitch / TAU).collect();
        // Where each book's fore-edge must come out to, to turn: past every corner of the books near
        // enough to be behind its board, as it is turned out.
        let clear = (0..n)
            .map(|i| {
                let wide = 0.5 * if dims[i].top { sizes[i][0].hypot(sizes[i][1]) } else { sizes[i][0].hypot(sizes[i][2]) } + 0.5;
                let mut out = inner + sizes[i][0];
                for j in (0..n).filter(|j| *j != i && (angle[*j] - angle[i]).abs() < 1.4) {
                    let turn = Vec2::from_angle(angle[i] - angle[j]);
                    let corners = [-0.5f32, 0.5].map(|s| turn.rotate(Vec2::new(inner + sizes[j][0], s * sizes[j][2])));
                    let inside = turn.rotate(Vec2::new(inner, 0.0));
                    // (x: out along book i's own line; y: across it.)
                    if corners.iter().chain([&inside]).any(|c| c.y.abs() < wide) {
                        out = out.max(corners[0].x.max(corners[1].x));
                    }
                }
                out + CLEAR
            })
            .collect();
        Self { dims, sizes, angle, height, clear, inner, pitch, half: 26.8, high: 16.75 }
    }

    /// The track: each book where it stands round the case.
    pub fn slots(&self) -> Vec<f32> {
        self.angle.iter().map(|a| a * TRACK).collect()
    }

    /// The view at the row's plane: half its width and height. Returns how far it zooms out to show
    /// the case's width and a turn and more of its height.
    pub fn view(&mut self, half: f32, high: f32) -> f32 {
        (self.half, self.high) = (half, high);
        self.zoom()
    }

    pub fn zoom(&self) -> f32 {
        (self.half / (0.95 * (self.inner + 14.3))).min(0.66)
    }

    /// Where round the case the view is, the height of the tread there and how far out the book in
    /// hand stands (each eased from one book's to the next's as the track moves).
    fn at(&self, shelved: &[Shelved], centre: f32) -> (f32, f32, f32) {
        let n = self.dims.len();
        let Some(first) = shelved.first() else { return (0.0, 0.0, self.inner) };
        let a = self.angle[0] - (first.x - centre) / TRACK;
        let i = self.angle.partition_point(|x| *x <= a).clamp(1, n.max(2) - 1) - 1;
        let j = (i + 1).min(n - 1);
        let f = if j > i { ((a - self.angle[i]) / (self.angle[j] - self.angle[i])).clamp(0.0, 1.0) } else { 0.0 };
        let out = |b: usize| self.clear[b] + 0.5 * self.sizes[b][2];
        (a, self.height[i] + (self.height[j] - self.height[i]) * f, out(i) + (out(j) - out(i)) * f)
    }

    /// The case in the world as it is turned through: the book in hand's place before the case at
    /// the row's face-out place, the case turned to bring it there and tipped a little toward the
    /// viewer.
    fn held(&self, shelved: &[Shelved], centre: f32) -> Affine3A {
        let (a, high, out) = self.at(shelved, centre);
        let anchor = Vec3::new(centre, ROW_Y - 0.5 * super::REF_HEIGHT - 1.0, ROW_Z + FACE_Z);
        Affine3A::from_translation(anchor)
            * Affine3A::from_quat(Quat::from_rotation_x(TIP))
            * Affine3A::from_translation(-Vec3::new(0.0, high, out))
            * Affine3A::from_quat(Quat::from_rotation_y(-a))
    }

    /// The case in the world: as `held`, and swung round the eye out of the view to the left as the
    /// book in hand comes out to open.
    pub fn world(&self, shelved: &[Shelved], centre: f32, eye: Vec3) -> Affine3A {
        let lead = shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let swing = Quat::from_rotation_y(SWING * ease((lead - 0.1) / 0.9));
        Affine3A::from_translation(eye) * Affine3A::from_quat(swing) * Affine3A::from_translation(-eye) * self.held(shelved, centre)
    }

    /// Each book's place: on its tread, spine out, its fore-edge to the newel; a hovered one a little
    /// way out; the book in hand slid out along its tread past the spines near it and then turned
    /// face-out before the case; carried to the row's place as it comes forward to open.
    pub fn place(&self, shelved: &[Shelved], centre: f32, eye: Vec3, out: &mut Vec<Placed>) {
        out.clear();
        let (swung, held) = (self.world(shelved, centre, eye), self.held(shelved, centre));
        let (a, _, _) = self.at(shelved, centre);
        for (i, b) in shelved.iter().enumerate() {
            let d = &self.dims[i];
            // The book coming out stays in the hand: it doesn't swing away with the case.
            let world = if b.lead > 0.0 { held } else { swung };
            let (_, tip, _) = world.to_scale_rotation_translation();
            let round = self.angle[i];
            // Out of its place first, then round to the viewer: it turns only once it has more than
            // 0.7 of the row's face-out turn, when no other book has the 0.3 that would start it out.
            let slide = ease(smoothstep(0.3, 0.7, b.share));
            let turn = ease(smoothstep(0.7, 1.0, b.share));
            // Its own line out from the axis; it turns to face the front of the case as it turns out.
            let along = tip * Quat::from_rotation_y(round);
            let facing = tip * Quat::from_rotation_y(round + (a - round) * turn);
            let (own, solid, hand) = d.turned(facing, turn);
            // How far its box reaches out along its line and up, as it is turned.
            let half = 0.5 * solid.size();
            let reach = |dir: Vec3| (own * Vec3::X).dot(dir).abs() * half.x + (own * Vec3::Y).dot(dir).abs() * half.y + (own * Vec3::Z).dot(dir).abs() * half.z;
            let (outward, up) = (along * Vec3::Z, tip * Vec3::Y);
            let edge = self.inner + (self.clear[i] - self.inner) * slide + HOVER * b.pop;
            let foot = Quat::from_rotation_y(round) * Vec3::new(0.0, self.height[i], edge);
            let middle = world.transform_point3(foot) + outward * reach(outward) + up * reach(up);
            let own = Placed { at: middle - own * solid.middle(), frame: hand, turn, pick: (round - a).cos() > HIDDEN, seat: 0.0 };
            out.push(carry(own, stance(b), ease(b.lead)));
        }
    }

    /// How far out the case reaches (its treads' ends), for its base and the floor under it.
    fn reach(&self) -> f32 {
        self.inner + self.sizes.iter().map(|s| s[0]).fold(0.0f32, f32::max) + LIP
    }

    /// The case in its own frame (`world` puts it in the world): the newel (twelve-sided, its faces
    /// just clear of the fore-edges) with its base and cap, then a tread for each book.
    pub fn case(&self) -> Vec<Slab> {
        let mut out = Vec::new();
        let top = self.height.last().copied().unwrap_or(0.0) + self.sizes.last().map_or(0.0, |s| s[1]) + FOOT;
        // A twelve-sided prism is six boxes, each across a pair of its faces.
        let mut prism = |corner: f32, from: f32, to: f32, kind: u8, tint: f32| {
            let apothem = corner * (PI / 12.0).cos();
            for k in 0..6 {
                let r = Quat::from_rotation_y(k as f32 * PI / 6.0);
                out.push(Slab {
                    c: Vec3::Y * 0.5 * (from + to),
                    x: r * Vec3::X * apothem * (PI / 12.0).tan(),
                    y: Vec3::Y * 0.5 * (to - from),
                    z: r * Vec3::Z * apothem,
                    kind,
                    tint,
                });
            }
        };
        prism(self.inner - BEHIND, -FOOT, top, TURNED, -0.6);
        prism(self.base(), -FOOT - BASE, -FOOT, TURNED, -0.3);
        prism(self.inner + 1.0, top, top + 1.0, TURNED, -0.3);
        // The treads: from in the newel out past the spine, from the book's lower side round under
        // the next tread; the grain along them.
        for i in 0..self.dims.len() {
            let r = Quat::from_rotation_y(self.angle[i]);
            let (from, to) = (0.5 * self.inner, self.inner + self.sizes[i][0] + LIP);
            let (low, high) = (-0.5 * self.sizes[i][2] - 0.25, 0.5 * self.sizes[i][2] + 0.25 + TUCK);
            out.push(Slab {
                c: r * Vec3::new(0.5 * (low + high), self.height[i] - 0.5 * TREAD, 0.5 * (from + to)),
                x: r * Vec3::Z * 0.5 * (to - from),
                y: Vec3::Y * 0.5 * TREAD,
                z: r * -Vec3::X * 0.5 * (high - low),
                kind: PLANKS,
                tint: 0.6 * super::jitter(i, 3),
            });
        }
        out
    }

    /// How far the view is zoomed out now: back to the row's own as the book in hand comes out.
    pub fn scale(&self, lead: f32) -> f32 {
        let k = self.zoom();
        k + (1.0 - k) * ease(lead)
    }

    /// The mists the case leaves the view through, at its top, its bottom and (in a view narrower
    /// than it) its sides: each a slab before the eye across the view's edge (its z the way the mist
    /// thickens, its tint how soon it is whole), slid out of the view where the case's own end is in
    /// it and as a book comes out.
    pub fn mists(&self, shelved: &[Shelved], centre: f32, eye: Vec3) -> [Slab; 4] {
        let lead = shelved.iter().fold(0.0f32, |m, b| m.max(b.lead));
        let world = self.world(shelved, centre, eye);
        // Half the view's height a unit before the eye, and its width over its height.
        let slope = self.high / (eye.z - ROW_Z) / self.scale(lead);
        let wide = self.half / self.high.max(1e-3);
        let top = self.height.last().copied().unwrap_or(0.0) + self.sizes.last().map_or(0.0, |s| s[1]) + FOOT + 1.0;
        let (near, deep) = (24.0, 0.36f32);
        let half = near * slope;
        // How far past the view's edge a point of the case is, up or across (in half views).
        let past = |p: Vec3, up: f32, across: f32| (up * (p.y - eye.y) + across * (p.x - eye.x) / wide) / ((eye.z - p.z).max(1.0) * slope) - 1.0;
        // (The side ones go at once as a book comes out: at the row's place it may fill a narrow view.
        // The others stay while the case swings out.)
        let on = |past: f32, from: f32| smoothstep(0.0, 0.25, past) * (1.0 - ease((lead - from) / (1.0 - from - 0.1)));
        // (The base is wide: its near rim is lower in the view than its middle.)
        let rim = world.transform_point3(Vec3::new(0.0, -FOOT - BASE, 0.0))
            + world.transform_vector3(Quat::from_rotation_y(self.at(shelved, centre).0) * Vec3::Z * self.base());
        // (Across, the case is widest in the view where it is nearest: about where the book in hand stands.)
        let (_, high, out) = self.at(shelved, centre);
        let side = world.transform_point3(Quat::from_rotation_y(self.at(shelved, centre).0) * Vec3::new(self.inner + 16.0, high, out));
        let ends = [(1.0f32, on(past(world.transform_point3(Vec3::Y * top), 1.0, 0.0) + 0.05, 0.5)), (-1.0, on(past(rim, -1.0, 0.0), 0.5))];
        let sides = on(past(side, 0.0, 1.0) + 0.1, 0.0);
        let strip = |up: f32, across: f32, on: f32| {
            let (span, other) = if across == 0.0 { (half, half * wide) } else { (half * wide, half) };
            let out = Vec3::new(across, up, 0.0);
            Slab {
                c: Vec3::new(eye.x, eye.y, eye.z - near) + out * span * (1.0 - 0.5 * deep + deep * (1.0 - on)),
                x: Vec3::Z.cross(out) * 3.0 * other,
                y: Vec3::Z * 0.01,
                z: out * 0.5 * deep * span,
                kind: 9,
                tint: 0.5,
            }
        };
        [strip(1.0, 0.0, ends[0].1), strip(-1.0, 0.0, ends[1].1), strip(0.0, 1.0, sides), strip(0.0, -1.0, sides)]
    }

    /// How far out the base reaches: past most books' spines (a very deep book stands out over it).
    fn base(&self) -> f32 {
        (self.inner + 16.5).min(self.reach() + 2.0)
    }

    /// Under the case: the floor's place (its middle, in the case's frame) and how far out the base reaches.
    pub fn floor(&self) -> (Vec3, f32) {
        (Vec3::Y * (-FOOT - BASE - 0.02), self.base())
    }

    /// How many turns the stair makes.
    pub fn turns(&self) -> f32 {
        self.angle.last().copied().unwrap_or(0.0) / TAU
    }

    /// Book `i`'s tread's height.
    pub fn tread_of(&self, i: usize) -> f32 {
        self.height[i]
    }
}
