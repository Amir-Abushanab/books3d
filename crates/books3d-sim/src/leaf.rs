//! A live leaf: its spine angle and the eased values layered on top (render angle, drag flop, drag
//! curl, cursor lift), and its posed chain.

use crate::curve::{clamp01, smooth_damp, smoothstep, smoothstep01};
use crate::Params;
use glam::Vec2;
use std::f32::consts::{FRAC_PI_2, PI};

/// Nodes across a leaf (spine to fore-edge).
pub const NODES: usize = 33;

/// `x += (target − x)·k` once per 60 Hz frame, made frame-rate independent with `fdt = 60·dt`.
pub(crate) fn ease_pf(x: f32, target: f32, k: f32, fdt: f32) -> f32 {
    x + (target - x) * (1.0 - (1.0 - k).powf(fdt))
}

/// A held or flying page's roll, as a share of the full curl (`curl_rad`, scaled by how far the book is
/// open). Deliberately half the reference feel's 1.82: at that the page rolled into a cone under the
/// hand; at this it bends. The hover fold (`hover_frac`) is untouched.
const DRAG_ROLL: f32 = 0.91;

/// What the vertex shader's drag curl needs (a roll of the page about a pivot line).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CurlUniforms {
    /// Roll at full span, radians (0: no curl).
    pub amount: f32,
    pub power: f32,
    /// Fold direction across the page, radians.
    pub angle: f32,
    pub pivot_u: f32,
    pub pivot_v: f32,
    pub span: f32,
    pub stretch: f32,
    /// +1 while the leaf faces right, −1 once past upright: keeps the roll lifting off the stack.
    pub lift_sign: f32,
}

/// The drag curl's eased state.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Curl {
    curl: f32,
    angle: f32,
    applied: f32,
    applied_vel: f32,
    glide: bool,
    was_dragged: bool,
    /// Whether any of it is still on its way to where it is heading.
    moving: bool,
    /// Which rule it rolled by last frame (held, hovered, flying, and the side it heads for), what the
    /// roll, the fold and the span were then, and what of them is carried over a change of rule.
    rule: u8,
    shown: [f32; 3],
    carry: [f32; 3],
}

/// A change of rule (a page let go of, starting to fly, landing, coming under the pointer) changes
/// the roll, its fold and its span by the rules' own difference at once, as the reference feel has it:
/// here each starts where it was and the difference goes at this rate (1/s), most of it in a tenth of
/// a second.
const CARRY_RATE: f32 = 22.0;

/// The tip flop after release: it relaxes as the leaf travels, not over time.
#[derive(Clone, Copy, Debug)]
struct FlopRelease {
    p0: f32,
    t0: f64,
    held: f32,
    exit: f32,
}

#[derive(Clone, Debug)]
pub struct LiveLeaf {
    /// The leaf's index in the book.
    pub leaf: usize,
    /// 0 lying on the right stack, π on the left, π/2 upright.
    pub angle: f32,
    /// `angle` low-passed: what the shape, curl and shading use.
    pub render_angle: f32,
    /// Radians per 60 Hz frame.
    pub omega: f32,
    pub drag_target: f32,
    /// 0, π, π/2 (upright) or none.
    pub snap: Option<f32>,
    pub dragging: bool,
    pub hovered: bool,
    pub(crate) was_dragging_prev: bool,
    pub(crate) brake_start: Option<f64>,
    /// The side the leaf left from (0 or π).
    pub(crate) trail_origin: f32,
    /// Where the pointer is on the page: U 0 at the spine to 1 at the fore-edge, V 0 at the foot.
    pub grab_u: f32,
    pub grab_v: f32,
    pub(crate) drag_flop: f32,
    flop_armed: bool,
    flop_release: Option<FlopRelease>,
    pub(crate) cursor_lift: f32,
    pub(crate) cursor_lift_target: f32,
    pub(crate) cursor_lift_offset: f32,
    pub(crate) hide_frames: u32,
    /// How far it sits off its own place in the stack, in leaves, toward the face it shows: a leaf
    /// that takes over from a block's or a chunk's face starts where that face was (half a leaf
    /// proud: a block is drawn to its leaves' surfaces, a live leaf down its middle) and settles.
    pub(crate) seat: f32,
    /// Inside a chunk turning over: the chunk draws it.
    pub(crate) chunked: bool,
    /// A gathered chunk's top leaf, turning on it (`Some`), held by the press on the edge (`true`).
    pub(crate) handoff: Option<bool>,
    curl: Curl,
    pub curl_uniforms: CurlUniforms,
    /// The posed chain in the page frame (stack offset included).
    pub nodes: [Vec2; NODES],
}

impl LiveLeaf {
    pub(crate) fn new(leaf: usize, angle: f32) -> Self {
        Self {
            leaf,
            angle,
            render_angle: angle,
            omega: 0.0,
            drag_target: angle,
            snap: Some(if angle > FRAC_PI_2 { PI } else { 0.0 }),
            dragging: false,
            hovered: false,
            was_dragging_prev: false,
            brake_start: None,
            trail_origin: PI,
            grab_u: 1.0,
            grab_v: 0.5,
            drag_flop: 0.0,
            flop_armed: false,
            flop_release: None,
            cursor_lift: 0.0,
            cursor_lift_target: 0.0,
            cursor_lift_offset: 0.0,
            hide_frames: 0,
            seat: 0.0,
            chunked: false,
            handoff: None,
            curl: Curl::default(),
            curl_uniforms: CurlUniforms::default(),
            nodes: [Vec2::ZERO; NODES],
        }
    }

    /// Puts the leaf on a side at rest, forgetting any motion (a recycled or snapped leaf).
    pub(crate) fn reset(&mut self, leaf: usize, side: f32, hide: u32) {
        let nodes = self.nodes;
        *self = Self::new(leaf, side);
        self.nodes = nodes;
        self.hide_frames = hide;
    }

    /// Whether it is a gathered chunk's top leaf, turning on the chunk.
    pub fn is_handoff(&self) -> bool {
        self.handoff.is_some()
    }

    /// Where it sits in the stack, in leaves: its own index, less how far it is seated off its place.
    pub fn place(&self) -> f32 {
        self.leaf as f32 - self.seat
    }

    /// How far over the leaf shows, 0 lying on the right … 1 on the left: how far its shape has gone
    /// (as `Book::pose` eases it, between 0.03 π and 0.9 π of its angle, flat outside them). What
    /// follows a turn by eye goes by this, not by the angle: a landing leaf's angle crawls its last 18°
    /// for a second after the leaf has lain down (the landing's floor), and the print of its other
    /// side, which shows through it less the nearer it lies (the page shader's turn progress), stayed
    /// in the page that second and then went at once.
    pub fn shown(&self) -> f32 {
        smoothstep(0.03, 0.9, self.render_angle / PI)
    }

    /// Whether the leaf is drawn this frame.
    pub fn visible(&self) -> bool {
        self.hide_frames == 0 && !self.chunked
    }

    /// Moving: off its snap, or gliding free.
    pub(crate) fn moving(&self) -> bool {
        match self.snap {
            None => self.omega.abs() > 0.001,
            Some(s) => (self.angle - s).abs() > 0.05,
        }
    }

    /// Still visibly on its way. The last few degrees of a landing are a slow crawl that barely shows
    /// (the shape stops changing at 0.9π, see `Book::pose`): they don't keep the host drawing.
    pub(crate) fn unsettled(&self) -> bool {
        self.dragging
            || match self.snap {
                None => self.omega.abs() > 1e-4,
                Some(s) => (self.angle - s).abs() > 0.05 || self.omega.abs() > 2e-3,
            }
    }

    /// Close enough to lying on `side` (0 or π), and slow enough, to leave the window: its shape there
    /// is the block's.
    pub(crate) fn rests_on(&self, side: f32) -> bool {
        (self.angle - side).abs() < 0.12 && self.omega.abs() < 0.03 && !self.dragging
    }

    pub(crate) fn heading_left(&self) -> bool {
        self.snap == Some(PI) || (self.snap.is_none() && self.omega > 0.0)
    }

    pub(crate) fn heading_right(&self) -> bool {
        self.snap == Some(0.0) || (self.snap.is_none() && self.omega < 0.0)
    }

    /// Clears a brake; a leaf with a snap gets a nudge toward it.
    pub(crate) fn unbrake(&mut self) {
        self.brake_start = None;
        if let Some(s) = self.snap {
            let d = s - self.angle;
            if d != 0.0 {
                self.omega = 0.08 * d.signum();
            }
        }
    }

    /// The press on it was a click: it flies on as a kicked leaf, not as one let go of.
    pub(crate) fn clicked(&mut self) {
        self.curl.was_dragged = false;
    }

    /// The drag flop: while held near upright, the outer half flops toward the pull; after release it
    /// relaxes as the leaf travels on.
    pub(crate) fn update_flop(&mut self, params: &Params, fdt: f32, now_ms: f64) {
        let p = clamp01(self.render_angle / PI);
        if self.dragging {
            self.flop_release = None;
            let band = params.tip_flop_band.max(0.02);
            let x = ((p - 0.5).abs() / band).min(1.0);
            let target = (1.0 - smoothstep01(x)) * ((self.drag_target - FRAC_PI_2) * 6.0).tanh();
            self.drag_flop = ease_pf(self.drag_flop, target, 0.18, fdt);
            self.flop_armed = true;
            return;
        }
        if self.flop_armed {
            self.flop_armed = false;
            let exit = if self.snap == Some(PI) { 0.75 } else { 0.25 };
            self.flop_release = Some(FlopRelease { p0: p, t0: now_ms, held: self.drag_flop, exit });
        }
        let Some(r) = self.flop_release else { return };
        // Released at or past the exit: relax over 140 ms; otherwise along the way to the exit.
        let past = if r.exit > 0.5 { r.p0 >= r.exit - 0.001 } else { r.p0 <= r.exit + 0.001 };
        let k = if past { ((now_ms - r.t0) as f32 / 140.0).min(1.0) } else { clamp01((p - r.p0) / (r.exit - r.p0)) };
        self.drag_flop = r.held * (1.0 - smoothstep01(k));
        if k >= 1.0 || self.drag_flop.abs() < 0.002 {
            self.drag_flop = 0.0;
            self.flop_release = None;
        }
    }

    /// The drag, hover and glide curl, and the uniforms the vertex shader takes.
    pub(crate) fn update_curl(&mut self, params: &Params, open: f32, dt: f32, fdt: f32, pointer_y: f32) {
        // A gathered chunk's top leaf curls as one held while the press on the edge lasts.
        let dragging = self.dragging || self.handoff == Some(true);
        let c = &mut self.curl;
        let open = clamp01(open);
        let full = params.curl_rad * open;
        let hover_a = full * params.hover_frac * 2.0;
        let drag_a = DRAG_ROLL * full;
        let (a, w) = (self.angle, self.omega);
        let side_snap = matches!(self.snap, Some(s) if s != FRAC_PI_2);
        let settled = (a < 0.05 || a > PI - 0.05) && w.abs() < 0.01;
        let was_glide = c.glide;
        if dragging {
            c.was_dragged = true;
        } else if settled {
            c.was_dragged = false;
        }
        let hovered = self.hovered;
        c.glide = open > 0.98 && !dragging && !hovered && side_snap && a > 0.15 && a < PI - 0.15 && w.abs() > 0.02;
        if was_glide && !c.glide && !dragging && !hovered {
            c.curl = 0.0;
            c.angle = 0.0;
        }
        let curl_target = if dragging || c.glide {
            drag_a
        } else if hovered {
            hover_a
        } else {
            0.0
        };
        if dragging {
            c.curl = ease_pf(c.curl, drag_a, 0.04, fdt);
        } else if hovered {
            c.curl = if c.curl > hover_a { hover_a } else { ease_pf(c.curl, hover_a, 0.06, fdt) };
        } else if c.glide {
            c.curl = ease_pf(c.curl, drag_a, 0.1, fdt);
        } else {
            // Let go of, a chunk's top leaf hands its curl on quickly.
            c.curl = ease_pf(c.curl, 0.0, if self.handoff.is_some() { 0.18 } else { 0.05 }, fdt);
            if c.curl.abs() < 0.01 {
                c.curl = 0.0;
            }
        }
        // Within a hundredth of a radian of its roll it is there, as on its way out (a page under a
        // pointer at rest then stops asking for frames).
        if (c.curl - curl_target).abs() < 0.01 {
            c.curl = curl_target;
        }
        let tilt_max = params.fold_tilt_deg.to_radians();
        // Flying on its own the fold tilts with the pointer's height, by 30° at least.
        let target = if c.glide {
            let tilt = pointer_y * tilt_max;
            if tilt == 0.0 {
                0.0
            } else {
                tilt.signum() * 30f32.to_radians().max(tilt.abs())
            }
        } else {
            (self.grab_v - 0.5) * 2.0 * tilt_max
        };
        c.angle = ease_pf(c.angle, target, if dragging { 0.15 } else { 0.3 }, fdt);
        if (c.angle - target).abs() < 1e-4 {
            c.angle = target;
        }
        let ra = self.render_angle;
        let toward = if self.snap == Some(PI) || (self.snap.is_none() && a < FRAC_PI_2) { ra / PI } else { (PI - ra) / PI };
        let fade = (1.0 - smoothstep(0.6, 0.9, toward)) * 0.84;
        let boost = 1.0 + 0.5 * (1.0 - smoothstep(0.35, 0.5, toward));
        // Flying, the leaf rolls as one held at its fore-edge.
        let inner = 1.0 - clamp01(if c.glide { 1.0 } else { self.grab_u });
        if c.glide {
            let e = c.curl * fade * boost;
            if e > c.applied {
                c.applied = smooth_damp(c.applied, e, &mut c.applied_vel, 0.1, dt.min(1.0 / 30.0));
            } else {
                c.applied = e;
                c.applied_vel = 0.0;
            }
        } else {
            c.applied = c.curl * (1.0 - 0.55 * inner);
            c.applied_vel = 0.0;
        }
        let cos = ra.cos().abs();
        let facing = if c.glide && !c.was_dragged { cos } else { smoothstep(0.0, 0.17, cos) };
        // The rules' values, carried over a change of rule (see `CARRY_RATE`).
        let rules = [c.applied, c.angle, params.span * (1.0 + 1.2 * inner)];
        let rule = u8::from(dragging) | (u8::from(hovered) << 1) | (u8::from(c.glide) << 2) | (u8::from(self.snap == Some(PI)) << 3);
        if rule != c.rule {
            c.rule = rule;
            // (A leaf that has yet to roll has no span to carry.)
            if c.shown[2] > 0.0 {
                c.carry = [c.shown[0] - rules[0], c.shown[1] - rules[1], c.shown[2] - rules[2]];
            }
        }
        let keep = (-CARRY_RATE * dt.min(0.05)).exp();
        for ((carry, shown), (rule, least)) in c.carry.iter_mut().zip(&mut c.shown).zip(rules.into_iter().zip([0.01, 1e-3, 0.05])) {
            *carry *= keep;
            if carry.abs() < least {
                *carry = 0.0;
            }
            *shown = rule + *carry;
        }
        c.moving = c.curl != curl_target || c.angle != target || c.applied_vel != 0.0 || c.carry != [0.0; 3];
        self.curl_uniforms = CurlUniforms {
            amount: c.shown[0].max(0.0) * facing,
            power: params.curl_power.max(0.01),
            angle: c.shown[1],
            pivot_u: params.pivot_u,
            pivot_v: params.pivot_v,
            span: c.shown[2].max(0.001),
            stretch: params.stretch,
            lift_sign: if ra.cos() >= 0.0 { 1.0 } else { -1.0 },
        };
    }

    /// Whether any eased value on this leaf is still on its way.
    pub(crate) fn easing(&self) -> bool {
        (self.render_angle - self.angle).abs() > 1e-3
            || self.curl.moving
            || self.drag_flop != 0.0
            || self.cursor_lift != self.cursor_lift_target
            || self.seat != 0.0
            || self.hide_frames > 0
    }
}
