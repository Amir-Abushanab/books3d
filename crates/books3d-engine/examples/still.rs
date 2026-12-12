//! Renders the open book to a PNG without a window:
//!
//! ```sh
//! cargo run -p books3d-engine --example still -- out.png [rest|drag|release|turn|jump|closed|opening|closing|peek|spin|shelf|shelf-open] [seconds] [dark] [page=N] [at=X,Y] [zine] [rtl] [scene=stack|crate|spiral|babel] [mixed] [books=N] [select=N] [steps=N] [hover=X,Y] [size=WxH]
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
//! hand among them), drawn mirrored. `mixed`: Book Studio's 31 books of every shape and binding on the
//! shelf; `books=N`: a shelf of so many books; `select=N`: the book in hand; `steps=N`: so many steps along it; `hover=X,Y`: the pointer
//! there. 1200 × 800 (`size=WxH`), composited over the page background.

use books3d_engine::{Design, Stage};
use books3d_sim::Params;

/// Book Studio's shelf: each book's thickness, leaves, page shape (its width over its height, 0 the
/// reference's), binding, and whether it is bound along its top.
const MIXED: [(f32, usize, f32, u8, bool); 31] = [
    (2.4, 110, 0.0, 0, false),
    (2.0, 90, 0.0, 0, false),
    (3.3, 150, 0.0, 0, false),
    (2.9, 120, 0.0, 0, false),
    (2.2, 80, 0.0, 0, false),
    (3.55, 160, 0.0, 0, false),
    (3.4, 150, 0.0, 0, false),
    (2.5, 100, 0.0, 0, false),
    (3.1, 140, 0.0, 0, false),
    (2.3, 96, 0.0, 0, false),
    (3.0, 160, 0.0, 0, false),
    (2.2, 90, 1.35, 0, false),
    (1.9, 70, 1.0, 0, false),
    (2.6, 120, 0.5, 0, false),
    (1.2, 40, 1.0 / 1.4, 4, true),
    (3.6, 10, 1.0, 5, false),
    (2.4, 90, 0.0, 0, false),
    (1.4, 70, 0.8, 4, false),
    (1.0, 50, 0.0, 3, false),
    (1.6, 110, 0.0, 1, false),
    (1.3, 90, 0.0, 1, false),
    (1.95, 70, 0.0, 0, false),
    (3.0, 130, 0.0, 0, false),
    (2.3, 90, 0.0, 0, false),
    (2.7, 110, 0.0, 0, false),
    (3.2, 140, 0.0, 0, false),
    (1.92, 84, 0.0, 0, false),
    (3.5, 160, 0.0, 0, false),
    (2.6, 104, 0.0, 0, false),
    (2.1, 88, 0.0, 0, false),
    (2.2, 92, 0.0, 0, false),
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "still.png".into());
    let mode = args.get(2).map_or("rest", String::as_str);
    let at: f64 = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(0.3);
    let dark = args.iter().any(|a| a == "dark");
    // `size=WxH`: the picture's size (1200 × 800 by default).
    let (w, h): (u32, u32) = args
        .iter()
        .find_map(|a| a.strip_prefix("size=").and_then(|v| v.split_once('x')))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or((1200, 800));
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
        // `books=N`: so many books on it (21 by default).
        let count = num("books=").map_or(21, |n| n as usize);
        let mut designs: Vec<Design> = (0..count)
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
        // `mixed`: Book Studio's shelf of 31 instead, its shapes and bindings (thickness, leaves, the
        // page's width over its height, the binding, bound along the top).
        if args.iter().any(|a| a == "mixed") {
            let top = {
                let mut d = books3d_engine::DETAILS;
                d[8] = 1.0;
                d
            };
            designs = MIXED
                .iter()
                .enumerate()
                .map(|(i, &(thickness, leaves, aspect, binding, bound_top))| {
                    let d = Design {
                        cover: hex(covers[(i * 4) % covers.len()]),
                        thickness,
                        leaves,
                        binding,
                        dark,
                        open: false,
                        page: 6.min(leaves - 1),
                        ..Design::default()
                    };
                    let d = if bound_top { Design { details: top, ..d } } else { d };
                    if aspect > 0.0 {
                        d.with_aspect(aspect)
                    } else {
                        d
                    }
                })
                .collect();
            for part in books3d_engine::Part::DRAWN {
                pollster::block_on(books3d_engine::load(part)).expect("part");
            }
        }
        // `select=N`: the book in hand to start with (the eleventh by default).
        let select = num("select=").map_or(10, |n| n as usize);
        // `scene=stack|crate|spiral|babel`: one of the row's scenes.
        let scene = match args.iter().find_map(|a| a.strip_prefix("scene=")) {
            Some("stack") => books3d_engine::Part::Stack,
            Some("crate") => books3d_engine::Part::Bin,
            Some("spiral") => books3d_engine::Part::Spiral,
            Some("babel") => books3d_engine::Part::Babel,
            _ => books3d_engine::Part::Shelf,
        };
        pollster::block_on(Stage::new_shelf(&device, &queue, format, designs, Params::default(), select, scene)).expect("shelf")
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
            // `steps=N`: that many steps along it (back, negative), one every 0.16 s, the last
            // `seconds` before the picture; `hover=X,Y`: the pointer there for the last half second.
            let steps = num("steps=").map_or(1, |n| n as i32);
            if at > 0.0 {
                for k in 0..steps.abs() {
                    stage.step(steps.signum(), false);
                    run(&mut stage, &mut t, if k + 1 == steps.abs() { at } else { 0.16 });
                }
            }
            if let Some((x, y)) = args.iter().find_map(|a| a.strip_prefix("hover=").and_then(|v| v.split_once(','))) {
                stage.pointer_move(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0), t);
                run(&mut stage, &mut t, 0.5);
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
