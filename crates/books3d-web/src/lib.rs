//! The book engine in the browser: WebGPU (default features) or, built with `--features webgl`, the
//! WebGL 2 fallback for browsers without WebGPU. `BookView` is the engine's stage on a canvas; the page
//! owns the frame loop, input listeners and sizing (packages/core/src/book.ts) and forwards them, with
//! times in seconds and pointer positions in normalised device coordinates.

#![cfg(target_arch = "wasm32")]

use books3d_engine::{Design, Stage};
use books3d_sim::Params;
use glam::Vec2;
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

#[wasm_bindgen]
impl BookView {
    /// Starts the GPU on `canvas` (sized by the page, in device pixels) with a design and a feel
    /// (`Design::from_slice`, `Params::from_slice` layouts).
    pub async fn create(canvas: web_sys::HtmlCanvasElement, design: &[f32], params: &[f32]) -> Result<BookView, JsValue> {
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
        let stage = Stage::new(&device, format, Design::from_slice(design), Params::from_slice(params));
        if let Some(f) = failure.get() {
            return Err(JsValue::from_str(&f));
        }
        Ok(BookView { device, queue, surface, config, stage, failure })
    }

    /// The canvas's new size in device pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// A pointer event (0 down, 1 move, 2 up or cancel) at normalised device coordinates, time `t` in
    /// seconds. For a press, returns whether it took hold of a leaf.
    pub fn pointer(&mut self, kind: u32, x: f32, y: f32, t: f64) -> bool {
        match kind {
            DOWN => self.stage.pointer_down(Vec2::new(x, y), t),
            MOVE => {
                self.stage.pointer_move(Vec2::new(x, y), t);
                true
            }
            UP => {
                self.stage.pointer_up(t);
                true
            }
            _ => false,
        }
    }

    /// Turns a page (`dir` > 0 forward). Returns whether one turns.
    pub fn flip(&mut self, dir: f32, t: f64) -> bool {
        self.stage.flip(dir, t)
    }

    /// Runs the physics to `t` (seconds). Returns whether the page should keep drawing frames.
    pub fn advance(&mut self, t: f64) -> bool {
        self.stage.advance(t)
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

    pub fn set_design(&mut self, design: &[f32]) {
        self.stage.set_design(&self.device, Design::from_slice(design));
    }

    pub fn set_reduced_motion(&mut self, on: bool) {
        self.stage.set_reduced_motion(on);
    }

    /// The page the book is open at: how many leaves lie on the left.
    pub fn opened(&self) -> u32 {
        self.stage.opened() as u32
    }
}
