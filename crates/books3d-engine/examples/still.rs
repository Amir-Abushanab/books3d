//! Renders the book to a PNG without a window: `cargo run -p books3d-engine --example still -- out.png
//! [seconds into a turn] [drag]`. With a time, the book starts a turn and is drawn that far into it.
//! With `drag`, a hand holds the top right leaf at its edge and lifts it toward the spine instead.

use books3d_engine::{Design, Stage};
use books3d_sim::Params;
use glam::Vec2;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "still.png".into());
    let at: Option<f64> = args.get(2).and_then(|a| a.parse().ok());
    let drag = args.get(3).is_some_and(|a| a == "drag");
    let (w, h) = (1200u32, 800u32);
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut stage = Stage::new(&device, format, Design::default(), Params::default());
    stage.advance(0.0);
    if let Some(at) = at {
        if drag {
            stage.pointer_down(Vec2::new(0.62, -0.1), 0.0);
            let mut t = 0.0;
            while t < at {
                t += 1.0 / 120.0;
                let u = (t / at) as f32;
                stage.pointer_move(Vec2::new(0.62 - 0.55 * u, -0.1 + 0.5 * u), t);
                stage.advance(t);
            }
        } else {
            stage.flip(1.0, 0.0);
            let mut t = 0.0;
            while t < at {
                t = (t + 1.0 / 120.0).min(at);
                stage.advance(t);
            }
        }
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    stage.render(&device, &queue, &texture.create_view(&Default::default()), w, h);
    let row = (w * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let data = buffer.slice(..).get_mapped_range().expect("mapped");
    // Composite over a desk colour so the transparent background reads.
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let i = (y * row + x * 4) as usize;
            let a = f32::from(data[i + 3]) / 255.0;
            for c in 0..3 {
                let bg = [222.0, 226.0, 232.0][c];
                px.push((f32::from(data[i + c]) + bg * (1.0 - a)).min(255.0) as u8);
            }
            px.push(255);
        }
    }
    let file = std::fs::File::create(&out).expect("create");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().expect("header").write_image_data(&px).expect("write");
}
