//! Renders the open book to a PNG without a window:
//!
//! ```sh
//! cargo run -p books3d-engine --example still -- out.png [rest|drag|release|turn|jump|closed|opening|closing|peek|spin|shelf|shelf-open] [seconds] [dark] [page=N] [at=X,Y] [zine] [rtl] [scene=stack|crate|spiral|babel]
//! ```
//!
//! `rest`: the pointer resting over the right page. `drag`: the pointer pressed on the right page and
//! dragged left 12 px every 16 ms for `seconds`. `release`: that drag for 0.3 s, then let go and drawn
//! `seconds` later. `turn`: a turn started with the arrow key, drawn that
//! far into it. `jump`: forty leaves turning over together, that far in. `closed`: the closed book; `peek`: with the pointer over it. `opening`, `closing`:
//! that far into opening the closed book, or closing the open one. `spin`: the closed book flung
//! sideways, that long after letting go. `shelf`: 21 books, the middle one face-out; with `seconds`, that long
//! after stepping to the next. `shelf-open`: that shelf with its face-out book opened, `seconds` after
//! (3 s by default); `scene=…` lays the shelf out in one of its scenes. `rtl`: a right-to-left book (on the shelf, every other one, the one in
//! hand among them), drawn mirrored. 1200 × 800, composited over the
//! page background.

use books3d_engine::{Design, Stage};
use books3d_sim::Params;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "still.png".into());
    let mode = args.get(2).map_or("rest", String::as_str);
    let at: f64 = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(0.3);
    let dark = args.iter().any(|a| a == "dark");
    let (w, h) = (1200u32, 800u32);
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    // `page=N` opens the book at leaf N.
    let page = args.iter().find_map(|a| a.strip_prefix("page=")).and_then(|n| n.parse().ok()).unwrap_or(1);
    let closed = matches!(mode, "closed" | "opening" | "peek" | "spin");
    // `zine`: a twelve-leaf zine instead of the book.
    let zine = args.iter().any(|a| a == "zine");
    let rtl = args.iter().any(|a| a == "rtl");
    // `aspect=X`: a page X wide over its height (1.4 a landscape book, 1 a square one).
    let aspect: Option<f32> = args.iter().find_map(|a| a.strip_prefix("aspect=")).and_then(|n| n.parse().ok());
    let design = if zine {
        Design { dark, page, open: !closed, zine, rtl, leaves: 12, thickness: 0.35, ..Design::default() }
    } else {
        Design { dark, page, open: !closed, rtl, ..Design::default() }
    };
    let design = match aspect {
        Some(a) => design.with_aspect(a),
        None => design,
    };
    // `binding=N`: another binding (`books3d_engine::PAPERBACK`, `SPIRAL`, `BOARD_BOOK`…), with
    // `leaves=N` and `thickness=X`.
    let num = |k: &str| args.iter().find_map(|a| a.strip_prefix(k)).and_then(|n| n.parse::<f32>().ok());
    let design = Design {
        binding: num("binding=").map_or(design.binding, |b| b as u8),
        leaves: num("leaves=").map_or(design.leaves, |n| n as usize),
        thickness: num("thickness=").unwrap_or(design.thickness),
        ..design
    };
    for part in books3d_engine::Part::DRAWN.into_iter().filter(|p| design.needs(*p)) {
        pollster::block_on(books3d_engine::load(part)).expect("part");
    }
    // `shelf`: twenty-one books in a row, the middle one face-out; `seconds` after a step along it.
    let shelf = mode.starts_with("shelf");
    let mut stage = if shelf {
        let hex = |h: u32| [((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0];
        let covers = [0x2b_3352, 0x6b_2d2a, 0x2f_4a3a, 0xc9_a96e, 0x1d_1d22, 0x8a_5a3c, 0x3d_5a7a, 0xd8_d2c4, 0x5a_2f4f];
        let designs = (0..21)
            .map(|i| Design {
                cover: hex(covers[(i * 4) % covers.len()]),
                thickness: 1.92 + ((i * 7) % 5) as f32 * 0.4,
                leaves: 80 + 30 * (i % 3),
                dark,
                open: false,
                rtl: rtl && i % 2 == 0,
                ..Design::default()
            })
            .collect();
        // `scene=stack|crate|spiral|babel`: one of the row's scenes.
        let scene = match args.iter().find_map(|a| a.strip_prefix("scene=")) {
            Some("stack") => books3d_engine::Part::Stack,
            Some("crate") => books3d_engine::Part::Bin,
            Some("spiral") => books3d_engine::Part::Spiral,
            Some("babel") => books3d_engine::Part::Babel,
            _ => books3d_engine::Part::Shelf,
        };
        pollster::block_on(Stage::new_shelf(&device, &queue, format, designs, Params::default(), 10, scene)).expect("shelf")
    } else {
        pollster::block_on(Stage::new(&device, &queue, format, design, Params::default())).expect("book")
    };
    stage.resize(w as f32, h as f32);
    let frame = 1.0 / 60.0;
    let mut t = 1.0;
    let run = |stage: &mut Stage, t: &mut f64, seconds: f64| {
        let end = *t + seconds;
        while *t < end {
            *t += frame;
            stage.advance(*t);
        }
    };
    stage.advance(t);
    // A right-to-left book takes the mirror of the left-to-right one's pointer, so its still is that one's mirror image.
    let mx = |x: f32| if rtl { w as f32 - x } else { x };
    // `at=X,Y`: where the pointer rests (CSS pixels), the right page by default.
    let (x0, y0) = args
        .iter()
        .find_map(|a| a.strip_prefix("at=").and_then(|v| v.split_once(',')))
        .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))
        .unwrap_or((900.0, 480.0));
    if mode == "peek" {
        stage.pointer_move(mx(600.0), 400.0, t);
    } else if !closed {
        stage.pointer_move(mx(x0), y0, t);
    }
    run(&mut stage, &mut t, 2.0);
    match mode {
        "opening" => {
            stage.set_open(true);
            run(&mut stage, &mut t, at);
        }
        "closing" => {
            stage.set_open(false);
            run(&mut stage, &mut t, at);
        }
        "shelf-open" => {
            stage.set_open(true);
            run(&mut stage, &mut t, args.get(3).and_then(|a| a.parse().ok()).unwrap_or(3.0));
        }
        "shelf" => {
            if at > 0.0 {
                stage.step(1, false);
                run(&mut stage, &mut t, at);
            }
        }
        "jump" => {
            // Forty leaves on at once, drawn that far into it.
            stage.go_to(stage.opened() + 40);
            run(&mut stage, &mut t, at);
        }
        "spin" => {
            // A sideways fling across the closed book, drawn `seconds` after letting go.
            let (sx, sy) = (560.0, 420.0);
            stage.pointer_down(mx(sx), sy, t, false);
            for k in 1..=12 {
                t += 0.016;
                stage.pointer_move(mx(sx + 22.0 * k as f32), sy, t);
                stage.advance(t);
            }
            stage.pointer_up(t, false);
            run(&mut stage, &mut t, at);
        }
        "drag" | "release" => {
            stage.pointer_down(mx(x0), y0, t, false);
            let steps = ((if mode == "release" { 0.3 } else { at }) / 0.016).round() as usize;
            for k in 1..=steps {
                t += 0.016;
                stage.pointer_move(mx(x0 - 12.0 * k as f32), y0, t);
                stage.advance(t);
            }
            if mode == "release" {
                stage.pointer_up(t, false);
                run(&mut stage, &mut t, at);
            }
        }
        "turn" => {
            stage.flip(1);
            run(&mut stage, &mut t, at);
        }
        _ => {}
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
    // Composite the premultiplied canvas over the page's background, as a browser does.
    let bg: [u8; 3] = if dark { [0x19, 0x17, 0x15] } else { [0xe8, 0xe7, 0xe0] };
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let i = (y * row + x * 4) as usize;
            let a = f32::from(data[i + 3]) / 255.0;
            for c in 0..3 {
                px.push((f32::from(data[i + c]) + f32::from(bg[c]) * (1.0 - a)).round().min(255.0) as u8);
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
