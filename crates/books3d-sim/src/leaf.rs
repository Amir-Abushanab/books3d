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
    /// The roll the hand last gave the leaf, blended into what follows once it lets go.
    held: Option<Held>,
    /// Hovered last frame, and the hover's roll blended into what follows when a moving leaf loses it.
    was_hovered: bool,
    unhovered: Option<Unhovered>,
    /// Whether any of it is still on its way to where it is heading.
    moving: bool,
}

/// How long a released leaf takes to hand its curl from the hand to the flight, seconds.
const HANDOFF_S: f32 = 0.3;

/// The drag's roll at the moment of letting go (before the edge-on fade), and how far the hand-off is.
#[derive(Clone, Copy, Debug)]
struct Held {
    applied: f32,
    angle: f32,
    span: f32,
    k: f32,
}

/// The roll a moving leaf had as the pointer stopped hovering it (after the edge-on fade), and how far
/// the hand-off is.
#[derive(Clone, Copy, Debug)]
struct Unhovered {
    amount: f32,
    angle: f32,
    span: f32,
    k: f32,
}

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
    /// Inside a chunk turning over: the chunk draws it.
    pub(crate) chunked: bool,
    /// Flying with other leaves at the riffle's pace: it keeps that pace until it lands.
    pub(crate) riffling: bool,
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
            chunked: false,
            riffling: false,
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

    /// Clears a brake. A leaf in a riffle, or joining one (`join`: the press was a click that turns
    /// another leaf), eases back to the riffle's pace; any other leaf with a snap gets a nudge toward it.
    pub(crate) fn unbrake(&mut self, join: bool) {
        self.brake_start = None;
        if join && matches!(self.snap, Some(s) if s != FRAC_PI_2) {
            self.riffling = true;
        }
        if self.riffling {
            return;
        }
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
        let c = &mut self.curl;
        let open = clamp01(open);
        let full = params.curl_rad * open;
        let hover_a = full * params.hover_frac * 2.0;
        let drag_a = 1.82 * full;
        let (a, w) = (self.angle, self.omega);
        let side_snap = matches!(self.snap, Some(s) if s != FRAC_PI_2);
        let settled = (a < 0.05 || a > PI - 0.05) && w.abs() < 0.01;
        let was_glide = c.glide;
        if self.dragging {
            c.was_dragged = true;
        } else if settled {
            c.was_dragged = false;
        }
        // A leaf let go of flies on with the curl the hand gave it: the pointer still over it doesn't
        // take it for a hover until it has landed.
        let released = c.was_dragged && !self.dragging;
        let hovered = self.hovered && !released;
        c.glide = open > 0.98 && !self.dragging && !hovered && side_snap && a > 0.15 && a < PI - 0.15 && w.abs() > 0.02;
        if was_glide && !c.glide && !self.dragging && !hovered {
            c.curl = 0.0;
            c.angle = 0.0;
        }
        let curl_target = if self.dragging || c.glide {
            drag_a
        } else if hovered {
            hover_a
        } else {
            0.0
        };
        if self.dragging {
            c.curl = ease_pf(c.curl, drag_a, 0.04, fdt);
        } else if hovered {
            c.curl = if c.curl > hover_a { hover_a } else { ease_pf(c.curl, hover_a, 0.06, fdt) };
        } else if c.glide {
            c.curl = ease_pf(c.curl, drag_a, 0.1, fdt);
        } else {
            c.curl = ease_pf(c.curl, 0.0, 0.05, fdt);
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
        // Flying on its own the fold tilts with the pointer's height; let go of, it keeps the twist of
        // where it was held.
        let target = if c.glide && !released {
            let tilt = pointer_y * tilt_max;
            if tilt == 0.0 {
                0.0
            } else {
                tilt.signum() * 30f32.to_radians().max(tilt.abs())
            }
        } else {
            (self.grab_v - 0.5) * 2.0 * tilt_max
        };
        c.angle = ease_pf(c.angle, target, if self.dragging { 0.15 } else { 0.3 }, fdt);
        if (c.angle - target).abs() < 1e-4 {
            c.angle = target;
        }
        let ra = self.render_angle;
        let toward = if self.snap == Some(PI) || (self.snap.is_none() && a < FRAC_PI_2) { ra / PI } else { (PI - ra) / PI };
        let fade = (1.0 - smoothstep(0.6, 0.9, toward)) * 0.84;
        let boost = 1.0 + 0.5 * (1.0 - smoothstep(0.35, 0.5, toward));
        let inner = 1.0 - clamp01(if c.glide && !released { 1.0 } else { self.grab_u });
        if c.glide {
            let e = c.curl * fade * boost * (1.0 - 0.55 * inner);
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
        let (mut applied, mut angle, mut span) = (c.applied, c.angle, (params.span * (1.0 + 1.2 * inner)).max(0.001));
        // The hand-off: from the roll the hand last gave the leaf to the flight's own, over 0.3 s, so
        // letting go never drops (or snaps up) the curl, its twist or its span.
        c.moving = c.curl != curl_target || c.angle != target || c.applied_vel != 0.0 || c.held.is_some() || c.unhovered.is_some();
        if self.dragging {
            c.held = Some(Held { applied, angle, span, k: 0.0 });
        } else if let Some(h) = &mut c.held {
            h.k += dt / HANDOFF_S;
            if h.k >= 1.0 {
                c.held = None;
            } else {
                let t = smoothstep01(h.k);
                applied = h.applied + (applied - h.applied) * t;
                angle = h.angle + (angle - h.angle) * t;
                span = h.span + (span - h.span) * t;
            }
        }
        let mut amount = applied * facing;
        // A moving leaf the pointer stops hovering (it set off, or the hover went to the leaf under it)
        // hands the hover's roll to the flight's over the same 0.3 s, instead of in one frame.
        if hovered || self.dragging {
            c.unhovered = None;
        } else if c.was_hovered && !settled {
            let u = self.curl_uniforms;
            c.unhovered = Some(Unhovered { amount: u.amount, angle: u.angle, span: u.span, k: 0.0 });
        }
        c.was_hovered = hovered;
        if let Some(h) = &mut c.unhovered {
            h.k += dt / HANDOFF_S;
            if h.k >= 1.0 {
                c.unhovered = None;
            } else {
                let t = smoothstep01(h.k);
                amount = h.amount + (amount - h.amount) * t;
                angle = h.angle + (angle - h.angle) * t;
                span = h.span + (span - h.span) * t;
            }
        }
        self.curl_uniforms = CurlUniforms {
            amount,
            power: params.curl_power.max(0.01),
            angle,
            pivot_u: params.pivot_u,
            pivot_v: params.pivot_v,
            span,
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
            || self.hide_frames > 0
    }
}
