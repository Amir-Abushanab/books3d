//! The book engine in the browser: WebGPU (default features) or, built with `--features webgl`, the
//! WebGL 2 fallback for browsers without WebGPU. `BookView` is the engine's stage on a canvas; the page
//! owns the frame loop, input listeners and sizing (packages/core/src/book.ts) and forwards them, with
//! times in seconds and pointer positions in CSS pixels from the canvas's top-left.

#![cfg(target_arch = "wasm32")]

use books3d_engine::{Design, LoadError, Part, Stage};
use books3d_sim::Params;
use std::sync::{Arc, Mutex};
use wasm_bindgen::prelude::*;

/// The first thing that went wrong with the GPU. Once set, the view stops drawing; the page can fall
/// back to the other build.
#[derive(Clone, Default)]
struct Failure(Arc<Mutex<Option<String>>>);

impl Failure {
    fn set(&self, message: String) {
        let mut f = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if f.is_none() {
            *f = Some(message);
        }
    }
    fn get(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// `BookView.pointer` kinds.
const DOWN: u32 = 0;
const MOVE: u32 = 1;
const UP: u32 = 2;
const CANCEL: u32 = 3;
const LEAVE: u32 = 4;
const SPIN: u32 = 5;

#[wasm_bindgen]
pub struct BookView {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    stage: Stage,
    failure: Failure,
}

fn err(e: &dyn std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

fn load_error(e: LoadError) -> JsValue {
    // A part of the engine that couldn't be downloaded is a network problem, not a GPU one: the page
    // (packages/core/src/mount.ts) tells them apart by the error's name.
    let error = js_sys::Error::new(&e.to_string());
    error.set_name("Books3dLoadError");
    error.into()
}

/// Loads a lazily loaded part of the engine (`shelf`, `binding`, `details`, `thumbs`, `metal`, `scroll`,
/// `read`, `spin`, `strip`, or a shelf's scene once `shelf` is: `stack`, `bin`, `spiral`, `babel`): its
/// wasm chunk downloads the first time. Rejects with an error named
/// `Books3dLoadError` when it couldn't be downloaded (a later call tries again).
#[wasm_bindgen]
pub async fn load_part(name: String) -> Result<(), JsValue> {
    let part = Part::from_name(&name).ok_or_else(|| JsValue::from_str("no such part"))?;
    books3d_engine::load(part).await.map_err(load_error)
}

#[wasm_bindgen]
impl BookView {
    /// Starts the GPU on `canvas` (sized by the page, in device pixels) with a feel
    /// (`Params::from_slice` layout) and either one design (`Design::from_slice` layout, `scene` 0) or,
    /// for a shelf, several one after another with `selected` in hand, in a row (`scene` 1) or one of
    /// its scenes (2 a stack, 3 a crate, 4 a spiral bookcase, 5 the Library of Babel). Loads the parts
    /// of the engine they need (`load_part`), rejecting with a `Books3dLoadError` when one couldn't be
    /// downloaded.
    pub async fn create(canvas: web_sys::HtmlCanvasElement, design: &[f32], params: &[f32], scene: u32, selected: u32) -> Result<BookView, JsValue> {
        console_error_panic_hook::set_once();
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = if cfg!(feature = "webgl") { wgpu::Backends::GL } else { wgpu::Backends::BROWSER_WEBGPU };
        let instance = wgpu::Instance::new(desc);
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|e| err(&e))?;
        let adapter =
            instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() }).await.map_err(|e| err(&e))?;
        // WebGL 2 cannot meet WebGPU's default limits.
        let required_limits =
            if cfg!(feature = "webgl") { wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()) } else { wgpu::Limits::default() };
        let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor { required_limits, ..Default::default() }).await.map_err(|e| err(&e))?;
        let failure = Failure::default();
        let lost = failure.clone();
        device.set_device_lost_callback(move |reason, message| lost.set(format!("device lost ({reason:?}): {message}")));
        let errors = failure.clone();
        device.on_uncaptured_error(Arc::new(move |e| errors.set(format!("GPU error: {e}"))));
        let caps = surface.get_capabilities(&adapter);
        // The shader encodes sRGB itself for a non-sRGB target, which is what WebGPU canvases offer.
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).or_else(|| caps.formats.first().copied()).ok_or("no surface format")?;
        let alpha_mode =
            if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PreMultiplied) { wgpu::CompositeAlphaMode::PreMultiplied } else { caps.alpha_modes[0] };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        let params = Params::from_slice(params);
        let stage = if scene > 0 {
            let designs = design.chunks(Design::FIELDS).map(Design::from_slice).collect();
            let scene = (scene as usize).checked_sub(2).and_then(|i| Part::SCENES.get(i)).copied().unwrap_or(Part::Shelf);
            Stage::new_shelf(&device, &queue, format, designs, params, selected as usize, scene).await
        } else {
            Stage::new(&device, &queue, format, Design::from_slice(design), params).await
        }
        .map_err(load_error)?;
        if let Some(f) = failure.get() {
            return Err(JsValue::from_str(&f));
        }
        Ok(BookView { device, queue, surface, config, stage, failure })
    }

    /// The canvas's new size: in device pixels, and in CSS pixels (what pointer positions use).
    pub fn resize(&mut self, width: u32, height: u32, css_width: f32, css_height: f32) {
        self.stage.resize(css_width, css_height);
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// A pointer event (0 down, 1 move, 2 up, 3 cancel, 4 left the canvas) at CSS pixel `(x, y)`, time
    /// `t` in seconds, by a finger if `touch`, from pointer `id`. For a press, returns whether it took
    /// hold of the book. Kind 5 is no pointer: the closed book turns round `x` times over `y` seconds
    /// (`Stage::spin`; returns whether it does), as if flung.
    pub fn pointer(&mut self, kind: u32, x: f32, y: f32, t: f64, touch: bool, id: u32) -> bool {
        match kind {
            DOWN => self.stage.pointer_down_id(x, y, t, touch, id),
            MOVE => {
                self.stage.pointer_move_id(x, y, t, id);
                true
            }
            UP | CANCEL => {
                self.stage.pointer_up_id(t, kind == CANCEL, id);
                true
            }
            LEAVE => {
                self.stage.pointer_leave();
                true
            }
            // A turn asked for: `x` turns over `y` seconds, the boards flapping `t` of a fling's flap.
            SPIN => self.stage.spin(x, y, t as f32),
            _ => false,
        }
    }

    /// Goes to reading index `page` (more than three leaves away, they turn over together). Returns
    /// whether the page changes.
    pub fn go_to(&mut self, page: u32) -> bool {
        self.stage.go_to(page as usize)
    }

    /// Goes to the thumb-index section whose tab's label has character `ch` (1 to 26 for A to Z, 27 to
    /// 36 for 0 to 9), opening the book at it if it is shut. Returns whether there is one.
    pub fn go_to_tab(&mut self, ch: u32) -> bool {
        self.stage.go_to_tab(ch.min(63) as u8)
    }

    /// An accordion's strip, pulled out of its boards: `act` 1 pulls it out flat (`a` > 0.5, opening
    /// the book first if it is shut) or folds it back in, 2 turns it over (or back) once it is out, 3
    /// pans it by `a` panels across the screen and zooms it by `b`; 0 just asks. Returns its state as
    /// bits: 1 it is out of its folds (pulled out any way), 2 it lies flat, 4 it is turned over any
    /// way, 8 it is on its way out (else back in), 16 on its way over, 32 it did as asked, 64 the book
    /// in hand is an accordion.
    pub fn strip(&mut self, act: u32, a: f32, b: f32) -> u32 {
        let did = match act {
            1 => self.stage.unfold(a > 0.5),
            2 => self.stage.turn_over(),
            3 => self.stage.strip_view(a, b),
            _ => false,
        };
        let [u, t, out, over] = self.stage.strip();
        [u > 0.0, u >= 1.0, t > 0.0, out > 0.5, over > 0.5, did, self.stage.design().binding == books3d_engine::ACCORDION]
            .iter()
            .rev()
            .fold(0, |bits, on| (bits << 1) | u32::from(*on))
    }

    /// The shelf's book in hand, and how many it holds.
    pub fn selected(&self) -> u32 {
        self.stage.selected() as u32
    }

    pub fn books(&self) -> u32 {
        self.stage.books() as u32
    }

    /// Picks a book from the shelf (only while the one in hand is closed). Returns whether it changed.
    pub fn select(&mut self, i: u32) -> bool {
        self.stage.select(i as usize)
    }

    /// Steps along the shelf by one book (`dir` ±1); steps queue, three at most, and a key's
    /// auto-repeat (`repeat`) only queues when none are waiting. Returns whether it was taken in.
    pub fn step(&mut self, dir: i32, repeat: bool) -> bool {
        self.stage.step(dir, repeat)
    }

    /// A wheel's travel (CSS pixels) at `t` seconds. Returns whether the shelf took it.
    pub fn wheel(&mut self, dx: f32, dy: f32, t: f64) -> bool {
        self.stage.wheel(dx, dy, t)
    }

    /// Read mode, for phones: open, one page at a time, panned and pinched by touch. It stays off
    /// until the `read` part is loaded (`load_part`).
    pub fn set_read_mode(&mut self, on: bool) {
        self.stage.set_read_mode(on);
    }

    /// Opens (`true`) or closes the book.
    pub fn set_open(&mut self, open: bool) {
        self.stage.set_open(open);
    }

    /// Whether the book can be opened (on by default): off, a click on it is only reported (`take_click`).
    pub fn set_openable(&mut self, on: bool) {
        self.stage.set_openable(on);
    }

    /// Whether the closed book was clicked since the last call.
    pub fn take_click(&mut self) -> bool {
        self.stage.take_click()
    }

    /// Whether the book is open or opening.
    pub fn is_open(&self) -> bool {
        self.stage.is_open()
    }

    /// Turns a page (`dir` > 0 forward). Returns whether one turns.
    pub fn flip(&mut self, dir: i32) -> bool {
        self.stage.flip(dir)
    }

    /// Runs the book to `t` (seconds). Returns whether the page should keep drawing frames.
    pub fn advance(&mut self, t: f64) -> bool {
        self.stage.advance(t)
    }

    /// What the page's sound follows, after `advance` (see `Stage::cues`): leaf speed, landings and the
    /// last one's speed, leaves turning together and how far over, the boards' swing.
    pub fn cues(&self) -> Vec<f32> {
        self.stage.cues().to_vec()
    }

    /// Points on the open spread's left or right page on the canvas (CSS pixels), at `points`, (x, y)
    /// fractions of its image from its top left; empty when that page isn't drawn as a live leaf now.
    pub fn page_points(&self, left: bool, points: &[f32]) -> Vec<f32> {
        self.stage.page_points(left, points)
    }

    /// Seconds from `t` until the idle book starts moving on its own (or a negative number if it
    /// won't), so the page can sleep until then.
    pub fn wakes_in(&self, t: f64) -> f64 {
        self.stage.wakes_in(t).unwrap_or(-1.0)
    }

    /// Draws the current state. Returns false when the GPU has failed (see `failure`).
    pub fn render(&mut self) -> bool {
        if self.failure.get().is_some() {
            return false;
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => {
                self.surface.configure(&self.device, &self.config);
                return true;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        self.stage.render(&self.device, &self.queue, &view, self.config.width, self.config.height);
        self.queue.present(frame);
        true
    }

    pub fn failure(&self) -> Option<String> {
        self.failure.get()
    }

    pub fn set_params(&mut self, params: &[f32]) {
        self.stage.set_params(Params::from_slice(params));
    }

    pub fn params(&self) -> Vec<f32> {
        self.stage.params().to_array().to_vec()
    }

    /// A new design for the book in hand. The parts its binding and details need are loaded first
    /// (`load_part`: `Design::needs`); until then it is drawn without them.
    pub fn set_design(&mut self, design: &[f32]) {
        self.stage.set_design(Design::from_slice(design));
    }

    /// Folds a spiral book's left-hand side round behind it, or back. Returns whether it moves.
    pub fn fold(&mut self, folded: bool) -> bool {
        self.stage.fold(folded)
    }

    pub fn set_reduced_motion(&mut self, on: bool) {
        self.stage.set_reduced_motion(on);
    }

    /// The page the book is open at: how many leaves lie on the left.
    pub fn opened(&self) -> u32 {
        self.stage.opened() as u32
    }

    /// Leaves in the book.
    pub fn leaves(&self) -> u32 {
        self.stage.leaf_count() as u32
    }

    /// Where the book's reading index is heading (a turn or jump on its way), or where it is.
    pub fn heading(&self) -> u32 {
        self.stage.heading() as u32
    }

    /// Book `book`'s content: whether it has pages of its own (blank paper until each page's
    /// texture is up, instead of the placeholder art), where its cover art is in the cover store
    /// (`slot`: a quarter-layer slot, layer × 4 + slot; `layer`: a whole layer; −1: none), and its
    /// cover's material (24 numbers, `books3d_engine`'s `COVER_MATERIAL` layout).
    pub fn set_content(&mut self, book: u32, content: bool, slot: i32, layer: i32, material: &[f32]) {
        self.stage.set_content(book as usize, content, slot, layer, material);
    }

    /// Makes a new page store (`layers` pages of `width` × `height` with `levels` mips) or, with
    /// `cover`, cover store. Whatever was mapped from the old one is unmapped. With `atlas` above 0 the
    /// page store's last layer is an atlas of `atlas` × `atlas` small copies of pages, each drawn (until
    /// its page's own image is up) by mapping the page to `−2 − cell` (`set_page_layer`).
    pub fn make_store(&mut self, cover: bool, width: u32, height: u32, layers: u32, levels: u32, atlas: u32) {
        self.stage.make_store(&self.device, cover, width, height, layers, levels, atlas);
    }

    /// Copies `canvas` (the size of that mip level) into mip `level` of layer `layer` of the page
    /// store or, with `cover`, the cover store. The canvas must not be tainted.
    pub fn upload(&mut self, cover: bool, layer: u32, level: u32, canvas: web_sys::HtmlCanvasElement) {
        let size = wgpu::Extent3d { width: canvas.width(), height: canvas.height(), depth_or_array_layers: 1 };
        self.queue.copy_external_image_to_texture(
            &wgpu::CopyExternalImageSourceInfo { source: wgpu::ExternalImageSource::HTMLCanvasElement(canvas), origin: wgpu::Origin2d::ZERO, flip_y: false },
            wgpu::CopyExternalImageDestInfo {
                texture: self.stage.store(cover),
                mip_level: level,
                origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                aspect: wgpu::TextureAspect::All,
                color_space: wgpu::PredefinedColorSpace::Srgb,
                premultiplied_alpha: false,
            },
            size,
        );
        // WebGPU copies the canvas as it is now. wgpu's WebGL backend only records the copy and reads
        // the canvas when the queue is next submitted, by when the page has drawn the next image into
        // it (the covers are lettered one after another in one canvas): submit now.
        if cfg!(feature = "webgl") {
            self.queue.submit(std::iter::empty());
        }
    }

    /// Writes `pixels` (RGBA, 8 bits a channel, `width` × `height`) at (`x`, `y`) of mip `level` of
    /// layer `layer` of the page store (where the browser's copy of a canvas waits on the GPU: WebGL 2
    /// reads a texture array's image back through the CPU, and Safari's WebGPU stalls too) or, with
    /// `cover`, the cover store (whose alpha is data, which a canvas would premultiply).
    pub fn upload_pixels(&mut self, cover: bool, layer: u32, level: u32, x: u32, y: u32, width: u32, height: u32, pixels: &[u8]) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: self.stage.store(cover),
                mip_level: level,
                origin: wgpu::Origin3d { x, y, z: layer },
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }

    /// Makes the MSAA colour and depth targets transient (memoryless where the GPU can), from the next
    /// ones made: only where the browser has `GPUTextureUsage.TRANSIENT_ATTACHMENT`, as an unknown
    /// usage bit fails every frame. Before the first frame.
    pub fn set_transient(&mut self, on: bool) {
        self.stage.set_transient(on);
    }

    /// Whether a page with gold (its image's alpha below 1) is up in the page store: the gold is drawn
    /// over the pages, burnished, until the store is made again.
    pub fn set_gilt(&mut self, on: bool) {
        self.stage.set_gilt(on);
    }

    /// Draws content page `page` (from 0) of book `book` from layer `layer` of the page store, from
    /// cell `c` of its atlas (`−2 − c`), or (−1) as blank paper.
    pub fn set_page_layer(&mut self, book: u32, page: u32, layer: i32) {
        self.stage.set_page_layer(book as usize, page as usize, layer);
    }

    /// The content pages (from 0) of the book in hand drawn this frame.
    pub fn pages_drawn(&self) -> Vec<u32> {
        self.stage.pages_drawn()
    }

    /// Book `book`'s spine, across over tall.
    pub fn spine_aspect(&self, book: u32) -> f32 {
        self.stage.spine_aspect(book as usize)
    }
}
