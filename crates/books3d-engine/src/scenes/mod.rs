//! The shelf's scenes (`createShelf({ scene })`), each a part of its own loaded by the `shelf` part
//! (`parts::ShelfKit`): a stack, a crate, a spiral bookcase and the Library of Babel. A scene wraps the
//! row (`books3d_sim::Row`, made by the `shelf` part and reached only through its trait object, so its
//! code stays in that part) and forwards it the input, a scene whose track runs up the screen with
//! its axes swapped; each frame it places the books its own way (`books3d_sim::scenes`), and draws its
//! scenery after them.

pub(crate) mod babel;
pub(crate) mod bin;
pub(crate) mod boxes;
pub(crate) mod spiral;
pub(crate) mod stack;

use crate::parts::{RowSpec, Shelf};
use books3d_sim::scenes;

/// What a scene adds to the row.
pub(crate) trait Scene: 'static {
    /// Whether its track runs up the screen: a drag or a wheel up and down moves it (down brings on
    /// the next book), and a sideways one is left to the page.
    const UPRIGHT: bool;
    /// Whether a press on the book in hand and a pull upward lifts it out (`pull`), rather than
    /// moving the track.
    const PULLS: bool = false;
    /// The book in hand pulled up by `share` of the way out, or let go (`None`): returns whether it
    /// was pulled far enough to come out to open.
    fn pull(&mut self, _share: Option<f32>) -> bool {
        false
    }
    /// The view at the row's plane: half its width and height. Returns how far the scene zooms out
    /// (1: not at all), which the drag's pixels follow.
    fn view(&mut self, _half: f32, _high: f32) -> f32 {
        1.0
    }
    /// One frame of its own motion, after the row's (`f.shelved` is the row's layout). Returns
    /// whether it is still moving.
    fn step(&mut self, _f: &scenes::Frame, _dt: f32) -> bool {
        false
    }
    /// Places the books (from `f.shelved`), and sets the camera and the wall; `centre`: the view's
    /// middle across.
    fn place(&mut self, f: &mut scenes::Frame, centre: f32);
    /// Draws its scenery (`parts::Shelf::draw`).
    fn draw(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _format: wgpu::TextureFormat,
        _layout: &wgpu::BindGroupLayout,
        _pass: &mut wgpu::RenderPass<'_>,
    ) {
    }
}

/// A scene over the row.
pub(crate) struct Shown<S> {
    row: Box<dyn Shelf>,
    scene: S,
    /// The row's layout as of the last frame.
    f: scenes::Frame,
    centre: f32,
    /// A press on the book in hand, held back until it moves (a pull up, or the track's drag), and the
    /// pull under way (the press's height); and whether a pull let go of takes the book out to open.
    held: Option<(f32, f32, f64, bool)>,
    pulling: Option<f32>,
    open: bool,
}

/// A pull of this many CSS pixels lifts the book in hand all the way (`Scene::pull`'s 1); a press
/// moving less than this is still a click.
const PULL_PX: f32 = 140.0;
const SLOP: f32 = 8.0;

impl<S: Scene> Shown<S> {
    pub(crate) fn boxed(new_row: crate::parts::NewRow, spec: RowSpec, scene: S) -> Box<dyn Shelf> {
        Box::new(Self { row: new_row(spec), scene, f: scenes::Frame::new(glam::Vec3::ZERO), centre: 0.0, held: None, pulling: None, open: false })
    }

    /// A position on the screen as the row takes it: across, or up the screen (down to the next book).
    fn along(x: f32, y: f32) -> (f32, f32) {
        if S::UPRIGHT {
            (-y, x)
        } else {
            (x, y)
        }
    }
}

impl<S: Scene> Shelf for Shown<S> {
    fn selected(&self) -> usize {
        self.row.selected()
    }
    fn view(&mut self, half: f32, high: f32, centre: f32, px: f32) {
        self.centre = centre;
        let zoom = self.scene.view(half, high);
        self.row.view(if S::UPRIGHT { high } else { half } / zoom, high / zoom, centre, px * zoom);
    }
    fn step(&mut self, dir: i32, repeat: bool) -> bool {
        self.row.step(dir, repeat)
    }
    fn select(&mut self, i: usize, now: f64) -> bool {
        self.row.select(i, now)
    }
    fn wheel(&mut self, dx: f32, dy: f32, now: f64) -> bool {
        if S::UPRIGHT {
            self.row.wheel(dy, dx, now)
        } else {
            self.row.wheel(dx, dy, now)
        }
    }
    fn press(&mut self, x: f32, y: f32, now: f64, touch: bool, focus: bool) {
        self.pulling = None;
        if S::PULLS && focus {
            self.held = Some((x, y, now, touch));
            return;
        }
        let (a, b) = Self::along(x, y);
        self.row.press(a, b, now, touch, focus);
    }
    fn drag(&mut self, x: f32, y: f32, now: f64) {
        if let Some((x0, y0, t0, touch)) = self.held.filter(|_| S::PULLS) {
            let (dx, up) = (x - x0, y0 - y);
            if up >= SLOP && up > dx.abs() {
                self.held = None;
                self.pulling = Some(y0);
            } else if dx * dx + up * up >= SLOP * SLOP {
                // Not a pull: the track's drag, from where the press was.
                self.held = None;
                let (a, b) = Self::along(x0, y0);
                self.row.press(a, b, t0, touch, true);
            } else {
                return;
            }
        }
        if let Some(y0) = self.pulling.filter(|_| S::PULLS) {
            self.scene.pull(Some((y0 - y) / PULL_PX));
            return;
        }
        let (a, b) = Self::along(x, y);
        self.row.drag(a, b, now);
    }
    fn dragged(&self) -> bool {
        self.pulling.is_some() || self.row.dragged()
    }
    fn release(&mut self, now: f64) {
        self.held = None;
        if self.pulling.take().is_some() {
            self.open |= self.scene.pull(None);
        }
        self.row.release(now);
    }
    fn hint(&mut self) {
        self.row.hint();
    }
    fn hover(&mut self, i: Option<usize>) {
        self.row.hover(i);
    }
    fn pointer(&mut self, x: f32, y: f32) {
        self.row.pointer(x, y);
    }
    fn update(&mut self, dt: f32, now: f64, free: bool) -> bool {
        let moving = self.row.update(dt, now, free);
        self.row.stage(&mut self.f);
        self.scene.step(&self.f, dt.clamp(0.0, 0.05)) || moving
    }
    fn stage(&mut self, f: &mut scenes::Frame) {
        self.row.stage(f);
        self.scene.place(f, self.centre);
        f.open |= std::mem::take(&mut self.open);
    }
    fn lead(&self) -> f32 {
        self.row.lead()
    }
    fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layout: &wgpu::BindGroupLayout,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        self.scene.draw(device, queue, format, layout, pass);
    }
}
