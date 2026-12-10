//! Read mode, for phones: the open book zoomed to one page at a time, panned and pinched by touch
//! (`books3d_sim::ReadView`); a finger held still, or swiping on past the end of the pan, is handed
//! to the page as a drag. The `read` part of the engine (`parts`): the stage reaches this code only
//! through `READER`, which it holds while read mode is on.

use crate::Stage;
use books3d_sim::{ReadView, BOARD_OVERHANG, PAGE_HEIGHT, PAGE_WIDTH};
use glam::Vec2;

/// A finger on the open book in read mode: its pointer, where it came down and when, where it is,
/// and whether it has been read yet as a pan.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReadTouch {
    id: u32,
    start: Vec2,
    t0: f64,
    at: Vec2,
    panning: bool,
}

/// Read mode's zoom at most this many times the spread (fitting a page to the screen).
const READ_FIT_MAX: f32 = 3.0;

/// Read mode's handling of the stage's touches and frames.
pub(crate) trait Reader: Sync {
    /// A press: `Some(took)` when read mode handles it, `None` to let the stage have it.
    fn down(&self, s: &mut Stage, at: Vec2, t: f64, touch: bool, id: u32) -> Option<bool>;
    /// Pointer `id` moved: whether read mode handled it.
    fn moved(&self, s: &mut Stage, at: Vec2, t: f64, id: u32) -> bool;
    /// Pointer `id` lifted: whether read mode handled it.
    fn up(&self, s: &mut Stage, t: f64, cancel: bool, id: u32) -> bool;
    /// One frame: whether read mode's view is still moving.
    fn advance(&self, s: &mut Stage, t: f64, dt: f32) -> bool;
}

pub(crate) struct Touches;

pub(crate) static READER: Touches = Touches;

impl Reader for Touches {
    fn down(&self, s: &mut Stage, at: Vec2, t: f64, touch: bool, id: u32) -> Option<bool> {
        if touch && s.reading() && s.read_drag.is_none() && s.touches.len() < 2 {
            s.touches.push(ReadTouch { id, start: at, t0: t, at, panning: false });
            if let Some(r) = &mut s.read {
                if s.touches.len() == 1 {
                    r.press(at.x, t * 1000.0);
                } else {
                    let (a, b) = (s.touches[0].at, s.touches[1].at);
                    r.pinch((a - b).length(), 0.5 * (a.x + b.x));
                }
            }
            return Some(true);
        }
        (!s.touches.is_empty()).then_some(false)
    }

    fn moved(&self, s: &mut Stage, at: Vec2, t: f64, id: u32) -> bool {
        let Some(i) = s.touches.iter().position(|f| f.id == id) else { return false };
        s.touches[i].at = at;
        if s.read_drag == Some(id) {
            if let Some(hit) = s.hit(at, true) {
                let w = 2.0 * s.css.x;
                s.book_mut().pointer_move(at.x, at.y, hit, w, t * 1000.0);
            }
            return true;
        }
        if s.touches.len() == 2 {
            let (a, b) = (s.touches[0].at, s.touches[1].at);
            if let Some(r) = &mut s.read {
                r.drag(0.5 * (a.x + b.x), Some((a - b).length()), t * 1000.0);
            }
            return true;
        }
        let f = s.touches[i];
        let d = at - f.start;
        if !f.panning && d.length() > books3d_sim::SLOP {
            // Sideways at the end of the pan: the page takes it and turns. Otherwise a pan.
            let edge = s.read.as_ref().is_some_and(|r| r.at_edge(d.x));
            if d.x.abs() > d.y.abs() && edge {
                take_page(s, i, t);
                return true;
            }
            s.touches[i].panning = true;
        }
        if s.touches[i].panning {
            if let Some(r) = &mut s.read {
                r.drag(at.x, None, t * 1000.0);
            }
        }
        true
    }

    fn up(&self, s: &mut Stage, t: f64, cancel: bool, id: u32) -> bool {
        let Some(i) = s.touches.iter().position(|f| f.id == id) else { return false };
        let f = s.touches.remove(i);
        if s.read_drag == Some(id) {
            s.read_drag = None;
            s.book_mut().pointer_up(t * 1000.0, cancel);
            s.touches.clear();
        } else if s.touches.is_empty() {
            if let Some(r) = &mut s.read {
                r.release();
            }
            // A tap turns toward the half it was on, as a click does.
            if !cancel && !f.panning && t - f.t0 < books3d_sim::HOLD_MS / 1000.0 {
                let hit = s.hit(f.start, false);
                if s.book_mut().pointer_down(f.start.x, f.start.y, hit, t * 1000.0) {
                    s.book_mut().pointer_up(t * 1000.0, false);
                }
            }
        } else if let Some(r) = &mut s.read {
            // One finger of a pinch lifted: the other pans on from here.
            r.release();
            let g = &mut s.touches[0];
            g.start = g.at;
            g.panning = true;
            r.press(g.at.x, t * 1000.0);
        }
        true
    }

    fn advance(&self, s: &mut Stage, t: f64, dt: f32) -> bool {
        // A finger held still for 300 ms takes the page; the page in view pushes.
        let mut moving = false;
        if s.book().is_open() {
            measure(s);
            if s.touches.len() == 1 && s.read_drag.is_none() && !s.touches[0].panning && t - s.touches[0].t0 >= books3d_sim::HOLD_MS / 1000.0 {
                take_page(s, 0, t);
            }
            if let Some(r) = &mut s.read {
                moving = r.step(dt);
            }
            let side = s.read.as_ref().map(ReadView::side);
            s.book_mut().set_read_side(side);
        } else if s.read.is_some() && s.book().cover_progress() <= 0.0 {
            s.read = None;
            s.touches.clear();
            s.book_mut().set_read_side(None);
        }
        moving
    }
}

/// A top-bound page in read mode fills this much of the screen's height at most.
const TOP_MARGIN: f32 = 0.82;

/// Measures the open spread on screen without read mode's zoom: the zoom that fits a page to the
/// width, the spread's centre, and how far a page's middle sits from it at that zoom.
fn measure(s: &mut Stage) {
    if s.slots[s.active].design.binding == crate::SCROLL {
        return measure_scroll(s);
    }
    // A top-bound page is measured where its paper is, at the block's height: fitted to the screen's
    // height with a margin, the paper's nearness to the eye would take its gutter past the edge.
    let top = s.slots[s.active].design.details[8] > 0.5;
    let lift = if top { s.book().stack_half() } else { 0.0 };
    let (l, r, spine, mid) = s.spread_on_screen(lift);
    // The pages' fore-edges and gutters across the screen (a top-bound book's, as its boards lie).
    let mut pages = [l, 0.5 * (l + r), 0.5 * (l + r), r];
    let page_px = 0.5 * ((r - spine).abs() + (spine - l).abs()).max(1.0);
    // A top-bound book's spread is turned a quarter on screen, its pages one above the other: a page
    // fits whole, its height (the spread's across) in the screen's and its width (a page's height in
    // the frame, as tall as the boards) in the screen's width, smaller than the spread drawn if it must.
    let d = &s.slots[s.active].design;
    // Its page's middle (up the physics' screen, across the drawn one) is centred, and it is fitted with
    // a margin round it, as a page held up in landscape would be (a side-bound page is fitted to the
    // width, its gutter at the screen's edge, where a top-bound one's would run along the top).
    // Where both of a top-bound book's pages fit the screen one above the other at not much less than
    // one alone would (a pad on a phone held upright), the view takes the two and rests between them:
    // fitted to one, the other ran off the top of the screen.
    let mut both = false;
    s.read_fit = if top {
        let high = page_px * d.stretch * (PAGE_HEIGHT + 2.0 * crate::BOARD_SQUARE) / (PAGE_WIDTH + BOARD_OVERHANG);
        let one = (TOP_MARGIN * s.css.y / page_px).min(s.css.x / high).min(READ_FIT_MAX);
        let two = (0.48 * s.css.y / page_px).min(s.css.x / high).min(READ_FIT_MAX);
        both = two >= 0.6 * one;
        if both {
            two
        } else {
            one
        }
    } else {
        // (Where the paper is, the wider of the two pages: away from the middle of the book the page
        // on the thicker stack lies nearer the eye, wider on screen and further out than the boards
        // under it, and fitted to the boards its lines began off the screen's edge.)
        pages = s.pages_on_screen();
        (s.css.x / (pages[3] - pages[2]).abs().max((pages[1] - pages[0]).abs()).max(1.0)).clamp(1.0, READ_FIT_MAX)
    };
    let [le, lg, rg, re] = pages;
    s.read_cross = if top { 1.0 - 2.0 * mid / s.css.y } else { 0.0 };
    // Each page's own middle is centred when the view rests on it: the pan goes as far either way
    // from a centre half-way between the two pages' middles.
    let centre = 0.25 * (le + lg + rg + re);
    s.read_centre = centre / s.css.x * 2.0 - 1.0;
    let page = if both { 0.0 } else { 0.25 * (rg + re - le - lg) * s.read_fit };
    match &mut s.read {
        Some(view) => view.set_page(page),
        None => s.read = Some(ReadView::new(page, 1.0 / s.read_fit)),
    }
}

/// A scroll's section in read mode: the sheet between the rollers and the rollers' edges, fitted to
/// the screen (its width or its height, with a margin) and centred, as a scroll is held open to read;
/// no page is singled out (it has no gutter to put at the screen's edge), so the view doesn't pan from
/// one to the other.
fn measure_scroll(s: &mut Stage) {
    let keep = s.view_proj;
    let proj = glam::camera::rh::proj::directx::perspective(crate::FOV_Y, s.aspect, 1.0, 1000.0);
    s.view_proj = proj * glam::camera::rh::view::look_at_mat4(crate::EYE, crate::PIVOT, glam::Vec3::Y);
    let rot = Vec2::from_angle(-s.book().frame_yaw());
    let (x, h) = (PAGE_WIDTH + 1.2, 0.5 * PAGE_HEIGHT);
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let p = rot.rotate(Vec2::new(sx * x, 0.0));
        let q = s.screen(glam::Vec3::new(p.x, sy * h, p.y));
        (lo, hi) = (lo.min(q), hi.max(q));
    }
    s.view_proj = keep;
    let size = (hi - lo).max(Vec2::ONE);
    s.read_fit = (0.96 * s.css.x / size.x).min(0.9 * s.css.y / size.y).clamp(0.5, READ_FIT_MAX);
    let mid = 0.5 * (lo + hi);
    s.read_centre = mid.x / s.css.x * 2.0 - 1.0;
    s.read_cross = 1.0 - 2.0 * mid.y / s.css.y;
    match &mut s.read {
        Some(view) => view.set_page(0.0),
        None => s.read = Some(ReadView::new(0.0, 1.0 / s.read_fit)),
    }
}

/// Hands a finger in read mode to the page: a press there, dragged to where it is now.
fn take_page(s: &mut Stage, i: usize, t: f64) {
    let ReadTouch { id, start, at, .. } = s.touches[i];
    s.read_drag = Some(id);
    // The view no longer follows this finger (it would wait for it for good).
    if let Some(r) = &mut s.read {
        r.hand_over();
    }
    let hit = s.hit(start, false);
    if s.book_mut().pointer_down(start.x, start.y, hit, t * 1000.0) && at != start {
        if let Some(hit) = s.hit(at, true) {
            // A phone's drag turns a leaf halfway over 1.46 widths of the screen.
            let w = 2.0 * s.css.x;
            s.book_mut().pointer_move(at.x, at.y, hit, w, t * 1000.0);
        }
    }
}
