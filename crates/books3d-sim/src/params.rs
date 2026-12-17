//! The tuning values. Units follow the model: page widths in scene units (a page is 15.046 wide),
//! angles in radians unless the name says degrees, "per frame" constants at 60 Hz.

/// Every tunable, with the defaults of the reference feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    // The leaf's spine-angle dynamics.
    /// Paper stiffness (bend × gravity multiplier): caps the curl sweep at 6× this.
    pub stiffness: f32,
    /// Snap-spring damping.
    pub damping: f32,
    /// How much the dropping tips widen the gap between neighbouring leaves (0…1).
    pub tip_fold: f32,
    /// Global time scale.
    pub time_scale: f32,

    // The leaf and block shape (the analytic curve).
    /// How much of the block between the boards the leaves fill (0.632: all of it).
    pub stack_thickness: f32,
    /// Largest curl sweep, degrees.
    pub sweep_max_deg: f32,
    /// Front power of a live leaf's profile and of the blocks' (how much of the bend sits at the spine).
    pub page_front_power: f32,
    pub stack_front_power: f32,
    /// The slight reverse curl toward the fore-edge, and its power.
    pub end_reverse: f32,
    pub reverse_power: f32,
    /// The free end's flop near upright.
    pub flop: f32,
    /// The dragged leaf's tip flop: strength (rad), start across the page, falloff, and the band around
    /// upright where it holds.
    pub tip_flop: f32,
    pub tip_flop_from: f32,
    pub tip_flop_falloff: f32,
    pub tip_flop_band: f32,
    /// The spine hinge: head value, where it turns, and from which side fill it takes over.
    pub thin_head: f32,
    pub thin_turn_start: f32,
    pub thin_turn_end: f32,
    pub thin_ramp_start: f32,
    pub thin_front_relax: f32,
    pub thin_curl_ease: f32,

    // The drag curl (a roll added in the vertex shader).
    /// Roll at full drag, radians.
    pub curl_rad: f32,
    pub curl_power: f32,
    /// How far the fold tilts with the grab height, degrees.
    pub fold_tilt_deg: f32,
    pub pivot_u: f32,
    pub pivot_v: f32,
    /// The roll's span (scene units).
    pub span: f32,
    pub stretch: f32,
    /// Hover curl as a fraction of the drag curl.
    pub hover_frac: f32,

    // The pointer and the stacks' breathing.
    /// Screen widths per half turn while dragging.
    pub half_turn_width: f32,
    /// Push easing rate (1/s), how far it can push near an edge, the edge ease power, and the pull
    /// toward the middle.
    pub push_ease: f32,
    pub edge_curl: f32,
    pub edge_ease_power: f32,
    pub max_reading: f32,

    // The picture.
    /// The picture's grain: the coloured film grain over the books and the wall's shadow, moving each
    /// frame, and the dither in the soft shadows (1: as the reference has it). 0 takes both away (the
    /// shadows take more taps instead), for a smooth picture or a recording that encodes cleanly.
    pub grain: f32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            stiffness: 0.621,
            damping: 0.328_391_35,
            tip_fold: 1.0,
            time_scale: 1.0,
            stack_thickness: 0.632_022,
            sweep_max_deg: 205.349_25,
            page_front_power: 4.0,
            stack_front_power: 4.0,
            end_reverse: 0.089_355,
            reverse_power: 1.991_211,
            flop: 0.6,
            tip_flop: 1.6,
            tip_flop_from: 0.5,
            tip_flop_falloff: 1.0,
            tip_flop_band: 0.28,
            thin_head: 0.38,
            thin_turn_start: 0.015,
            thin_turn_end: 0.13,
            thin_ramp_start: 0.6,
            thin_front_relax: 0.0,
            thin_curl_ease: 0.0,
            curl_rad: 7.02,
            curl_power: 0.86,
            fold_tilt_deg: 31.5,
            pivot_u: 0.74,
            pivot_v: 0.5,
            span: 32.4,
            stretch: 0.0,
            hover_frac: 0.14,
            half_turn_width: 0.73,
            push_ease: 7.0,
            edge_curl: 0.3,
            edge_ease_power: 4.0,
            max_reading: 0.2,
            grain: 1.0,
        }
    }
}

impl Params {
    /// The fields in a fixed order, for hosts that pass numbers (the web build). `@books3d/core`'s
    /// `PARAM_KEYS` lists the same names in the same order.
    pub const FIELDS: usize = 35;

    pub fn to_array(&self) -> [f32; Self::FIELDS] {
        [
            self.stiffness,
            self.damping,
            self.tip_fold,
            self.time_scale,
            self.stack_thickness,
            self.sweep_max_deg,
            self.page_front_power,
            self.stack_front_power,
            self.end_reverse,
            self.reverse_power,
            self.flop,
            self.tip_flop,
            self.tip_flop_from,
            self.tip_flop_falloff,
            self.tip_flop_band,
            self.thin_head,
            self.thin_turn_start,
            self.thin_turn_end,
            self.thin_ramp_start,
            self.thin_front_relax,
            self.thin_curl_ease,
            self.curl_rad,
            self.curl_power,
            self.fold_tilt_deg,
            self.pivot_u,
            self.pivot_v,
            self.span,
            self.stretch,
            self.hover_frac,
            self.half_turn_width,
            self.push_ease,
            self.edge_curl,
            self.edge_ease_power,
            self.max_reading,
            self.grain,
        ]
    }

    /// Reads `to_array`'s layout; missing or non-finite values keep the defaults, and each is kept in a
    /// range the model survives.
    pub fn from_slice(v: &[f32]) -> Self {
        let d = Self::default();
        let mut i = 0;
        let mut at = |or: f32, lo: f32, hi: f32| {
            let x = crate::curve::within(v.get(i).copied().filter(|x| x.is_finite()).unwrap_or(or), lo, hi);
            i += 1;
            x
        };
        Self {
            stiffness: at(d.stiffness, 0.0, 6.0),
            damping: at(d.damping, 0.0, 2.0),
            tip_fold: at(d.tip_fold, 0.0, 1.0),
            time_scale: at(d.time_scale, 0.0, 4.0),
            stack_thickness: at(d.stack_thickness, 0.05, 2.0),
            sweep_max_deg: at(d.sweep_max_deg, 30.0, 216.0),
            page_front_power: at(d.page_front_power, 0.3, 4.0),
            stack_front_power: at(d.stack_front_power, 0.3, 4.0),
            end_reverse: at(d.end_reverse, 0.0, 1.5),
            reverse_power: at(d.reverse_power, 0.3, 8.0),
            flop: at(d.flop, -2.0, 2.0),
            tip_flop: at(d.tip_flop, 0.0, 3.0),
            tip_flop_from: at(d.tip_flop_from, 0.0, 0.98),
            tip_flop_falloff: at(d.tip_flop_falloff, 0.05, 4.0),
            tip_flop_band: at(d.tip_flop_band, 0.02, 0.5),
            thin_head: at(d.thin_head, 0.0, 1.0),
            thin_turn_start: at(d.thin_turn_start, 0.0, 1.0),
            thin_turn_end: at(d.thin_turn_end, 0.0, 1.0),
            thin_ramp_start: at(d.thin_ramp_start, 0.0, 0.99),
            thin_front_relax: at(d.thin_front_relax, 0.0, 1.0),
            thin_curl_ease: at(d.thin_curl_ease, 0.0, 1.0),
            curl_rad: at(d.curl_rad, 0.0, 4.0 * std::f32::consts::PI),
            curl_power: at(d.curl_power, 0.01, 6.0),
            fold_tilt_deg: at(d.fold_tilt_deg, 0.0, 45.0),
            pivot_u: at(d.pivot_u, 0.0, 1.0),
            pivot_v: at(d.pivot_v, 0.0, 1.0),
            span: at(d.span, 0.001, 80.0),
            stretch: at(d.stretch, 0.0, 2.0),
            hover_frac: at(d.hover_frac, 0.0, 1.0),
            half_turn_width: at(d.half_turn_width, 0.1, 3.0),
            push_ease: at(d.push_ease, 0.0, 60.0),
            edge_curl: at(d.edge_curl, 0.0, 1.0),
            edge_ease_power: at(d.edge_ease_power, 1.0, 8.0),
            max_reading: at(d.max_reading, 0.0, 1.0),
            grain: at(d.grain, 0.0, 2.0),
        }
    }

    /// The curl sweep cap: `min(sweep_max, 6·stiffness)`.
    pub fn sweep(&self) -> f32 {
        self.sweep_max_deg.to_radians().min(6.0 * self.stiffness)
    }
}
