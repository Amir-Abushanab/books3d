use super::*;

/// A book stepped by a fixed frame rate, with its own clock.
struct Run {
    book: Book,
    now: f64,
    hz: f32,
}

impl Run {
    fn new(leaves: usize, split: usize, hz: f32) -> Self {
        let mut r = Self { book: Book::new(leaves, split, 0.8, Params::default()), now: 1000.0, hz };
        r.frames(2);
        r
    }

    fn frame(&mut self) {
        self.now += 1000.0 / f64::from(self.hz);
        self.book.step(1.0 / self.hz, self.now);
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame();
        }
    }

    fn seconds(&mut self, s: f32) {
        self.frames((s * self.hz).round() as usize);
    }

    fn leaf(&self, leaf: usize) -> &LiveLeaf {
        self.book.live().iter().find(|l| l.leaf == leaf).expect("leaf is live")
    }

    /// Runs until the book stops moving; returns the seconds it took.
    fn settle(&mut self, max: f32) -> f32 {
        let mut t = 0.0;
        while self.book.moving() && t < max {
            self.frame();
            t += 1.0 / self.hz;
        }
        t
    }
}

fn length(nodes: &[Vec2]) -> f32 {
    nodes.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

#[test]
fn integrate_keeps_the_length() {
    let mut out = [Vec2::ZERO; NODES];
    for (amp, offset) in [(0.0, 0.0), (1.0, 0.0), (1.0, 0.3), (-0.6, -0.4), (0.4, 1.2)] {
        let c = Curve::new(3.58, 4.0, 0.089, 1.99, 0.0, Thin { head: 0.38, turn_start: 0.015, turn_end: 0.13 }, amp);
        integrate(|u| c.theta(u), PAGE_WIDTH, offset, &mut out);
        let l = length(&out);
        assert!((l - PAGE_WIDTH).abs() < PAGE_WIDTH * 0.01, "amp {amp} offset {offset}: length {l}");
        // Equal spacing.
        let seg = PAGE_WIDTH / (NODES - 1) as f32;
        for w in out.windows(2) {
            assert!(((w[1] - w[0]).length() - seg).abs() < seg * 0.05);
        }
    }
}

#[test]
fn a_flat_curve_is_a_straight_offset_line() {
    let mut out = [Vec2::ZERO; NODES];
    let c = Curve::new(3.58, 4.0, 0.089, 1.99, 0.0, Thin { head: 0.38, turn_start: 0.015, turn_end: 0.13 }, 0.0);
    integrate(|u| c.theta(u), PAGE_WIDTH, 0.25, &mut out);
    for (k, p) in out.iter().enumerate() {
        assert!((p.y - 0.25).abs() < 1e-5);
        assert!((p.x - PAGE_WIDTH * k as f32 / (NODES - 1) as f32).abs() < 1e-3);
    }
}

#[test]
fn the_pose_is_pure() {
    // Stepping with no time passing poses the same chain again.
    let mut r = Run::new(40, 10, 60.0);
    r.seconds(1.0);
    let before: Vec<_> = r.book.live().iter().map(|l| l.nodes).collect();
    let now = r.now;
    r.book.step(0.0, now);
    r.book.step(0.0, now);
    let after: Vec<_> = r.book.live().iter().map(|l| l.nodes).collect();
    assert_eq!(before, after);
}

#[test]
fn at_rest_leaves_lie_on_their_sides() {
    let r = Run::new(40, 10, 60.0);
    let pushed = r.book.pushed();
    assert!((pushed - 10.0 / 39.0).abs() < 1e-3);
    for l in r.book.live() {
        let expect = if l.leaf < 10 { PI } else { 0.0 };
        assert_eq!(l.angle, expect);
        // The end of each leaf points the frame's way back to flat: right leaves end near −yaw, left
        // ones near π − yaw (the frame's own turn puts both flat).
        let end = l.nodes[NODES - 1] - l.nodes[NODES - 2];
        let world = end.y.atan2(end.x) + r.book.frame_yaw();
        let flat = if l.leaf < 10 { PI } else { 0.0 };
        assert!((world - flat).abs() < 0.25, "leaf {} ends at {world}", l.leaf);
    }
}

#[test]
fn a_flip_turns_one_leaf_in_about_a_second_without_bouncing() {
    let mut r = Run::new(40, 10, 60.0);
    assert!(r.book.flip(1));
    let mut peak = 0.0f32;
    let mut prev = 0.0f32;
    let mut t = 0.0;
    let mut landed = None;
    while t < 3.0 {
        r.frame();
        t += 1.0 / 60.0;
        let a = r.leaf(10).angle;
        assert!(a + 1e-6 >= prev, "the leaf swung back at {t}: {a} < {prev}");
        prev = a;
        peak = peak.max(a);
        // Past 0.9π the shape is fully turned: the rest is a slow, invisible crawl.
        if landed.is_none() && a >= 0.9 * PI {
            landed = Some(t);
        }
    }
    assert_eq!(r.book.split(), 11);
    assert!(peak <= PI);
    let landed = landed.expect("the leaf lands");
    assert!((0.4..1.4).contains(&landed), "landed after {landed} s");
}

#[test]
fn the_turn_takes_the_same_time_at_any_frame_rate() {
    let mut times = Vec::new();
    for hz in [30.0, 60.0, 144.0] {
        let mut r = Run::new(40, 10, hz);
        r.book.flip(1);
        let mut t = 0.0;
        while r.leaf(10).angle < 0.9 * PI && t < 3.0 {
            r.frame();
            t += 1.0 / hz;
        }
        times.push(t);
    }
    // 30 Hz runs 60 Hz substeps; faster displays integrate a little more finely.
    assert!((times[0] - times[1]).abs() < 0.04, "{times:?}");
    assert!((times[2] - times[1]).abs() < 0.15, "{times:?}");
}

#[test]
fn a_leaf_never_passes_the_one_above() {
    let mut r = Run::new(40, 10, 60.0);
    r.book.flip(1);
    r.frames(3);
    r.book.flip(1);
    r.frames(2);
    r.book.flip(1);
    for _ in 0..240 {
        r.frame();
        let live = r.book.live();
        for w in live.windows(2) {
            assert!(w[1].angle <= w[0].angle + 1e-5, "leaf {} at {} passed leaf {} at {}", w[1].leaf, w[1].angle, w[0].leaf, w[0].angle);
        }
    }
    r.settle(12.0);
    assert_eq!(r.book.split(), 13);
}

#[test]
fn the_window_follows_the_reading_position() {
    let mut r = Run::new(40, 0, 60.0);
    for _ in 0..12 {
        r.book.flip(1);
        r.settle(12.0);
    }
    assert_eq!(r.book.split(), 12);
    let live: Vec<_> = r.book.live().iter().map(|l| l.leaf).collect();
    assert_eq!(live, (10..16).collect::<Vec<_>>());
    assert_eq!((r.book.block(0).lo, r.book.block(0).hi), (0, 10));
    assert_eq!((r.book.block(1).lo, r.book.block(1).hi), (16, 40));
    for l in r.book.live() {
        assert!((l.angle - if l.leaf < 12 { PI } else { 0.0 }).abs() < 0.06);
    }
    // Back again: the window keeps more leaves ahead.
    for _ in 0..4 {
        r.book.flip(-1);
        r.settle(12.0);
    }
    assert_eq!(r.book.split(), 8);
    let live: Vec<_> = r.book.live().iter().map(|l| l.leaf).collect();
    assert_eq!(live, (5..11).collect::<Vec<_>>());
}

/// A drag on the right page from `x0` by `dx` pixels over `ms`, then release.
fn drag(r: &mut Run, dx: f32, ms: f32) {
    let hit = Hit { left: false, u: 0.8, v: 0.5, edge: None };
    let x0 = 900.0;
    assert!(r.book.pointer_down(x0, 480.0, Some(hit), r.now));
    let frames = (ms / 1000.0 * r.hz).max(1.0) as usize;
    for k in 1..=frames {
        let x = x0 + dx * k as f32 / frames as f32;
        r.book.pointer_move(x, 480.0, hit, 1200.0, r.now);
        r.frame();
    }
    r.book.pointer_up(r.now, false);
}

#[test]
fn a_short_drag_toward_the_turn_commits_it_and_drops_the_speed() {
    let mut r = Run::new(40, 10, 60.0);
    drag(&mut r, -12.0, 200.0);
    let l = r.leaf(10);
    assert_eq!(l.omega, 0.0, "release discards the velocity");
    assert_eq!(l.snap, Some(PI));
    r.settle(12.0);
    assert_eq!(r.book.split(), 11);
    assert!(PI - r.leaf(10).angle < 0.06);
}

#[test]
fn a_drag_that_ends_back_where_it_started_falls_back() {
    let mut r = Run::new(40, 10, 60.0);
    let hit = Hit { left: false, u: 0.8, v: 0.5, edge: None };
    // Out 360 px, then back to 3 px short of the start: under 5 px net, so it falls back.
    assert!(r.book.pointer_down(900.0, 480.0, Some(hit), r.now));
    for k in 1..=30 {
        r.book.pointer_move(900.0 - 12.0 * k as f32, 480.0, hit, 1200.0, r.now);
        r.frame();
    }
    assert!(r.leaf(10).angle > 1.0);
    for k in 1..=30 {
        r.book.pointer_move(540.0 + 11.9 * k as f32, 480.0, hit, 1200.0, r.now);
        r.frame();
    }
    r.book.pointer_up(r.now, false);
    r.settle(12.0);
    assert_eq!(r.book.split(), 10);
    assert!(r.leaf(10).angle < 0.06);
    // Dragged the wrong way (to the right on a right-hand leaf): it stays.
    r.now += 300.0;
    drag(&mut r, 40.0, 200.0);
    r.settle(12.0);
    assert_eq!(r.book.split(), 10);
}

#[test]
fn dragging_follows_the_pointer_mapping() {
    let mut r = Run::new(40, 10, 60.0);
    let hit = Hit { left: false, u: 0.9, v: 0.5, edge: None };
    assert!(r.book.pointer_down(900.0, 480.0, Some(hit), r.now));
    // 73% of the width is a half turn.
    r.book.pointer_move(900.0 - 0.73 * 1200.0 * 0.5, 480.0, hit, 1200.0, r.now);
    r.seconds(1.0);
    let a = r.leaf(10).angle;
    let f = 0.08 * (1.0 - (-0.73f32 * 600.0 / 12.0).exp()) + 0.92 * 0.5;
    assert!((a - PI * f).abs() < 1e-3, "{a} vs {}", PI * f);
    r.book.pointer_up(r.now, false);
}

#[test]
fn a_click_turns_toward_its_half() {
    let mut r = Run::new(40, 10, 60.0);
    let right = Hit { left: false, u: 0.5, v: 0.5, edge: None };
    assert!(r.book.pointer_down(900.0, 480.0, Some(right), r.now));
    r.frame();
    r.book.pointer_up(r.now, false);
    r.settle(12.0);
    assert_eq!(r.book.split(), 11);
    r.now += 100.0;
    let left = Hit { left: true, u: 0.5, v: 0.5, edge: None };
    assert!(r.book.pointer_down(300.0, 480.0, Some(left), r.now));
    r.frame();
    r.book.pointer_up(r.now, false);
    r.settle(12.0);
    assert_eq!(r.book.split(), 10);
    assert!(r.leaf(10).angle < 0.06);
}

#[test]
fn a_press_brakes_a_flying_leaf() {
    let flight = |press: bool| {
        let mut r = Run::new(40, 10, 60.0);
        r.book.flip(1);
        r.seconds(0.3);
        let a = r.leaf(10).angle;
        assert!(a > 0.25 && a < PI - 0.25, "{a}");
        if press {
            assert!(r.book.pointer_down(300.0, 480.0, Some(Hit { left: true, u: 0.5, v: 0.5, edge: None }), r.now));
        }
        r.seconds(0.15);
        (r.leaf(10).angle - a, r)
    };
    let (free, _) = flight(false);
    let (braked, mut r) = flight(true);
    assert!(braked < free * 0.8, "braked {braked} vs free {free}");
    // Moving the pointer takes the flying leaf (it heads to the pressed side).
    let hit = Hit { left: true, u: 0.5, v: 0.5, edge: None };
    r.book.pointer_move(290.0, 480.0, hit, 1200.0, r.now);
    r.frame();
    assert!(r.leaf(10).dragging);
    r.book.pointer_up(r.now, false);
    r.settle(12.0);
    assert!(r.book.live().iter().all(|l| l.angle < 0.06 || l.angle > PI - 0.06));
}

#[test]
fn hover_curls_the_top_leaf() {
    let mut r = Run::new(40, 10, 60.0);
    r.book.set_hover(Some(Hover { ndc: Vec2::new(0.5, 0.0), hit: Some(Hit { left: false, u: 0.9, v: 0.5, edge: None }) }));
    r.seconds(1.0);
    let l = r.leaf(10);
    assert!(l.hovered);
    assert!(l.curl_uniforms.amount > 1.0, "{}", l.curl_uniforms.amount);
    assert!(r.book.pushed() > 10.0 / 39.0, "the cursor pushes");
    r.book.set_hover(None);
    r.settle(12.0);
    assert!(!r.book.moving());
    assert_eq!(r.leaf(10).curl_uniforms.amount, 0.0);
}

#[test]
fn blocks_and_boards_hold_the_rest_of_the_book() {
    let r = Run::new(60, 20, 60.0);
    let (left, right) = (r.book.block(0), r.book.block(1));
    let live = r.book.live().len();
    assert_eq!(left.hi - left.lo + right.hi - right.lo + live, 60);
    // Each block's top is above its bottom along the stack (as seen from the side it lies on).
    let n = r.book.leaf_step();
    let thick = |b: &Block| (b.layers[0][0] - b.layers[2][0]).length();
    assert!((thick(right) - (right.hi - right.lo) as f32 * n).abs() < 0.05);
    // The boards sit outside the blocks.
    let c = r.book.cover(1);
    assert!((c.inner[0] - c.outer[0]).length() > BOARD * 0.9);
    let len = length(&c.inner);
    assert!((len - PAGE_WIDTH - BOARD_OVERHANG).abs() < 0.3, "{len}");
}

#[test]
fn reduced_motion_lands_at_once() {
    let mut r = Run::new(40, 10, 60.0);
    r.book.set_instant(true);
    r.book.flip(1);
    r.frames(3);
    assert_eq!(r.leaf(10).angle, PI);
    assert_eq!(r.book.split(), 11);
}

#[test]
fn params_round_trip() {
    let p = Params::default();
    assert_eq!(Params::from_slice(&p.to_array()), p);
    assert_eq!(Params::from_slice(&[]), p);
    let mut a = p.to_array();
    a[1] = f32::NAN;
    assert_eq!(Params::from_slice(&a).damping, p.damping);
}

/// A closed book, stepped by a fixed frame rate.
fn closed(leaves: usize, split: usize, hz: f32) -> Run {
    let mut r = Run::new(leaves, split, hz);
    r.book.set_instant(true);
    r.book.set_open(false);
    r.book.set_instant(false);
    r.frames(2);
    r
}

#[test]
fn the_timeline_takes_its_time_at_any_frame_rate() {
    for hz in [30.0f32, 60.0, 144.0] {
        let mut look = Look::new(false);
        look.open();
        let (mut t, mut pages_from, mut cover_done, mut page_done) = (0.0f32, None, None, None);
        let ms = 1000.0 / hz;
        while page_done.is_none() && t < 3000.0 {
            look.step(ms);
            t += ms;
            if pages_from.is_none() && look.page > 0.0 {
                pages_from = Some(t);
            }
            if cover_done.is_none() && look.cover >= 1.0 {
                cover_done = Some(t);
            }
            if page_done.is_none() && look.page >= 1.0 {
                page_done = Some(t);
            }
        }
        let tol = 2.0 * ms;
        // The boards over 980 ms (t²): halfway at 980·√0.5 ms, where the pages start, for 900 ms.
        let half = 980.0 * 0.5f32.sqrt();
        assert!((cover_done.unwrap() - 980.0).abs() <= tol, "{hz} Hz: boards done at {cover_done:?}");
        assert!((pages_from.unwrap() - half).abs() <= tol, "{hz} Hz: pages from {pages_from:?}");
        assert!((page_done.unwrap() - half - 900.0).abs() <= tol, "{hz} Hz: pages done at {page_done:?}");
        assert!(!look.moving());
    }
}

#[test]
fn a_late_frame_never_skips_the_swing() {
    // A host that slept until a key woke it (or stalled) hands the next frame a long step. The book
    // then moves by what a 50 ms frame moves it at most, opening and closing, from rest and part way:
    // the boards' swing and the pages' reveal are never skipped (an idle book opened used to show
    // its boards already open on the first frame, the whole swing gone).
    for late in [0.4f32, 2.5, 600.0] {
        for (open, warm) in [(true, 0), (true, 20), (false, 0), (false, 8)] {
            let mut r = Run::new(40, 6, 60.0);
            if open {
                r.book.set_open(false);
            }
            r.settle(5.0);
            r.book.set_open(open);
            r.frames(warm);
            let before = (r.book.cover_progress(), r.book.page_progress());
            r.now += f64::from(late) * 1000.0;
            r.book.step(late, r.now);
            let moved = ((r.book.cover_progress() - before.0).abs(), (r.book.page_progress() - before.1).abs());
            // Opening, the boards' t² over 980 ms: 50 ms from rest is 0.003 of the swing, and a third
            // of a second in 0.04. Closing, 1 − (1 − t)³ with its 34 ms cap: a tenth from open.
            let most = if !open {
                0.11
            } else if warm == 0 {
                0.003
            } else {
                0.05
            };
            assert!(moved.0 <= most && moved.1 <= 0.12, "late {late} s, open {open}, after {warm} frames: moved {moved:?}");
            // And it goes on from there at the frames' own pace, to the end.
            let mut prev = r.book.cover_progress();
            for _ in 0..240 {
                r.frame();
                let c = r.book.cover_progress();
                assert!((c - prev).abs() < 0.06, "late {late} s, open {open}: the boards jumped {} in a frame", c - prev);
                prev = c;
            }
            assert_eq!(prev, if open { 1.0 } else { 0.0 });
        }
    }
}

#[test]
fn the_reveal_and_the_boards_ease_as_specified() {
    // The boards start slow (t²); the pages start slower still and settle without passing 1.
    let mut look = Look::new(false);
    look.open();
    look.step(490.0);
    assert!((look.cover - 0.25).abs() < 1e-3, "{}", look.cover);
    let mut prev = 0.0;
    for _ in 0..200 {
        look.step(10.0);
        assert!(look.page >= prev && look.page <= 1.0);
        prev = look.page;
    }
    // Closing eases out (fast first), both at once, and a slow frame only counts 34 ms.
    look.close();
    look.step(500.0);
    let one = 1.0 - (1.0 - 34.0 / 980.0f32).powi(3);
    assert!((1.0 - look.cover - one).abs() < 1e-3, "{}", look.cover);
    assert!(look.page < 1.0);
}

#[test]
fn the_hinge_swings_by_its_chain_gain() {
    let alpha = 28f32.to_radians();
    let total: f32 = bone_angles(alpha).iter().sum();
    assert!((total - alpha * CHAIN_GAIN).abs() < 1e-5);
    // Closed, a board is flat; swung, its rigid part points along the total and keeps its length.
    let flat = Cover::hinged(1.0, 0.0, true, PAGE_WIDTH);
    assert!(flat.inner.iter().all(|p| (p.y - (1.0 - 0.5 * BOARD)).abs() < 1e-5));
    for (alpha, up) in [(28f32.to_radians(), true), (56f32.to_radians(), true), (40f32.to_radians(), false)] {
        let c = Cover::hinged(1.0, alpha, up, PAGE_WIDTH);
        let mid = |i: usize| 0.5 * (c.inner[i] + c.outer[i]);
        let d = mid(COVER_NODES - 1) - mid(COVER_NODES - 2);
        let expect = if up { alpha * CHAIN_GAIN } else { -alpha * CHAIN_GAIN };
        let got = d.y.atan2(d.x);
        let diff = (got - expect).rem_euclid(2.0 * PI);
        assert!(diff.min(2.0 * PI - diff) < 1e-3, "{got} vs {expect}");
        let len: f32 = (1..COVER_NODES).map(|i| (mid(i) - mid(i - 1)).length()).sum();
        assert!((len - PAGE_WIDTH).abs() < 1e-3, "{len}");
    }
}

#[test]
fn the_block_spring_never_overshoots_and_caps_its_step() {
    for hz in [30.0f32, 60.0, 144.0] {
        let (dt, fdt) = (1.0 / hz, 60.0 / hz);
        let target = BlockSpring::target(28f32.to_radians(), 0.0);
        assert!((target - 0.95 * CHAIN_GAIN * 28f32.to_radians() * 0.7).abs() < 1e-5);
        let mut s = BlockSpring::default();
        s.step(0.0, 0.0, dt, fdt);
        let mut prev = s.yaw;
        let mut reached = None;
        for i in 0..(4.0 * hz) as usize {
            s.step(target, 0.0, dt, fdt);
            assert!(s.yaw <= target + 1e-6 && s.yaw >= prev - 1e-6, "{hz} Hz: {} after {prev}", s.yaw);
            assert!(s.yaw - prev <= 15f32.to_radians() * fdt + 1e-5);
            prev = s.yaw;
            if reached.is_none() && s.settled(target) {
                reached = Some(i as f32 / hz);
            }
        }
        // Closed, it engages over about 22 frames, then tracks.
        let t = reached.expect("the spring reaches its target");
        assert!(t < 0.8, "{hz} Hz: {t} s");
    }
}

#[test]
fn a_closed_book_rests_and_draws_nothing() {
    let mut r = closed(120, 1, 60.0);
    r.frames(3);
    assert!(!r.book.moving());
    assert!(!r.book.leaves_shown());
    assert_eq!(r.book.blocks_mode(), Blocks::Halves);
    assert!(!r.book.flip(1), "a closed book doesn't turn");
    // Both boards lie flat either side of the block.
    let half = r.book.stack_half();
    for (side, z) in [(0usize, half), (1, -half)] {
        let c = r.book.cover(side);
        assert!(c.inner.iter().all(|p| (p.y - z).abs() - BOARD_GAP < 1e-3), "side {side}");
    }
}

#[test]
fn the_peek_lifts_the_front_board_and_the_front_half_follows() {
    let mut r = closed(120, 1, 60.0);
    r.book.set_peek(true);
    r.seconds(1.5);
    let peek = r.book.board_angles()[0];
    assert!((peek - 5f32.to_radians()).abs() < 2e-3, "{}", peek.to_degrees());
    // Held there, it comes to rest: no frames while the pointer just sits on the book.
    r.settle(5.0);
    assert!(!r.book.moving());
    let follow = BlockSpring::target(5f32.to_radians(), 0.0);
    assert!((r.book.fans[0].yaw - follow).abs() < 2e-3);
    assert!(r.book.fans[1].yaw.abs() < 1e-6);
    r.book.set_peek(false);
    r.settle(5.0);
    assert!(!r.book.moving());
    assert_eq!(r.book.board_angles()[0], 0.0);
}

#[test]
fn a_closed_book_opens_then_closes() {
    let mut r = closed(120, 1, 60.0);
    r.book.set_open(true);
    let mut shown_at = None;
    let mut t = 0.0;
    while t < 4.0 {
        r.frame();
        t += 1.0 / 60.0;
        if shown_at.is_none() && r.book.leaves_shown() {
            shown_at = Some(t);
            assert!(r.book.page_progress() >= 0.25);
            // Revealed flat on their sides.
            for l in r.book.live() {
                assert_eq!(l.angle, if l.leaf < 1 { PI } else { 0.0 });
            }
        }
        if !r.book.moving() {
            break;
        }
    }
    assert!(shown_at.is_some_and(|s| s > 0.69 && s < 1.6), "{shown_at:?}");
    assert!(t < 2.5, "still moving after {t} s");
    assert_eq!(r.book.blocks_mode(), Blocks::Live);
    // The front board lies over on the left: 2·28° at the root (188° in all), less the reading.
    let n = r.book.pushed();
    assert!((r.book.board_angles()[0] - 28f32.to_radians() * (2.0 - 2.0 * n)).abs() < 1e-4);
    assert!(r.book.flip(1));
    r.settle(5.0);
    assert_eq!(r.book.split(), 2);
    r.book.set_open(false);
    r.settle(5.0);
    assert!(!r.book.moving());
    assert_eq!(r.book.cover_progress(), 0.0);
    assert_eq!(r.book.blocks_mode(), Blocks::Halves);
    assert_eq!(r.book.split(), 2, "closing keeps the place");
    assert!(r.book.board_angles().iter().all(|a| *a == 0.0));
}

#[test]
fn opening_well_in_shows_the_endpapers_then_riffles_to_the_place_at_any_frame_rate() {
    for hz in [30.0f32, 60.0, 144.0] {
        let mut r = closed(40, 4, hz);
        r.book.set_open(true);
        // The endpapers first: nothing on the left, heading for the place.
        assert_eq!((r.book.split(), r.book.heading()), (0, 4));
        let dt = 1.0 / hz;
        let (mut t, mut began, mut landed) = (0.0f32, None, None);
        let (mut last_split, mut last_progress, mut last_boards) = (0.0f32, 0.0f32, r.book.board_angles());
        let mut fastest = 0.0f32;
        while t < 4.0 {
            r.frame();
            t += dt;
            match r.book.chunk() {
                Some(c) => {
                    if began.is_none() {
                        began = Some(t);
                        // As the pages start to open, once the boards are halfway (980 ms, t²).
                        assert!(r.book.cover_progress() >= 0.5 && r.book.page_progress() > 0.0);
                        assert!(r.book.page_progress() < 0.05, "{hz} Hz: began at page progress {}", r.book.page_progress());
                        // (It starts at 3%, where its pose still lies flat.)
                        last_progress = c.progress;
                    }
                    assert_eq!((c.lo, c.hi, c.forward), (0, 4, true));
                    // Drawn while the live leaves are still hidden, as a block of its own.
                    assert_eq!(r.book.block(2).hi - r.book.block(2).lo, 4);
                    assert!(r.book.block(0).hi == 0 && r.book.block(1).lo >= 4);
                    assert!(c.progress >= last_progress);
                    // (It lands from 90%, where its pose has already arrived.)
                    if c.progress < 1.0 {
                        fastest = fastest.max((c.progress - last_progress) / dt);
                    }
                    last_progress = c.progress;
                }
                None if began.is_none() => assert_eq!(r.book.split(), 0, "{hz} Hz: the endpapers until the pages open"),
                None => {}
            }
            // The reading position only goes forward, a fraction of a leaf at a time, and the boards
            // follow it without a jump.
            let s = r.book.split_f();
            assert!(s >= last_split - 1e-6 && s - last_split <= 4.0 * 2.5 * dt.max(1.0 / 60.0), "{hz} Hz: {last_split} to {s}");
            last_split = s;
            let boards = r.book.board_angles();
            for (a, b) in boards.iter().zip(last_boards) {
                assert!((a - b).abs() < 0.35 * dt.max(1.0 / 60.0) * 60.0, "{hz} Hz: a board jumped {} to {}", b, a);
            }
            last_boards = boards;
            if landed.is_none() && r.book.split() == 4 {
                landed = Some(t);
            }
            if landed.is_some() && !r.book.moving() {
                break;
            }
        }
        let (began, landed) = (began.expect("the leaves turn over together"), landed.expect("it lands"));
        // Begun about 693 ms in (the boards half way), landed 120 ms + 700 + 45·log2(4) ms later.
        assert!((began - 0.693).abs() <= 2.0 * dt, "{hz} Hz: began at {began} s");
        let expect = began + (120.0 + duration_ms(4)) / 1000.0;
        assert!((landed - expect).abs() <= 1.5 * dt, "{hz} Hz: landed at {landed} s, not {expect}");
        assert!(fastest < 2.0, "{hz} Hz: the bunch went {fastest} of a half turn a second");
        assert!(!r.book.moving() && r.book.chunk().is_none());
        assert_eq!(r.book.split(), 4);
        for l in r.book.live() {
            assert!(l.visible() && (l.angle - if l.leaf < 4 { PI } else { 0.0 }).abs() < 1e-6);
        }
    }
}

#[test]
fn opening_near_the_front_or_shutting_early_keeps_the_place() {
    // Three leaves in or fewer: no riffle, it opens where it is.
    let mut r = closed(40, 3, 60.0);
    r.book.set_open(true);
    assert_eq!(r.book.split(), 3);
    r.settle(5.0);
    assert_eq!(r.book.split(), 3);
    // Shut while the endpapers still show: back at its place, nothing turning.
    let mut r = closed(40, 12, 60.0);
    r.book.set_open(true);
    r.seconds(0.4);
    assert_eq!(r.book.split(), 0);
    r.book.set_open(false);
    assert_eq!((r.book.split(), r.book.heading()), (12, 12));
    r.settle(5.0);
    assert!(r.book.chunk().is_none() && !r.book.moving());
    assert_eq!(r.book.split(), 12);
    // Opened again, it riffles there; a jump asked for meanwhile goes where it says instead.
    r.book.set_open(true);
    r.seconds(0.3);
    assert!(r.book.go_to(20));
    r.settle(5.0);
    assert_eq!(r.book.split(), 20);
}

#[test]
fn reopening_mid_book_shares_the_swing_between_the_boards() {
    let mut r = closed(120, 60, 60.0);
    r.book.set_open(true);
    r.settle(5.0);
    let [front, back] = r.book.board_angles();
    // Each board takes about half the 56° root swing; the page frame has turned half of half a turn,
    // with the back one.
    assert!((front + back - 56f32.to_radians()).abs() < 0.03, "{} {}", front.to_degrees(), back.to_degrees());
    assert!((back - 28f32.to_radians()).abs() < 0.03);
    assert!((r.book.frame_yaw() - PI * back / 56f32.to_radians()).abs() < 1e-3);
}

/// A sideways mouse fling across the closed book: `px` pixels over `ms`, sampled at `hz`.
fn fling(spin: &mut Spin, px: f32, ms: f64, hz: f32, now: &mut f64) {
    spin.press(500.0, 400.0, *now, false);
    let frames = (ms / 1000.0 * f64::from(hz)).round() as usize;
    for k in 1..=frames {
        *now += 1000.0 / f64::from(hz);
        spin.drag(500.0 + px * k as f32 / frames as f32, 400.0, *now);
        spin.step(1.0 / hz, 60.0 / hz, *now);
    }
    spin.release(*now);
}

#[test]
fn a_flung_book_carries_on_and_slows_the_same_at_any_frame_rate() {
    let mut travel = Vec::new();
    for hz in [30.0f32, 60.0, 144.0] {
        let mut s = Spin::default();
        let mut now = 1000.0;
        fling(&mut s, 120.0, 100.0, hz, &mut now);
        let at_release = s.yaw;
        // The drag itself: 120 px at three quarters of 0.01125 rad/px.
        assert!((at_release - 120.0 * 0.011_25 * 0.75).abs() < 1e-4);
        let mut t = 0.0;
        while s.step(1.0 / hz, 60.0 / hz, now) && t < 10.0 {
            now += 1000.0 / f64::from(hz);
            t += 1.0 / hz;
        }
        travel.push(s.yaw - at_release);
        assert!(s.flaps() == [0.0, 0.0]);
    }
    // 1200 px/s at 0.0084 rad/px is 0.17 rad a frame, decaying 5% a frame: about 3.4 rad in all.
    assert!((travel[1] - 3.37).abs() < 0.2, "{travel:?}");
    assert!((travel[0] - travel[1]).abs() < travel[1] * 0.05 && (travel[2] - travel[1]).abs() < travel[1] * 0.05, "{travel:?}");
}

#[test]
fn the_fling_is_capped_and_a_stopped_pointer_drops_it() {
    let mut s = Spin::default();
    let mut now = 1000.0;
    fling(&mut s, 3000.0, 50.0, 60.0, &mut now);
    let before = s.yaw;
    s.step(1.0 / 60.0, 1.0, now);
    assert!((s.yaw - before - 0.42).abs() < 1e-4, "{}", s.yaw - before);
    // Held still for 100 ms before letting go: no fling.
    let mut s = Spin::default();
    s.press(500.0, 400.0, now, false);
    s.drag(600.0, 400.0, now + 16.0);
    s.release(now + 116.0);
    let before = s.yaw;
    s.step(1.0 / 60.0, 1.0, now + 132.0);
    assert_eq!(s.yaw, before);
}

#[test]
fn the_boards_flap_one_way_with_the_spin_and_close_after() {
    for (px, front) in [(240.0f32, true), (-240.0, false)] {
        let mut s = Spin::default();
        let mut now = 1000.0;
        s.press(500.0, 400.0, now, false);
        let mut peak = [0.0f32; 2];
        for k in 1..=30 {
            now += 1000.0 / 60.0;
            s.drag(500.0 + px * k as f32 / 10.0, 400.0, now);
            s.step(1.0 / 60.0, 1.0, now);
            let f = s.flaps();
            assert!(f[0] >= 0.0 && f[1] >= 0.0 && f[0] <= 80f32.to_radians() && f[1] <= 80f32.to_radians());
            peak = [peak[0].max(f[0]), peak[1].max(f[1])];
        }
        let (open, shut) = if front { (0, 1) } else { (1, 0) };
        assert!(peak[open] > 0.1, "{peak:?}");
        assert_eq!(peak[shut], 0.0, "{peak:?}");
        // The target is capped at 28°; the flap follows without passing it from rest.
        assert!(peak[open] <= 28f32.to_radians() + 1e-4, "{peak:?}");
        // Let go after holding still: no fling, so the flaps close at once.
        s.release(now + 200.0);
        let mut t = 0.0;
        while s.step(1.0 / 60.0, 1.0, now) && t < 5.0 {
            now += 1000.0 / 60.0;
            t += 1.0 / 60.0;
        }
        assert_eq!(s.flaps(), [0.0, 0.0]);
        assert!(t < 1.5, "{t}");
    }
}

#[test]
fn the_flap_step_is_exact_at_any_frame_rate() {
    // A critically damped spring's exact solution: the same value at the same time, whatever the
    // step, rising to its target without passing it.
    let value = |hz: f32| {
        let mut f = spin_flap();
        let n = (0.25 * hz).round() as usize;
        let mut prev = 0.0;
        for _ in 0..n {
            f.0.step(0.3, 1.0 / hz, true);
            assert!(f.0.value >= prev && f.0.value <= 0.3 + 1e-6);
            prev = f.0.value;
        }
        f.0.value
    };
    let v60 = value(60.0);
    assert!((value(30.0) - v60).abs() < 1e-4 && (value(144.0) - v60).abs() < 1e-4, "{v60}");
    assert!((v60 - 0.3 * (1.0 - (1.0 + 10.0) * (-10.0f32).exp())).abs() < 1e-4);
}

/// A flap at rest (the spin's internal type, reached through a test-only wrapper).
fn spin_flap() -> spin::TestFlap {
    spin::TestFlap(Default::default())
}

#[test]
fn a_book_left_upside_down_rights_itself() {
    let mut s = Spin::default();
    let now = 1000.0;
    s.press(500.0, 300.0, now, false);
    // Pitched over by dragging down 400 px (about 194°), then held still and let go.
    s.drag(500.0, 700.0, now + 16.0);
    s.release(now + 300.0);
    assert!(shortest(s.pitch, 0.0).abs() > 0.5 * PI);
    let wait = s.wakes_in(now + 300.0).expect("it will right itself");
    assert!((wait - 2.0).abs() < 1e-6);
    let mut t = now + 300.0;
    while t < now + 300.0 + 2000.0 {
        t += 1000.0 / 60.0;
        s.step(1.0 / 60.0, 1.0, t);
    }
    let pitch = s.pitch;
    while t < now + 300.0 + 7200.0 {
        t += 1000.0 / 60.0;
        s.step(1.0 / 60.0, 1.0, t);
    }
    assert!(shortest(s.pitch, 0.0).abs() < 1e-3, "{} from {pitch}", s.pitch);
    assert_eq!(s.wakes_in(t), None);
    // Tilted less than a quarter turn, a mouse leaves it be.
    let mut s = Spin::default();
    s.press(500.0, 300.0, now, false);
    s.drag(500.0, 400.0, now + 16.0);
    s.release(now + 300.0);
    assert_eq!(s.wakes_in(now + 300.0), None);
}

#[test]
fn chunk_durations_follow_the_count() {
    assert_eq!(duration_ms(1), 700.0);
    assert!((duration_ms(30) - (700.0 + 45.0 * 30f32.log2())).abs() < 1e-3);
    assert_eq!(duration_ms(100_000), 1100.0);
    // Quick through the middle, from 3% to 90%, then 1 on landing.
    assert!((turn_progress(0.0) - 0.03).abs() < 1e-6);
    assert!((turn_progress(0.999_99) - 0.9).abs() < 1e-3);
    assert_eq!(turn_progress(1.0), 1.0);
    let mut prev = 0.0;
    for i in 0..=100 {
        let p = turn_progress(i as f32 / 100.0);
        assert!(p >= prev);
        prev = p;
    }
    assert!(turn_progress(0.55) - turn_progress(0.45) > turn_progress(0.1) - turn_progress(0.0));
}

#[test]
fn a_far_jump_turns_over_as_one_chunk_at_any_frame_rate() {
    let mut landed = Vec::new();
    for hz in [30.0f32, 60.0, 144.0] {
        let mut r = Run::new(120, 10, hz);
        assert!(r.book.go_to(50));
        let mut t = 0.0;
        let mut at = None;
        while t < 3.0 {
            r.frame();
            t += 1.0 / hz;
            if let Some(c) = r.book.chunk() {
                assert_eq!((c.lo, c.hi), (10, 50));
                // Its live leaves are hidden while it turns, the blocks stop short of it.
                for l in r.book.live().iter().filter(|l| c.contains(l.leaf)) {
                    assert!(!l.visible());
                }
                assert!(r.book.block(0).hi <= 10 && r.book.block(1).lo >= 50);
                assert_eq!(r.book.block(2).hi - r.book.block(2).lo, 40);
                assert!(r.book.split_f() >= 10.0 && r.book.split_f() <= 50.0);
            }
            if at.is_none() && r.book.split() == 50 {
                at = Some(t);
            }
            if r.book.chunk().is_none() && at.is_some() && !r.book.moving() {
                break;
            }
        }
        landed.push(at.expect("it lands"));
        assert!(r.book.chunk().is_none());
        assert!(!r.book.moving(), "{hz} Hz: still moving");
        for l in r.book.live() {
            assert!(l.visible() && (l.angle - if l.leaf < 50 { PI } else { 0.0 }).abs() < 1e-6);
        }
    }
    // 120 ms, then 700 + 45·log2(40) ms.
    let expect = (120.0 + duration_ms(40)) / 1000.0;
    for (t, hz) in landed.iter().zip([30.0f32, 60.0, 144.0]) {
        assert!((t - expect).abs() <= 1.5 / hz, "{hz} Hz: landed at {t} s, not {expect}");
    }
}

/// The page the open book shows on one side, and where its fore-edge is: the top live leaf of that
/// side if it is drawn, else the face of the leaves turning together lying there, else the block's.
fn shown_page(b: &Book, left: bool) -> (usize, Vec2) {
    let s = b.split();
    let top = if left { s.wrapping_sub(1) } else { s };
    if let Some(l) = b.live().iter().find(|l| l.leaf == top && l.visible()) {
        return (l.leaf, l.nodes[NODES - 1]);
    }
    if let Some(c) = b.chunk().filter(|c| c.contains(top)) {
        let k = b.block(2);
        return if left { (c.hi - 1, k.layers[2][BLOCK_NODES - 1]) } else { (c.lo, k.layers[0][BLOCK_NODES - 1]) };
    }
    let k = b.block(usize::from(!left));
    (if left { k.hi.wrapping_sub(1) } else { k.lo }, k.layers[0][BLOCK_NODES - 1])
}

#[test]
fn leaves_turning_together_land_without_a_blank_page_or_a_step() {
    // A jump's chunk comes down (forward and back) and a gathered bunch is clicked over: from the
    // frame it lands on, each side shows the page of the place it landed at on every frame (the block
    // used to stop short of the new window's leaves for the three frames they aren't drawn, showing
    // the page under them: blank, or another page's print), and that page's fore-edge never steps
    // (the live leaves used to appear half a leaf off the faces they took over from, in one frame);
    // setting off, the chunk's face doesn't step off the leaf it takes over from either.
    for hz in [30.0f32, 60.0, 144.0] {
        // (`from` 0: a shut book opened at `to`, whose leaves before its place turn over together.)
        for (from, to, gather) in [(4usize, 15usize, false), (15, 4, false), (6, 14, true), (0, 12, false)] {
            let mut r = Run::new(22, from.max(to * usize::from(from == 0)), hz);
            if from == 0 {
                r.book.set_open(false);
            }
            r.settle(5.0);
            let before = [shown_page(&r.book, true).1, shown_page(&r.book, false).1];
            if from == 0 {
                r.book.set_open(true);
                while r.book.chunk().is_none() {
                    r.frame();
                }
            } else if gather {
                hover_edge(&mut r, Some(to - 1));
                r.seconds(0.5);
                let hit = Hit { left: false, u: 0.98, v: 0.5, edge: Some(to - 1) };
                assert!(r.book.pointer_down(1000.0, 400.0, Some(hit), r.now));
                r.frames(2);
                r.book.pointer_up(r.now, false);
                r.book.set_hover(None);
            } else {
                r.book.go_to(to);
                r.frame();
                // Setting off: the side the chunk lifts from shows the same page where it was.
                let side = to < from;
                let (page, at) = shown_page(&r.book, side);
                assert_eq!(page, if side { from - 1 } else { from }, "{hz} Hz {from} to {to}: setting off");
                let step = (at - before[usize::from(!side)]).length();
                assert!(step < 0.03 * 60.0 / hz, "{hz} Hz {from} to {to}: the face stepped {step} setting off");
            }
            let mut landed = false;
            let mut prev: Option<[Vec2; 2]> = None;
            let mut frames = 0;
            while (r.book.moving() || !landed) && frames < 2000 {
                r.frame();
                frames += 1;
                landed |= r.book.split() == to;
                if !landed {
                    continue;
                }
                let now = [shown_page(&r.book, true), shown_page(&r.book, false)];
                assert_eq!((now[0].0, now[1].0), (to - 1, to), "{hz} Hz {from} to {to}: the pages shown after landing");
                if let Some(p) = prev {
                    for side in 0..2 {
                        // Half a leaf moves the fore-edge 0.11 here, and the lift a jump's chunk lands
                        // with 0.36: each goes over a tenth of a second or so (most of it in two frames
                        // at 30 Hz, seven at 144), never in one frame.
                        let step = (now[side].1 - p[side]).length();
                        assert!(step < 0.3 * (30.0 / hz).min(1.0), "{hz} Hz {from} to {to}: side {side} stepped {step} in a frame");
                    }
                }
                prev = Some([now[0].1, now[1].1]);
            }
            assert!(landed && !r.book.moving(), "{hz} Hz {from} to {to}");
            // At rest the leaves are in their own places.
            let mut rest = Run::new(22, to, hz);
            rest.settle(5.0);
            for side in [true, false] {
                let (a, b) = (shown_page(&r.book, side).1, shown_page(&rest.book, side).1);
                assert!((a - b).length() < 5e-3, "{hz} Hz {from} to {to}: rests {a:?}, a book opened there {b:?}");
            }
        }
    }
}

#[test]
fn a_near_jump_turns_leaf_by_leaf() {
    let mut r = Run::new(120, 10, 60.0);
    assert!(r.book.go_to(13));
    assert_eq!(r.book.heading(), 13);
    r.frames(2);
    assert!(r.book.chunk().is_none());
    r.settle(10.0);
    assert_eq!(r.book.split(), 13);
    // A jump asked for while a chunk turns waits for it; the book says where it is heading.
    assert!(r.book.go_to(40));
    r.frames(10);
    assert_eq!(r.book.heading(), 40);
    assert!(r.book.go_to(80));
    assert_eq!(r.book.heading(), 80);
    r.settle(10.0);
    assert_eq!(r.book.split(), 80);
}

/// Hovers the right block's fore-edge over leaf `leaf`.
fn hover_edge(r: &mut Run, leaf: Option<usize>) {
    let hit = Hit { left: false, u: 0.98, v: 0.5, edge: leaf };
    r.book.set_hover(Some(Hover { ndc: Vec2::new(0.8, 0.0), hit: Some(hit) }));
}

#[test]
fn hovering_the_fore_edge_gathers_leaves_and_leaving_lets_them_down() {
    let mut r = Run::new(120, 10, 60.0);
    hover_edge(&mut r, Some(25));
    r.frames(30);
    let c = r.book.chunk().expect("a gathered bunch");
    assert_eq!(c.phase, Phase::Gather);
    assert_eq!((c.lo, c.hi), (10, 26));
    assert!(c.lift > 0.9, "{}", c.lift);
    // Only gathered, it isn't heading anywhere yet.
    assert_eq!(r.book.heading(), 10);
    // Off the edge for more than 90 ms: it drops back, nothing turns.
    hover_edge(&mut r, None);
    r.settle(5.0);
    assert!(r.book.chunk().is_none());
    assert_eq!(r.book.split(), 10);
    // A single leaf under the pointer isn't a bunch.
    hover_edge(&mut r, Some(10));
    r.frames(10);
    assert!(r.book.chunk().is_none());
}

#[test]
fn a_click_while_a_bunch_settles_back_still_turns_the_page() {
    // The pointer crosses the fore-edge on its way onto the page: a bunch lifts and is let down again,
    // and for half a second after it is still settling. A click on the page then used to be lost; it
    // waits for the bunch and turns the page.
    for hz in [30.0f32, 60.0, 144.0] {
        for wait in [0.12f32, 0.25, 0.4] {
            let mut r = Run::new(120, 10, hz);
            hover_edge(&mut r, Some(25));
            r.seconds(0.2);
            assert!(r.book.chunk().is_some());
            let hit = Hit { left: false, u: 0.7, v: 0.8, edge: None };
            r.book.set_hover(Some(Hover { ndc: Vec2::new(0.6, 0.6), hit: Some(hit) }));
            r.seconds(wait);
            assert!(r.book.chunk().is_some(), "{hz} Hz, {wait} s: the bunch is still settling");
            assert!(r.book.pointer_down(900.0, 200.0, Some(hit), r.now), "{hz} Hz, {wait} s: the press is taken");
            r.frames(2);
            r.book.pointer_up(r.now, false);
            r.settle(5.0);
            assert_eq!(r.book.split(), 11, "{hz} Hz, {wait} s after leaving the edge");
            assert!(r.book.chunk().is_none());
        }
    }
}

#[test]
fn a_gathered_bunchs_twist_goes_over_from_one_end_to_the_other() {
    // The end of a gathered bunch nearer the hand rises more. As the hand moves along the edge past
    // the middle of the page's height the twist goes over from the foot to the head (both ends half
    // way at the very middle), where it used to flip in one step.
    let mut c = Chunk::new(4, 12, true, true, 0.0);
    for (held, foot, head) in [(0.1, 1.0, 0.0), (0.9, 0.0, 1.0), (0.5, 0.5, 0.5)] {
        c.grab_v = held;
        assert!((c.twist_at(0.0) - foot).abs() < 1e-5 && (c.twist_at(1.0) - head).abs() < 1e-5, "held at {held}");
    }
    let mut prev = None;
    for k in 0..=100 {
        c.grab_v = k as f32 / 100.0;
        let now = [c.twist_at(0.0), c.twist_at(0.5), c.twist_at(1.0)];
        if let Some(p) = prev.replace(now) {
            assert!(now.iter().zip(p).all(|(a, b): (&f32, f32)| (a - b).abs() < 0.04), "a step at {}: {p:?} to {now:?}", c.grab_v);
        }
    }
}

#[test]
fn a_flick_or_a_click_on_the_gathered_edge_turns_it_over() {
    for flick in [true, false] {
        let mut r = Run::new(120, 10, 60.0);
        hover_edge(&mut r, Some(19));
        r.frames(20);
        let hit = Hit { left: false, u: 0.98, v: 0.5, edge: Some(19) };
        assert!(r.book.pointer_down(1000.0, 400.0, Some(hit), r.now));
        if flick {
            for k in 1..=3 {
                r.book.pointer_move(1000.0 - 20.0 * k as f32, 400.0, hit, 1200.0, r.now + 16.0 * f64::from(k));
            }
            assert!(matches!(r.book.chunk().unwrap().phase, Phase::Release { target } if target == 1.0));
        }
        r.frame();
        r.book.pointer_up(r.now, false);
        r.settle(5.0);
        assert_eq!(r.book.split(), 20, "flick {flick}");
        assert!(r.book.chunk().is_none());
    }
}

#[test]
fn a_gathered_chunks_top_leaf_turns_on_it_and_the_chunk_curls_and_twists_with_it() {
    // Gathered at the edge, the bunch's top leaf stays live (the rest are the chunk's), lies at the
    // chunk's angle and lifts with it; pressed, it curls as a held leaf does and the chunk takes on its
    // curl; the chunk twists across its height while lifted, the corner nearer the hand rising more;
    // let go, the leaf's curl goes quickly, and it lands with the chunk.
    let mut r = Run::new(120, 10, 60.0);
    hover_edge(&mut r, Some(19));
    r.frames(20);
    let c = r.book.chunk().expect("gathered");
    assert_eq!(c.handoff(), Some(10));
    let open2 = r.book.page_progress().powi(2);
    assert!(c.twist(open2) > 0.3, "{}", c.twist(open2));
    let top = r.leaf(10);
    assert!(top.visible() && top.is_handoff());
    assert!(r.book.live().iter().filter(|l| (11..20).contains(&l.leaf)).all(|l| !l.visible()));
    let hit = Hit { left: false, u: 0.98, v: 0.3, edge: Some(19) };
    assert!(r.book.pointer_down(1000.0, 400.0, Some(hit), r.now));
    r.frames(20);
    let (leaf, chunk) = (r.leaf(10).curl_uniforms, r.book.chunk().expect("held").curl);
    assert!(leaf.amount > 3.0, "{leaf:?}");
    assert_eq!(leaf, chunk);
    for k in 1..=3 {
        r.book.pointer_move(1000.0 - 20.0 * k as f32, 400.0, hit, 1200.0, r.now + 16.0 * f64::from(k));
    }
    r.frame();
    r.book.pointer_up(r.now, false);
    let mut prev = r.leaf(10).curl_uniforms.amount;
    for _ in 0..10 {
        r.frame();
        let (l, c) = (r.leaf(10), r.book.chunk().expect("turning"));
        assert!((l.angle - c.angle()).abs() < 1e-6 && l.visible());
        // Facing the reader (short of 80°), its roll only goes.
        assert!(l.angle > 1.4 || l.curl_uniforms.amount <= prev + 1e-4, "the top leaf's curl grew after letting go");
        prev = l.curl_uniforms.amount;
    }
    r.settle(5.0);
    assert_eq!(r.book.split(), 20);
    assert!(r.book.chunk().is_none() && r.book.live().iter().all(|l| !l.is_handoff()));
}

/// A shelf of `n` books of a few widths, `sel` face-out, seen as a 1280 × 800 view sees its row.
fn shelf(n: usize, sel: usize) -> Row {
    let widths = (0..n).map(|i| [2.2, 1.7, 2.9, 2.5][i % 4]).collect();
    let mut row = Row::new(widths, sel);
    row.view(16.75 * 1.6, 0.11, 800.0 / 33.5);
    row
}

/// Runs a row's frames for `s` seconds at `hz`, checking each frame with `check`.
fn row_run(row: &mut Row, now: &mut f64, s: f32, hz: f32, mut check: impl FnMut(&Row)) {
    for _ in 0..(s * hz).round() as usize {
        *now += 1000.0 / f64::from(hz);
        row.update(1.0 / hz, *now);
        check(row);
    }
}

fn row_for(row: &mut Row, now: &mut f64, s: f32) {
    row_run(row, now, s, 60.0, |_| {});
}

fn placed(row: &Row) -> Vec<Shelved> {
    let mut out = Vec::new();
    row.layout(&mut out);
    out
}

#[test]
fn the_selected_book_turns_face_out_in_the_row_and_the_row_parts_around_it() {
    let row = shelf(21, 10);
    let p = placed(&row);
    assert_eq!(p[10].turn, 1.0);
    assert_eq!(p[10].z, ROW_Z + 8.0);
    assert!(p.iter().enumerate().all(|(i, b)| i == 10 || (b.turn == 0.0 && b.z == ROW_Z - 2.0)));
    // Packed by their own widths, a gap apart; the face-out book's neighbours part by its extra width.
    let w = |i: usize| [2.2, 1.7, 2.9, 2.5][i % 4];
    for i in 0..20 {
        let mut d = 0.5 * (w(i) + w(i + 1)) + GAP;
        if i == 9 || i == 10 {
            d += 0.5 * (FACE_WIDTH - w(10));
        }
        assert!((p[i + 1].x - p[i].x - d).abs() < 1e-4, "{i}: {} vs {d}", p[i + 1].x - p[i].x);
    }
    // In the middle of a long row the selection stands in the middle of the view.
    assert!((p[10].x - 0.11).abs() < 1e-4);
}

#[test]
fn a_wider_book_parts_the_row_by_its_own_face_and_stays_on_screen_at_the_ends() {
    // Book 10 is a landscape book: half as wide again face-out.
    let faces: Vec<f32> = (0..21).map(|i| if i == 10 { 1.5 * FACE_WIDTH } else { FACE_WIDTH }).collect();
    let w = |i: usize| [2.2, 1.7, 2.9, 2.5][i % 4];
    let mut row = Row::new((0..21).map(w).collect(), 10).with_faces(faces);
    row.view(16.75 * 1.6, 0.11, 800.0 / 33.5);
    let p = placed(&row);
    for i in [9, 10] {
        let d = 0.5 * (w(i) + w(i + 1)) + GAP + 0.5 * (1.5 * FACE_WIDTH - w(10));
        assert!((p[i + 1].x - p[i].x - d).abs() < 1e-4, "{i}: {} vs {d}", p[i + 1].x - p[i].x);
    }
    // A mismatched list is ignored: every book takes the reference's room.
    let mut plain = Row::new((0..21).map(w).collect(), 10).with_faces(vec![1.0; 3]);
    plain.view(16.75 * 1.6, 0.11, 800.0 / 33.5);
    assert_eq!(placed(&plain), placed(&shelf(21, 10)));
    // At either end the wide book's face stays inside the view.
    for sel in [0, 20] {
        let mut faces = vec![FACE_WIDTH; 21];
        faces[sel] = 1.5 * FACE_WIDTH;
        let mut row = Row::new((0..21).map(w).collect(), sel).with_faces(faces);
        row.view(16.75 * 1.6, 0.11, 800.0 / 33.5);
        let mut now = 1000.0;
        row_for(&mut row, &mut now, 2.0);
        let p = placed(&row);
        let half = 0.5 * 1.5 * FACE_WIDTH;
        assert!(p[sel].x - half >= 0.11 - 16.75 * 1.6 - 1e-3 && p[sel].x + half <= 0.11 + 16.75 * 1.6 + 1e-3, "{sel}: {}", p[sel].x);
    }
}

#[test]
fn a_key_step_follows_without_overshoot_and_steps_queue_one_per_150_ms() {
    for hz in [30.0, 60.0, 144.0] {
        let mut row = shelf(21, 10);
        let mut now = 1000.0;
        let start = row.offset;
        assert!(row.step(1, false));
        row.update(0.0, now);
        assert_eq!(row.selected, 11);
        let mut prev = start;
        let mut target = f32::NAN;
        row_run(&mut row, &mut now, 2.0, hz, |r| {
            assert!(r.offset <= prev + 1e-5, "{hz} Hz: backs up {} after {prev}", r.offset);
            prev = r.offset;
            target = r.offset;
        });
        let end = placed(&row);
        assert!((end[11].x - 0.11).abs() < 1e-3, "{hz} Hz: lands centred, {}", end[11].x);
        assert!(target < start && !row.update(1.0 / hz, now + 1.0), "{hz} Hz: at rest");
        // The face-out turn handed over, adding up to one all the way.
        assert_eq!(end[11].turn, 1.0);
    }
    // Three steps queue and go one per 150 ms; a fourth is not taken in.
    let mut row = shelf(21, 10);
    let mut now = 1000.0;
    assert!(row.step(1, false) && row.step(1, false) && row.step(1, false) && row.step(1, false));
    row_for(&mut row, &mut now, 1.0);
    assert_eq!(row.selected, 13);
    // An auto-repeat while steps wait adds nothing; the other way clears the queue.
    let mut row = shelf(21, 10);
    row.step(1, false);
    row.step(1, false);
    assert!(row.step(1, true));
    row.step(-1, false);
    row_for(&mut row, &mut now, 1.0);
    assert_eq!(row.selected, 9, "the reversal clears the queue");
}

#[test]
fn a_mouse_drag_moves_the_row_one_to_one_and_takes_the_next_book_past_055() {
    let mut row = shelf(21, 10);
    let px = 800.0 / 33.5;
    let mut now = 1000.0;
    let start = row.offset;
    let gap = 0.5 * (2.9 + 2.5) + GAP;
    row.press(640.0, 400.0, now, false);
    // Half way to the next book: the row is half a gap over, nothing taken.
    for k in 1..=20 {
        now += 16.0;
        row.drag(640.0 - 0.5 * gap * px * k as f32 / 20.0, 400.0, now);
        row.update(0.016, now);
    }
    row_for(&mut row, &mut now, 1.0);
    assert_eq!(row.selected, 10);
    assert!((row.offset - (start - 0.5 * gap)).abs() < 1e-3, "{} vs {}", row.offset, start - 0.5 * gap);
    // Past 0.55 the next book is taken, and the row stays under the hand.
    row.drag(640.0 - 0.6 * gap * px, 400.0, now);
    assert_eq!(row.selected, 11);
    row_for(&mut row, &mut now, 1.0);
    assert!((row.offset - (start - 0.6 * gap)).abs() < 1e-3, "{} vs {}", row.offset, start - 0.6 * gap);
    // While between them the two books share the face-out turn.
    let p = placed(&row);
    assert!(p[10].turn > 0.0 && p[11].turn > 0.0);
    // Let go slowly: past half way, it settles on the book taken, on a glide that never overshoots.
    now += 200.0;
    row.release(now);
    let target = start - gap;
    let mut prev = row.offset;
    row_run(&mut row, &mut now, 2.0, 60.0, |r| {
        assert!(r.offset <= prev + 1e-5 && r.offset >= target - 1e-4, "{} after {prev}", r.offset);
        prev = r.offset;
    });
    assert_eq!(row.offset, target);
    assert_eq!(placed(&row)[11].turn, 1.0);
}

#[test]
fn a_touch_drags_sideways_and_leaves_vertical_scrolls_alone() {
    let mut row = shelf(21, 3);
    let mut now = 1000.0;
    row.select(10, now);
    row_for(&mut row, &mut now, 1.0);
    row.press(500.0, 400.0, now, true);
    for k in 1..=10 {
        now += 16.0;
        row.drag(500.0 + k as f32, 400.0 + 12.0 * k as f32, now);
    }
    assert!(row.scrolling());
    row.release(now + 200.0);
    assert_eq!(row.selected, 10);
    // Sideways it moves the row one to one, as the mouse does.
    let start = row.offset;
    row.press(500.0, 400.0, now, true);
    for k in 1..=10 {
        now += 16.0;
        row.drag(500.0 - 3.0 * k as f32, 401.0, now);
        row.update(0.016, now);
    }
    row_for(&mut row, &mut now, 0.5);
    assert!((row.offset - (start - 30.0 * 33.5 / 800.0)).abs() < 1e-3);
}

#[test]
fn a_fling_adds_up_to_three_books_and_the_row_glides_to_rest_without_overshoot() {
    let mut row = shelf(30, 10);
    let mut now = 1000.0;
    row.press(800.0, 400.0, now, false);
    // 2000 px/s to the left: 0.15 s of it is 300 px, about four books, held to three.
    for k in 1..=6 {
        now += 10.0;
        row.drag(800.0 - 20.0 * k as f32, 400.0, now);
        row.update(0.01, now);
    }
    assert_eq!(row.selected, 11, "120 px took one");
    row.release(now);
    assert_eq!(row.selected, 15, "and the fling three more, past the part book the drag was into");
    let mut prev = row.offset;
    row_run(&mut row, &mut now, 2.0, 60.0, |r| {
        assert!(r.offset <= prev + 1e-5, "{} after {prev}", r.offset);
        prev = r.offset;
    });
    let p = placed(&row);
    assert!((p[15].x - 0.11).abs() < 1e-3 && !row.update(1.0 / 60.0, now));
}

#[test]
fn the_rows_ends_stay_on_screen() {
    let (half, centre) = (16.75 * 1.6, 0.11);
    for sel in [0, 1, 20] {
        let mut row = shelf(21, 10);
        let mut now = 1000.0;
        row.select(sel, now);
        row_for(&mut row, &mut now, 2.0);
        let p = placed(&row);
        let left = p[0].x - if sel == 0 { 0.5 * FACE_WIDTH } else { 0.5 * 2.2 };
        let right = p[20].x + if sel == 20 { 0.5 * FACE_WIDTH } else { 0.5 * 2.2 };
        // The row runs past both edges, its ends in by no more than an end spine and two units.
        assert!(left <= centre - half + 2.2 + 2.0 + 1e-3 && right >= centre + half - 2.2 - 2.0 - 1e-3, "{sel}: {left} {right}");
        assert!(sel == 1 || (p[sel].x - centre).abs() > 1.0, "{sel}: an end book isn't centred");
    }
    // A short row stands in the middle.
    let row = shelf(3, 1);
    let p = placed(&row);
    assert!((0.5 * (p[0].x + p[2].x) - 0.11).abs() < 0.5);
}

#[test]
fn a_wheel_gesture_climbs_the_ladder_and_its_inertia_is_ignored() {
    assert!((step_cost(0.0) - 115.0).abs() < 1e-3 && (step_cost(1.0) - 1200.0).abs() < 1e-2);
    assert!((step_cost(2.0) - 900.0).abs() < 1e-2 && (step_cost(10.0) - 600.0).abs() < 1e-2);
    assert_eq!(wheel_ease(0.0), 0.0);
    assert!((wheel_ease(1.0) - 1.0).abs() < 1e-6);
    let mut row = shelf(21, 10);
    let mut now = 1000.0;
    // 110 px: no book yet, the row leans toward the next one.
    for _ in 0..11 {
        now += 16.0;
        assert!(row.wheel(10.0, now));
        row.update(0.016, now);
    }
    assert_eq!(row.selected, 10);
    now += 16.0;
    row.wheel(10.0, now);
    assert_eq!(row.selected, 11, "the first book costs 115 px");
    // The second costs far more while the gesture goes on.
    for _ in 0..20 {
        now += 16.0;
        row.wheel(10.0, now);
        row.update(0.016, now);
    }
    assert_eq!(row.selected, 11);
    // A trackpad's dying inertia ends the gesture; the row glides back to the book taken.
    let mut mag = 9.0;
    for _ in 0..40 {
        now += 16.0;
        mag *= 0.9;
        assert!(row.wheel(mag, now));
        row.update(0.016, now);
    }
    row_for(&mut row, &mut now, 2.0);
    assert_eq!(row.selected, 11);
    assert!((placed(&row)[11].x - 0.11).abs() < 1e-3);
}

#[test]
fn a_row_rests_until_it_is_moved_and_a_hovered_spine_comes_forward() {
    // Nothing moves a row that has just appeared: no nudge toward a neighbour to show it can.
    let mut row = shelf(21, 10);
    let mut now = 1000.0;
    let start = row.offset;
    let mut moved = 0.0f32;
    row_run(&mut row, &mut now, 2.0, 60.0, |r| moved = moved.max((start - r.offset).abs()));
    assert!(moved == 0.0 && !row.update(1.0 / 60.0, now), "{moved}");
    row.hover(Some(12));
    row_for(&mut row, &mut now, 1.0);
    let p = placed(&row);
    assert!((p[12].z - (ROW_Z - 2.0 + POP)).abs() < 1e-3);
    row.hover(Some(10));
    row_for(&mut row, &mut now, 1.0);
    assert_eq!(placed(&row)[10].z, ROW_Z + 8.0, "the face-out book stays put");
}

#[test]
fn read_mode_springs_to_the_nearer_page_looking_ahead() {
    let step = |r: &mut ReadView, s: f32| {
        let mut t = 0.0;
        while t < s {
            r.step(1.0 / 60.0);
            t += 1.0 / 60.0;
        }
    };
    let mut r = ReadView::new(200.0, 0.5);
    step(&mut r, 1.0);
    assert_eq!((r.zoom(), r.pan(), r.side()), (1.0, -200.0, 1.0));
    // A slow pan most of the way to the middle stays on the right page; a quick flick goes left.
    let mut now = 0.0;
    r.press(300.0, now);
    for k in 1..=60 {
        now += 16.0;
        r.drag(300.0 + 2.0 * k as f32, None, now);
    }
    r.release();
    step(&mut r, 2.0);
    assert_eq!(r.side(), 1.0);
    r.press(300.0, now);
    for k in 1..=6 {
        now += 16.0;
        r.drag(300.0 + 30.0 * k as f32, None, now);
    }
    r.release();
    assert_eq!(r.side(), -1.0);
    // Settles on the left page without ringing past it much (damping ratio 0.75).
    let mut peak = f32::MIN;
    for _ in 0..120 {
        r.step(1.0 / 60.0);
        peak = peak.max(r.pan());
    }
    assert!((r.pan() - 200.0).abs() < 0.05 && peak < 200.0 + 0.1 * 400.0, "{} {peak}", r.pan());
    assert!(!r.step(1.0 / 60.0));
    // Past the left page the pan gives like rubber, at 0.28.
    r.press(300.0, now);
    now += 16.0;
    r.drag(400.0, None, now);
    assert!((r.pan() - (200.0 + 100.0 * 0.28)).abs() < 1e-3);
    assert!(r.at_edge(1.0) && !r.at_edge(-1.0));
    r.release();
    step(&mut r, 2.0);
    assert_eq!(r.pan(), 200.0);
}

#[test]
fn read_mode_lets_go_of_a_finger_handed_to_the_page() {
    // On the right page, a quick swipe on past the end of the pan is handed to the page: the view
    // stays on the right page, without the finger's throw, and comes to rest.
    let mut r = ReadView::new(200.0, 1.0);
    for _ in 0..60 {
        r.step(1.0 / 60.0);
    }
    let mut now = 0.0;
    r.press(300.0, now);
    for k in 1..=3 {
        now += 16.0;
        r.drag(300.0 - 4.0 * k as f32, None, now);
    }
    assert!(r.at_edge(-1.0));
    r.hand_over();
    assert!(!r.touched());
    let mut frames = 0;
    while r.step(1.0 / 60.0) {
        frames += 1;
        assert!(frames < 120, "still moving");
    }
    assert_eq!((r.side(), r.pan()), (1.0, -200.0));
}

#[test]
fn read_mode_pinches_within_half_and_twice_with_give() {
    let mut r = ReadView::new(200.0, 1.0);
    for _ in 0..60 {
        r.step(1.0 / 60.0);
    }
    r.pinch(100.0, 400.0);
    r.drag(400.0, Some(150.0), 16.0);
    assert!((r.zoom() - 1.5).abs() < 1e-4);
    r.drag(400.0, Some(300.0), 32.0);
    // Three times is past twice: only 0.35 of the excess shows, and it springs back on release.
    assert!((r.zoom() - (2.0 + 1.0 * 0.35)).abs() < 1e-4);
    r.release();
    for _ in 0..120 {
        r.step(1.0 / 60.0);
    }
    assert_eq!(r.zoom(), 2.0);
}

#[test]
fn reading_on_a_phone_pushes_from_the_page_in_view() {
    let mut r = Run::new(120, 60, 60.0);
    let rest = r.book.pushed();
    r.book.set_read_side(Some(1.0));
    r.seconds(2.0);
    let e = r.book.eased;
    assert!((r.book.pushed() - rest - (e / 0.35).min(1.0) * (0.8 - e)).abs() < 1e-3);
    r.book.set_read_side(Some(-1.0));
    r.seconds(2.0);
    assert!(r.book.pushed() < rest);
}

/// A zine of `leaves`, open at `split`.
fn zine(leaves: usize, split: usize) -> Run {
    let mut r = Run::new(leaves, split, 60.0);
    r.book.set_zine(Some(&ZINE));
    r.frames(2);
    r
}

#[test]
fn a_zine_keeps_every_leaf_live_with_its_own_paper() {
    let mut r = zine(12, 3);
    assert!(r.book.is_zine());
    assert_eq!(r.book.live().len(), 12);
    assert_eq!(r.book.block(0).hi - r.book.block(0).lo + r.book.block(1).hi - r.book.block(1).lo, 0);
    assert_eq!((r.book.params.stiffness, r.book.params.damping), (1.111_683, 0.4));
    // Its spread lies level: the right-hand leaves end flat in the world, the left ones over on the left.
    r.settle(5.0);
    for l in r.book.live() {
        let end = l.nodes[NODES - 1] - l.nodes[NODES - 2];
        let world = end.y.atan2(end.x) + r.book.frame_yaw();
        let flat = if l.leaf < 3 { PI } else { 0.0 };
        assert!((world - flat).abs() < 0.2, "leaf {} at {world}", l.leaf);
    }
    // No push from the cursor.
    let before = r.book.pushed();
    r.book.set_hover(Some(Hover { ndc: Vec2::new(0.95, 0.0), hit: None }));
    r.seconds(1.0);
    assert_eq!(r.book.pushed(), before);
    // Turning works as in a book, a little stiffer.
    assert!(r.book.flip(1));
    r.settle(5.0);
    assert_eq!(r.book.split(), 4);
}

#[test]
fn a_zine_opens_fanned_and_collapses_in_two_seconds() {
    let mut r = zine(10, 0);
    r.book.set_instant(true);
    r.book.set_open(false);
    r.book.set_instant(false);
    r.frames(2);
    r.book.set_open(true);
    let mut t = 0.0;
    let mut fanned = 0.0f32;
    while t < 5.0 {
        r.frame();
        t += 1.0 / 60.0;
        // While it fans the back leaves stand up off the right-hand stack.
        let top = r.book.live()[0].nodes[NODES - 1].y - r.book.live()[0].nodes[0].y;
        fanned = fanned.max(top);
        if !r.book.moving() {
            break;
        }
    }
    assert!(fanned > 3.0, "{fanned}");
    // Revealed after the boards' half (0.69 s) and a quarter of the pages; collapsed 2 s later.
    assert!(t < 3.4, "{t}");
}

#[test]
fn tapping_a_zines_cover_closes_it() {
    let mut r = zine(10, 0);
    r.settle(5.0);
    let cover = Hit { left: false, u: 0.5, v: 0.5, edge: None };
    assert!(r.book.pointer_down(900.0, 480.0, Some(cover), r.now));
    r.frame();
    r.book.pointer_up(r.now, false);
    r.settle(5.0);
    assert!(!r.book.is_open());
    assert_eq!(r.book.split(), 0);
}

#[test]
fn tapping_a_zines_cover_while_it_settles_still_closes_it() {
    let mut r = zine(12, 0);
    r.settle(5.0);
    r.book.flip(1);
    r.seconds(1.8);
    r.book.flip(-1);
    r.seconds(1.6);
    // The cover is still coming down: the press brakes it, and the tap closes the zine all the same.
    let cover = Hit { left: false, u: 0.9, v: 0.5, edge: None };
    assert!(r.book.pointer_down(900.0, 480.0, Some(cover), r.now));
    r.frame();
    r.book.pointer_up(r.now, false);
    r.settle(5.0);
    assert!(!r.book.is_open());
    assert_eq!(r.book.split(), 0);
}

#[test]
fn a_turned_book_comes_to_rest() {
    // A turned leaf lands on its stack in about a second; the heavily damped spring alone would leave it
    // creeping the last few degrees for seconds more (where its shape no longer changes), and the book
    // asking for frames all that while. Forward and back, at 30, 60 and 144 Hz: the book stops within
    // 2.2 s of the turn, the leaf lands exactly on its side, and nothing on it jumps (in the world) as it does.
    for hz in [30.0, 60.0, 144.0] {
        for dir in [1, -1] {
            let mut b = Book::new(18, 4, 1.0, Params::default());
            let mut t = 0.0;
            let dt = 1.0 / hz;
            for _ in 0..(2.0 * hz) as usize {
                t += 1000.0 * f64::from(dt);
                b.step(dt, t);
            }
            assert!(!b.moving());
            assert!(b.flip(dir));
            let leaf = if dir > 0 { 4 } else { 3 };
            let side = if dir > 0 { PI } else { 0.0 };
            // In the world: the page frame turns with the leaf as it goes over.
            let nodes = |b: &Book| {
                let (s, c) = b.frame_yaw().sin_cos();
                b.live().iter().find(|l| l.leaf == leaf).expect("live").nodes.map(|v| Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c))
            };
            let mut prev = nodes(&b);
            let mut last = 0.0;
            let mut landing_step = f32::MAX;
            for i in 0..(6.0 * hz) as usize {
                t += 1000.0 * f64::from(dt);
                b.step(dt, t);
                let l = b.live().iter().find(|l| l.leaf == leaf).expect("live");
                let now = nodes(&b);
                let step = now.iter().zip(prev).map(|(p, q)| (*p - q).length()).fold(0.0f32, f32::max);
                prev = now;
                if l.angle == side && landing_step == f32::MAX {
                    landing_step = step;
                }
                if b.moving() {
                    last = (i + 1) as f32 * dt;
                }
            }
            assert!(last > 0.5 && last < 2.2, "{hz} Hz, dir {dir}: still drawing {last} s after the turn");
            // The book rolls the last of the leaf's turn as it lands (1.2e-3 units in a 30 Hz frame).
            assert!(landing_step < 2e-3, "{hz} Hz, dir {dir}: the leaf jumped {landing_step} as it landed");
            let l = b.live().iter().find(|l| l.leaf == leaf).expect("live");
            assert_eq!((l.angle, l.omega), (side, 0.0));
        }
    }
}

#[test]
fn a_page_let_go_of_flies_with_the_flights_curl() {
    // A page dragged most of the way up and let go, the pointer still over the book (a mouse): held, it
    // rolls with the twist of where it is held (V 0.3: −12.6°) and a span widened by how far in from the
    // fore-edge (U 0.7); flying, it rolls as one held at its fore-edge (the plain span) with its fold
    // tilted by the pointer's height, at least 30° (the pointer a tenth below the middle: −30°).
    let mut b = Book::new(18, 4, 1.0, Params::default());
    let mut t = 0.0;
    let frame = |b: &mut Book, t: &mut f64| {
        *t += 1000.0 / 60.0;
        b.step(1.0 / 60.0, *t);
    };
    for _ in 0..120 {
        frame(&mut b, &mut t);
    }
    let hit = Hit { left: false, u: 0.7, v: 0.3, edge: None };
    let hover = |x: f32| Hover { ndc: Vec2::new((x - 600.0) / 600.0, -0.2), hit: Some(Hit { left: x < 600.0, ..hit }) };
    b.set_hover(Some(hover(900.0)));
    assert!(b.pointer_down(900.0, 500.0, Some(hit), t));
    let leaf = b.live().iter().find(|l| l.dragging).expect("held").leaf;
    for k in 1..=12 {
        let x = 900.0 - 25.0 * k as f32;
        b.pointer_move(x, 500.0, hit, 1200.0, t);
        b.set_hover(Some(hover(x)));
        frame(&mut b, &mut t);
    }
    for _ in 0..10 {
        frame(&mut b, &mut t);
    }
    let curl = |b: &Book| b.live().iter().find(|l| l.leaf == leaf).expect("live").curl_uniforms;
    let held = curl(&b);
    // Half the roll the reference feel has (`DRAG_ROLL`): it bends, where at 1.82 it rolled into a cone.
    assert!(held.amount > 2.5 && held.amount < 4.0, "{held:?}");
    let p = Params::default();
    assert!((held.angle - (-0.4 * p.fold_tilt_deg.to_radians())).abs() < 0.01, "{held:?}");
    assert!((held.span - p.span * 1.36).abs() < 0.01, "{held:?}");
    b.pointer_up(t, false);
    let mut flight = None;
    for _ in 0..40 {
        frame(&mut b, &mut t);
        let c = curl(&b);
        if c.span == p.span {
            flight = Some(c);
        }
    }
    let flight = flight.expect("the leaf flies");
    assert!((flight.angle + 30f32.to_radians()).abs() < 0.01, "{flight:?}");
    assert!(flight.amount > 0.25, "{flight:?}");
    // And it turns over and comes to rest once the pointer has left.
    b.set_hover(None);
    for _ in 0..200 {
        frame(&mut b, &mut t);
    }
    assert!(!b.moving());
    assert_eq!(b.split(), 5);
}

#[test]
fn a_page_under_a_resting_pointer_stops_drawing() {
    // The pointer comes to rest over a page: the page curls up a little and rises, then the book stops
    // asking for frames (the curl and the lift used to count as moving for as long as they were up).
    let mut b = Book::new(18, 4, 1.0, Params::default());
    let mut t = 0.0;
    let mut run = |b: &mut Book, frames: usize| {
        let mut last = None;
        for i in 0..frames {
            t += 1000.0 / 60.0;
            b.step(1.0 / 60.0, t);
            if b.moving() {
                last = Some(i);
            }
        }
        last
    };
    run(&mut b, 120);
    b.set_hover(Some(Hover { ndc: Vec2::new(0.45, 0.1), hit: Some(Hit { left: false, u: 0.6, v: 0.55, edge: None }) }));
    let last = run(&mut b, 600).expect("the hover moves the page");
    assert!(last < 120, "still drawing {last} frames after the pointer came to rest");
    let l = b.live().iter().find(|l| l.leaf == 4).expect("live");
    assert!(l.curl_uniforms.amount > 0.5 && l.cursor_lift > 0.5, "the page under the pointer stays curled and lifted");
}

#[test]
fn a_turn_lands_once_for_the_sound() {
    // Each turned leaf is counted once as it comes down onto its stack, with the speed it came at;
    // a jump's leaves turning together aren't counted (they riffle instead).
    let mut b = Book::new(18, 4, 1.0, Params::default());
    let mut t = 0.0;
    let mut run = |b: &mut Book, frames: usize| {
        for _ in 0..frames {
            t += 1000.0 / 60.0;
            b.step(1.0 / 60.0, t);
        }
    };
    run(&mut b, 120);
    let (before, _) = b.landings();
    assert!(b.flip(1));
    run(&mut b, 180);
    let (after, speed) = b.landings();
    assert_eq!(after, before + 1);
    assert!(speed > 0.05 && speed < 5.0, "{speed}");
    assert!(b.go_to(12));
    run(&mut b, 180);
    assert_eq!(b.landings().0, after);
}

#[test]
fn a_riffle_flies_at_its_pace_while_others_fly_and_a_lone_leaf_springs() {
    // While more than one leaf flies, each gathers to the riffle's pace, 0.18 rad a 60 Hz frame (a
    // third of the way a frame from the frame the next sets off, never past it) and keeps it; as soon
    // as only one is left in the air it is back on its spring, which drops its speed at once.
    for hz in [60.0, 144.0] {
        for gap in [100.0, 250.0] {
            let mut r = Run::new(60, 20, hz);
            let t0 = r.now;
            let (mut next, mut paced, mut dropped) = (0, 0, false);
            let per = 60.0 / hz;
            while r.now - t0 < 3000.0 {
                let turned = next < 6 && r.now - t0 >= f64::from(next) * gap;
                if turned {
                    r.book.flip(1);
                    next += 1;
                }
                let flying = |b: &Book| {
                    b.live()
                        .iter()
                        .filter(|l| !l.dragging && l.brake_start.is_none() && matches!(l.snap, Some(s) if s != FRAC_PI_2 && (l.angle - s).abs() > 0.15))
                        .count()
                };
                let flyers = flying(&r.book);
                let before: Vec<_> = r.book.live().iter().map(|l| (l.leaf, l.angle, l.omega, l.snap)).collect();
                r.frame();
                if turned {
                    continue;
                }
                for &(leaf, a, w, snap) in &before {
                    let Some(snap) = snap.filter(|&s| s != FRAC_PI_2) else { continue };
                    let Some(l) = r.book.live().iter().find(|l| l.leaf == leaf) else { continue };
                    let step = (l.angle - a).abs();
                    if (snap - a).abs() <= RIFFLE_SPEED * per + 1e-4 || (snap - a).abs() < 0.15 {
                        continue;
                    }
                    if flyers > 1 {
                        let most = w.abs() + (RIFFLE_SPEED - w.abs()).max(0.0) * (1.0 - (1.0 - RIFFLE_GATHER).powf(per));
                        assert!(step <= most * per + 1e-4, "{hz} Hz, {gap} ms: leaf {leaf} moved {step} at {a} from {w} with {flyers} in the air");
                        if (step - RIFFLE_SPEED * per).abs() < 0.01 * per {
                            paced += 1;
                        }
                    } else if flyers == 1 && (w.abs() - RIFFLE_SPEED).abs() < 0.01 {
                        // The frame after the last other leaf landed: off the riffle's pace at once.
                        assert!(RIFFLE_SPEED - step / per > 0.005, "{hz} Hz, {gap} ms: leaf {leaf} kept the pace alone ({step})");
                        dropped = true;
                    }
                }
            }
            assert!(paced > 10 && dropped, "{hz} Hz, {gap} ms: {paced} frames at the pace, dropped {dropped}");
        }
    }
}

/// What a frame may change of a live leaf: its drawn angle, and its roll's amount, fold and span.
#[derive(Clone, Copy, Debug, Default)]
struct Rates {
    angle: f32,
    roll: f32,
    fold: f32,
    span: f32,
}

/// Steps a frame and folds into `most` the largest change in each drawn leaf's angle and curl, per
/// 60 Hz frame (a leaf made live or put back on its side this frame is not a change).
fn watch(r: &mut Run, most: &mut Rates) {
    let before: Vec<(usize, f32, CurlUniforms, bool)> = r.book.live().iter().map(|l| (l.leaf, l.render_angle, l.curl_uniforms, l.visible())).collect();
    r.frame();
    let per = 60.0 / r.hz;
    for l in r.book.live().iter().filter(|l| l.visible()) {
        let Some(&(_, angle, curl, shown)) = before.iter().find(|b| b.0 == l.leaf) else { continue };
        if !shown {
            continue;
        }
        let c = l.curl_uniforms;
        // The fold and the span only show as far as the page is rolled.
        let rolled = c.amount.min(curl.amount).min(1.0);
        most.angle = most.angle.max((l.render_angle - angle).abs() / per);
        // (Passing upright a roll folds flat and comes back the other way over a few degrees, as fast
        // as the leaf goes by: its pace there is the hand's.)
        if l.render_angle.cos().abs().min(angle.cos().abs()) > 0.3 {
            most.roll = most.roll.max((c.amount - curl.amount).abs() / per);
        }
        most.fold = most.fold.max((c.angle - curl.angle).abs() * rolled / per);
        most.span = most.span.max((c.span - curl.span).abs() * rolled / per);
    }
}

#[test]
fn no_leaf_jumps_between_two_frames() {
    // Varied gestures at 30, 60 and 144 Hz: a page dragged over and let go over the far page, one
    // let go half way, one dragged back, a click, keys with the second pressed while the first leaf
    // is landing, a riffle of quick keys, and the pointer coming onto a page and leaving it. Between
    // two frames no drawn leaf's angle and no roll's amount, fold or span changes by more than its
    // rules' own pace: none steps. (Let go of over the far page, a held page's roll used to drop to
    // nothing in one frame a few frames later; a page landing dropped the rest of its roll at once; a
    // leaf creeping down was on its stack the frame the next key came; and the span and the fold
    // stepped as a let-go page started to fly.)
    let hover = |x: f32, v: f32| Hover {
        ndc: Vec2::new((x - 600.0) / 600.0, 2.0 * v - 1.0),
        hit: Some(Hit { left: x < 600.0, u: ((x - 600.0).abs() / 420.0).min(1.0), v, edge: None }),
    };
    for hz in [30.0f32, 60.0, 144.0] {
        let mut most = Rates::default();
        let frames = |r: &mut Run, most: &mut Rates, s: f32| {
            for _ in 0..(s * r.hz).round() as usize {
                watch(r, most);
            }
        };
        // A drag from (x0, v) to x1 over `s` seconds, held `hold` seconds, let go; the pointer stays.
        let drag = |r: &mut Run, most: &mut Rates, x0: f32, x1: f32, v: f32, s: f32, hold: f32| {
            // (The pointer leaves and comes back on where the drag starts: it doesn't jump there.)
            r.book.set_hover(None);
            frames(r, most, 0.4);
            r.book.set_hover(Some(hover(x0, v)));
            frames(r, most, 0.3);
            let h = hover(x0, v).hit.expect("on the page");
            assert!(r.book.pointer_down(x0, 400.0, Some(h), r.now));
            let n = (s * r.hz).round() as usize;
            for k in 1..=n {
                let x = x0 + (x1 - x0) * k as f32 / n as f32;
                let h = hover(x, v).hit.expect("on the page");
                r.book.pointer_move(x, 400.0, Hit { left: x0 < 600.0, ..h }, 1200.0, r.now);
                watch(r, most);
            }
            frames(r, most, hold);
            r.book.pointer_up(r.now, false);
            r.book.set_hover(Some(hover(x1, v)));
            frames(r, most, 1.6);
        };
        let mut r = Run::new(40, 12, hz);
        r.settle(5.0);
        // Over the far page and let go there; half way and let go (it goes on); half way with the last
        // of the drag coming back (it falls back); back from the left.
        drag(&mut r, &mut most, 980.0, 240.0, 0.25, 0.6, 0.1);
        drag(&mut r, &mut most, 980.0, 640.0, 0.8, 0.5, 0.25);
        drag(&mut r, &mut most, 960.0, 560.0, 0.5, 0.4, 0.0);
        drag(&mut r, &mut most, 230.0, 900.0, 0.4, 0.6, 0.05);
        // A click on the right page.
        let h = hover(900.0, 0.6).hit.expect("on the page");
        r.book.set_hover(None);
        frames(&mut r, &mut most, 0.4);
        r.book.set_hover(Some(hover(900.0, 0.6)));
        frames(&mut r, &mut most, 0.4);
        assert!(r.book.pointer_down(900.0, 400.0, Some(h), r.now));
        frames(&mut r, &mut most, 0.05);
        r.book.pointer_up(r.now, false);
        frames(&mut r, &mut most, 1.5);
        // Keys: a second while the first leaf is on its way down, at several moments of it.
        r.book.set_hover(None);
        for gap in [0.2f32, 0.35, 0.5, 0.65, 0.8] {
            r.book.flip(1);
            frames(&mut r, &mut most, gap);
            r.book.flip(1);
            frames(&mut r, &mut most, 1.6);
            r.book.flip(-1);
            frames(&mut r, &mut most, gap);
            r.book.flip(-1);
            frames(&mut r, &mut most, 1.6);
        }
        // A riffle of quick keys, then back.
        for dir in [1, -1] {
            for _ in 0..6 {
                r.book.flip(dir);
                frames(&mut r, &mut most, 0.07);
            }
            frames(&mut r, &mut most, 2.0);
        }
        // The pointer comes onto a page, moves over it, and leaves.
        for k in 0..30 {
            r.book.set_hover(Some(hover(700.0 + 8.0 * k as f32, 0.3 + 0.01 * k as f32)));
            frames(&mut r, &mut most, 0.03);
        }
        r.book.set_hover(None);
        frames(&mut r, &mut most, 1.0);
        // A riffling leaf goes 0.18 rad a frame and a dragged one follows the hand. A roll fades as
        // its page comes down, and what a change of rule would step it by (5 rad of roll let go of
        // over the far page, 39 of span) goes over a tenth of a second: a third of it in a 60 Hz
        // frame at the most, where it all went in one (11 rad a 60 Hz frame at 144 Hz, 84 of span).
        assert!(most.angle < 0.25, "{hz} Hz: a leaf's angle stepped {} rad in a 60 Hz frame", most.angle);
        assert!(most.roll < 2.4, "{hz} Hz: a roll stepped {} rad in a 60 Hz frame", most.roll);
        assert!(most.fold < 0.3, "{hz} Hz: a fold stepped {} rad in a 60 Hz frame", most.fold);
        assert!(most.span < 15.0, "{hz} Hz: a span stepped {} in a 60 Hz frame", most.span);
    }
}

#[test]
fn a_held_key_turns_at_once_and_never_drops_a_leaf_in_the_air() {
    // A turn every 33 ms (a held arrow key) is quicker than the leaves land: each turn sets off the
    // frame it is asked for, and the window of live leaves runs on with the reading position, keeping
    // every leaf still in the air live until it lands (where one used to vanish into the stack
    // mid-turn), then goes back to its six.
    for hz in [60.0, 144.0] {
        let mut r = Run::new(60, 20, hz);
        let t0 = r.now;
        let (mut next, mut most) = (0u32, 0);
        let mut prev: Vec<(usize, f32, bool)> = Vec::new();
        while r.now - t0 < 4000.0 {
            if next < 30 && r.now - t0 >= f64::from(next) * 33.0 {
                r.book.flip(1);
                next += 1;
            }
            r.frame();
            assert_eq!(r.book.split(), 20 + next as usize, "{hz} Hz: the turn waited");
            let live: Vec<_> = r.book.live().iter().map(|l| (l.leaf, l.angle, l.rests_on(PI) || l.rests_on(0.0))).collect();
            for &(leaf, a, rests) in &prev {
                let gone = !live.iter().any(|l| l.0 == leaf);
                assert!(!gone || rests, "{hz} Hz: leaf {leaf} left the window at {a}");
            }
            most = most.max(live.len());
            prev = live;
        }
        assert!(prev.iter().all(|l| l.2), "everything lands");
        assert!(most > WINDOW && most <= LIVE_MAX, "{hz} Hz: {most} live at most");
        let live: Vec<_> = r.book.live().iter().map(|l| l.leaf).collect();
        assert_eq!(live, (48..54).collect::<Vec<_>>());
    }
}

#[test]
fn a_pointer_resting_on_the_right_page_never_jerks_the_leaves_turning_under_it() {
    // With the pointer over the right page, a leaf in the air kept the hover (its small curl instead
    // of its flight's, dropped in one frame at upright); a lifted leaf dropped through the one under
    // it the frame it set off; and a leaf turned by a click folded flat and back within a few frames
    // around upright. Now the hover waits for the leaf that comes to rest on top, the lift turns with
    // the leaf, and a click flies its leaf as a key does: turned by keys or clicks, one or many.
    for hz in [60.0, 144.0] {
        for (gap, clicks, count) in [(0.0, true, 1), (0.0, false, 1), (250.0, false, 8), (250.0, true, 8), (150.0, true, 8), (400.0, false, 8)] {
            let mut r = Run::new(60, 20, hz);
            let hit = Hit { left: false, u: 0.6, v: 0.5, edge: None };
            let hover = Some(Hover { ndc: Vec2::new(0.5, 0.0), hit: Some(hit) });
            r.book.set_hover(hover);
            r.seconds(1.0);
            let t0 = r.now;
            let mut next = 0;
            let mut up = None;
            let mut prev: Vec<(usize, f32, f32)> = Vec::new();
            let (mut roll, mut lift) = (0.0f32, 0.0f32);
            let what = format!("{hz} Hz, {count} {} {gap} ms apart", if clicks { "clicks" } else { "turns" });
            while r.now - t0 < 3500.0 {
                if next < count && r.now - t0 >= f64::from(next as u32) * gap {
                    if clicks {
                        r.book.pointer_down(900.0, 480.0, Some(hit), r.now);
                        up = Some(r.now + 70.0);
                    } else {
                        r.book.flip(1);
                    }
                    next += 1;
                }
                if up.is_some_and(|t| t <= r.now) {
                    r.book.pointer_up(r.now, false);
                    r.book.set_hover(hover);
                    up = None;
                }
                r.frame();
                let per = 60.0 / hz;
                for l in r.book.live() {
                    let a = l.render_angle;
                    assert!(!(l.hovered && a > 0.05 && a < PI - 0.05), "{what}: leaf {} hovered in the air at {a}", l.leaf);
                    let Some(&(_, amount, off)) = prev.iter().find(|p| p.0 == l.leaf) else { continue };
                    if a > 0.3 && a < 2.3 {
                        roll = roll.max((l.curl_uniforms.amount - amount).abs() / per);
                    }
                    lift = lift.max((l.cursor_lift_offset - off).abs() / per);
                }
                prev = r.book.live().iter().map(|l| (l.leaf, l.curl_uniforms.amount, l.cursor_lift_offset)).collect();
            }
            // A lone leaf's roll changes slowly in the air (riffling leaves turn three times as fast).
            assert!(count > 1 || roll < 0.9, "{what}: a leaf's roll jumped {roll} in a frame");
            assert!(lift < 0.004, "{what}: a leaf's lift jumped {lift} in a frame");
        }
    }
}

#[test]
fn moving_the_pointer_across_the_spine_rolls_the_book_smoothly() {
    // Crossing the spine flips the push's target from a fifth of the book one way to a fifth the
    // other (the page under the cursor rolls toward the reader), cross-faded over 400 ms from the
    // push as it is; the whole book turns with it (the page frame) while the leaves and blocks curl
    // back against the turn, so the fore-edges stay put and the gutter rolls. Side to side, slowly or
    // in quick 20 px wiggles, nothing jumps in a frame and the push never carries on the old way.
    for hz in [60.0, 144.0] {
        let per = 60.0 / hz;
        // Canvas x (−1…1) a frame: wiggles 20 px either side of the spine on a 960 px canvas, then
        // passes across the book of 1.5 s and 0.5 s.
        let mut path: Vec<f32> = (0..(4.0 * hz) as usize).map(|f| if ((f as f32 / (0.25 * hz)) as usize).is_multiple_of(2) { -0.04 } else { 0.04 }).collect();
        let wiggles = path.len();
        for secs in [1.5, 0.5] {
            let n = (secs * hz) as usize;
            for k in 0..2 * n {
                let t = k as f32 / n as f32;
                path.push(if t < 1.0 { -0.625 + 1.25 * t } else { 0.625 - 1.25 * (t - 1.0) });
            }
        }
        let mut r = Run::new(18, 9, hz);
        let hover = |px: f32| Some(Hover { ndc: Vec2::new(px, 0.0), hit: Some(Hit { left: px < 0.0, u: (px.abs() / 0.6).min(1.0), v: 0.5, edge: None }) });
        r.book.set_hover(hover(path[0]));
        r.seconds(2.0);
        let world = |b: &Book| {
            let (s, c) = b.frame_yaw().sin_cos();
            let split = b.split();
            let top = |leaf: usize| b.live().iter().find(|l| l.leaf == leaf).expect("live").nodes;
            [top(split - 1), top(split)]
                .into_iter()
                .chain([b.block(0).layers[0], b.block(1).layers[0]].map(|l| std::array::from_fn::<_, NODES, _>(|k| l[k * (BLOCK_NODES - 1) / (NODES - 1)])))
                .map(|n| n.map(|v| Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)))
                .collect::<Vec<_>>()
        };
        let mut prev = world(&r.book);
        let (mut step, mut yaw, mut tip, mut range) = (0.0f32, 0.0f32, 0.0f32, (f32::MAX, f32::MIN));
        let mut last = (r.book.push, r.book.frame_yaw());
        let mut side = 0.0f32;
        for (f, &px) in path.iter().enumerate() {
            r.book.set_hover(hover(px));
            r.frame();
            let now = world(&r.book);
            for (a, b) in prev.iter().zip(&now) {
                for (p, q) in a.iter().zip(b) {
                    step = step.max((*q - *p).length() / per);
                }
                tip = tip.max((b[NODES - 1] - a[NODES - 1]).length() / per);
            }
            let fy = r.book.frame_yaw();
            yaw = yaw.max((fy - last.1).abs() / per);
            range = (range.0.min(fy), range.1.max(fy));
            // The cursor resting either side of the spine: the push heads for that side's page from the
            // moment it crosses (pushing that page's progress back toward the reader).
            let s = if px < 0.0 { -1.0 } else { 1.0 };
            if f < wiggles && side != 0.0 {
                assert!((r.book.push - last.0) * s <= 1e-6, "{hz} Hz, frame {f} at {px}: the push carried on the old way");
            }
            side = s;
            last = (r.book.push, fy);
            prev = now;
        }
        // Measured: 0.114 units a 60 Hz frame at most (pages 15 wide), fore-edges 0.10, the frame
        // 3° a frame; the frame's turn spans 51° (the push ±0.16 resting 20 px either side).
        assert!(step < 0.16, "{hz} Hz: the shape moved {step} in a frame");
        assert!(tip < 0.14, "{hz} Hz: a fore-edge moved {tip} in a frame");
        assert!(yaw < 4f32.to_radians(), "{hz} Hz: the frame turned {}° in a frame", yaw.to_degrees());
        assert!(range.1 - range.0 < 60f32.to_radians(), "{hz} Hz: the frame swung {}°", (range.1 - range.0).to_degrees());
    }
    // On the spine counts as the right; and the push keeps the cursor's last place when it leaves.
    let mut r = Run::new(18, 9, 60.0);
    r.book.set_hover(Some(Hover { ndc: Vec2::ZERO, hit: None }));
    r.seconds(2.0);
    assert!((r.book.push + 0.2).abs() < 1e-3, "on the spine: {}", r.book.push);
    r.book.set_hover(None);
    r.seconds(1.0);
    assert!((r.book.push + 0.2).abs() < 1e-3, "left the view: {}", r.book.push);
}

#[test]
fn the_book_turns_with_the_leaf_in_flight_and_the_resting_pages_stay_put() {
    // The page frame turns half a turn over the book, with the reading as drawn (each live leaf's
    // share of its turn) and the push, and the leaves and blocks curl back against it by the same
    // progress: as a leaf goes over, the book rolls with it, step-free, while the pages lying on
    // either side go straight from where they lay to where they come to rest (a leaf's thickness
    // nearer or further, a fraction of a degree), never swinging out of the way and back. On a thin
    // book (18 leaves: a leaf is 10° of the frame's turn) a click's turn and a riffle of five, at 60
    // and 144 Hz.
    for hz in [60.0, 144.0] {
        for turns in [1, 5] {
            let mut r = Run::new(18, 8, hz);
            r.seconds(1.0);
            let world = |b: &Book, leaf: usize| {
                let (s, c) = b.frame_yaw().sin_cos();
                b.live().iter().find(|l| l.leaf == leaf).map(|l| {
                    let v = l.nodes[NODES - 1];
                    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
                })
            };
            // The page lying on the left throughout, and the one on the right, tracked while live.
            let (left, right) = (7, 9 + turns);
            let mut paths = [vec![], vec![]];
            for _ in 0..turns {
                assert!(r.book.flip(1));
            }
            let mut step = 0.0f32;
            let mut last = r.book.frame_yaw();
            for _ in 0..(4.0 * hz) as usize {
                r.frame();
                for (path, leaf) in paths.iter_mut().zip([left, right]) {
                    path.extend(world(&r.book, leaf));
                }
                step = step.max((r.book.frame_yaw() - last).abs() * hz / 60.0);
                last = r.book.frame_yaw();
            }
            r.settle(5.0);
            assert_eq!(r.book.split(), 8 + turns);
            assert!((r.book.frame_yaw() - PI * r.book.pushed()).abs() < 1e-5);
            // How far each fore-edge strays from the straight way between where it lay and where it rests.
            let mut stray = 0.0f32;
            for path in &paths {
                let (a, b) = (path[0], path[path.len() - 1]);
                let d = (b - a).normalize_or(Vec2::X);
                for p in path {
                    let t = (*p - a).dot(d).clamp(0.0, (b - a).length());
                    stray = stray.max((*p - (a + d * t)).length());
                }
            }
            // Measured: 0.006 (one turn) and 0.10 (five) of a page 15 wide; the frame turns at most
            // 0.25° and 1.7° in a 60 Hz frame (the spring it replaces jumped 2.6° as the index changed).
            assert!(stray < 0.15, "{hz} Hz, {turns} turns: a resting page strayed {stray}");
            assert!(step < 4f32.to_radians(), "{hz} Hz, {turns} turns: the frame turned {}° in a frame", step.to_degrees());
        }
    }
}

/// A shelf with its book in hand, stepped as the stage steps them: the row (its ends let go while the
/// book is open) and then the book, whose boards wait for it to come forward out of the row.
struct ShelfRun {
    row: Row,
    book: Book,
    now: f64,
    hz: f32,
}

impl ShelfRun {
    fn new(sel: usize, hz: f32) -> Self {
        let mut book = closed(40, 0, hz).book;
        book.set_open(false);
        Self { row: shelf(21, sel), book, now: 1000.0, hz }
    }

    fn frame(&mut self) {
        let dt = 1.0 / self.hz;
        self.now += f64::from(1000.0 * dt);
        self.row.free(self.book.is_open());
        self.row.update(dt, self.now);
        self.book.hold_open(self.row.lead() < 1.0);
        self.book.step(dt, self.now);
    }

    /// The book in hand as the stage places it: from its place in the row (x, z) to the open book's
    /// (the view's middle, z −25.75) by the boards' swing.
    fn pose(&self) -> (f32, f32) {
        let b = placed(&self.row)[self.row.selected];
        let t = self.book.cover_progress();
        (b.x + (0.11 - b.x) * t, b.z + (-25.75 - b.z) * t)
    }
}

#[test]
fn opening_from_the_shelf_comes_forward_then_opens_and_closing_steps_back_without_a_jump() {
    for hz in [30.0f32, 60.0, 144.0] {
        for sel in [10, 0, 20] {
            let mut r = ShelfRun::new(sel, hz);
            for _ in 0..(hz as usize) {
                r.frame();
            }
            let face = placed(&r.row)[sel];
            let off_centre = (face.x - 0.11).abs();
            assert_eq!(face.z, ROW_Z + 8.0);
            let ms = 1000.0 / hz;
            let tol = 2.0 * ms;
            r.book.set_open(true);
            let (mut t, mut prev) = (0.0f32, r.pose());
            let (mut lead_done, mut cover_from, mut cover_done, mut page_done) = (None, None, None, None);
            while page_done.is_none() && t < 4000.0 {
                r.frame();
                t += ms;
                let p = r.pose();
                // No jump: never faster than the swing (18 units over 980 ms, t²) plus the lead-in
                // (4.25 over 650 ms, eased in and out) and the row easing across.
                let (vx, vz) = ((p.0 - prev.0).abs() / (ms / 1000.0), (p.1 - prev.1).abs() / (ms / 1000.0));
                assert!(vz < 2.0 * 18.0 / 0.98 + 2.0 * 4.25 / 0.65 + 1.0, "{hz} Hz, book {sel}: z {vz}/s at {t} ms");
                assert!(vx < 3.0 * off_centre.max(1.0) / 0.26, "{hz} Hz, book {sel}: x {vx}/s at {t} ms");
                prev = p;
                if lead_done.is_none() && r.row.lead() >= 1.0 {
                    lead_done = Some(t);
                }
                if cover_from.is_none() && r.book.cover_progress() > 0.0 {
                    cover_from = Some(t);
                    // By the time the boards swing the row has put the book in the middle of the view.
                    let x = placed(&r.row)[sel].x;
                    assert!((x - 0.11).abs() <= 0.06 * off_centre + 1e-3, "{hz} Hz, book {sel}: at {x} as it opens");
                    assert!((placed(&r.row)[sel].z - (ROW_Z + 8.0 + 4.25)).abs() < 1e-4);
                }
                if cover_done.is_none() && r.book.cover_progress() >= 1.0 {
                    cover_done = Some(t);
                }
                if page_done.is_none() && r.book.page_progress() >= 1.0 {
                    page_done = Some(t);
                }
            }
            // 650 ms forward, then the boards (980 ms) and the pages (900 ms from halfway).
            let (lead_done, cover_from, cover_done, page_done) = (lead_done.unwrap(), cover_from.unwrap(), cover_done.unwrap(), page_done.unwrap());
            assert!((lead_done - 650.0).abs() <= tol, "{hz} Hz: forward at {lead_done}");
            assert!(cover_from >= lead_done && cover_from - lead_done <= tol, "{hz} Hz: boards from {cover_from}");
            assert!((cover_done - lead_done - 980.0).abs() <= tol, "{hz} Hz: boards done at {cover_done}");
            assert!((page_done - lead_done - 980.0 * 0.5f32.sqrt() - 900.0).abs() <= 2.0 * tol, "{hz} Hz: pages done at {page_done}");
            for _ in 0..(hz as usize) {
                r.frame();
            }
            assert!((r.pose().0 - 0.11).abs() < 1e-3);
            // Closing: the boards shut and the book is back in the row (still forward) in about half a
            // second, holds there 1.88 s from the close, then steps back over 650 ms; the row's ends
            // hold it again.
            r.book.set_open(false);
            let (mut t, mut prev) = (0.0f32, r.pose());
            let (mut shut, mut back_from, mut back) = (None, None, None);
            while back.is_none() && t < 5000.0 {
                r.frame();
                t += ms;
                let p = r.pose();
                let (vx, vz) = ((p.0 - prev.0).abs() / (ms / 1000.0), (p.1 - prev.1).abs() / (ms / 1000.0));
                assert!(vz < 3.0 * 18.0 / 0.98 + 1.0, "{hz} Hz, book {sel}: closing z {vz}/s at {t} ms");
                assert!(vx < 3.0 * off_centre.max(1.0) / 0.26 + 3.0 * 0.11f32.max(off_centre) / 0.98, "{hz} Hz, book {sel}: closing x {vx}/s at {t} ms");
                prev = p;
                if shut.is_none() && r.book.cover_progress() < 0.05 {
                    shut = Some(t);
                }
                if back_from.is_none() && r.row.lead() < 1.0 {
                    back_from = Some(t);
                }
                if back.is_none() && r.row.lead() <= 0.0 {
                    back = Some(t);
                }
            }
            let (shut, back_from, back) = (shut.unwrap(), back_from.unwrap(), back.unwrap());
            assert!(shut < 650.0, "{hz} Hz: shut by {shut}");
            assert!((back_from - 1880.0).abs() <= tol, "{hz} Hz: steps back from {back_from}");
            assert!((back - 1880.0 - 650.0).abs() <= tol, "{hz} Hz: back at {back}");
            for _ in 0..(hz as usize) {
                r.frame();
            }
            let p = placed(&r.row)[sel];
            assert!((p.x - face.x).abs() < 1e-3 && p.z == face.z, "{hz} Hz, book {sel}: back at {p:?}, from {face:?}");
        }
    }
}

#[test]
fn a_book_shut_before_its_boards_swing_or_put_back_steps_back_at_once() {
    let mut r = ShelfRun::new(10, 60.0);
    r.frame();
    r.book.set_open(true);
    for _ in 0..20 {
        r.frame();
    }
    let part = r.row.lead();
    assert!(part > 0.0 && part < 1.0 && r.book.cover_progress() == 0.0);
    r.book.set_open(false);
    r.frame();
    assert!(r.row.lead() < part);
    for _ in 0..60 {
        r.frame();
    }
    assert_eq!(r.row.lead(), 0.0);
    // Opened and shut, then the next book picked while it waits: it steps back from then.
    r.book.set_open(true);
    for _ in 0..240 {
        r.frame();
    }
    r.book.set_open(false);
    for _ in 0..60 {
        r.frame();
    }
    assert_eq!(r.row.lead(), 1.0);
    let z0 = placed(&r.row)[10].z;
    r.row.select(11, r.now);
    let mut prev = z0;
    for _ in 0..60 {
        r.frame();
        let z = placed(&r.row)[10].z;
        // It turns spine-out as it goes (10 units back at a 0.2 s time constant) and steps back with it.
        assert!(z <= prev + 1e-4 && prev - z < 10.0 / 0.2 / 60.0 + 2.0 * 4.25 / 0.65 / 60.0, "{prev} → {z}");
        prev = z;
    }
    for _ in 0..120 {
        r.frame();
    }
    assert_eq!(placed(&r.row)[10].z, ROW_Z - 2.0);
}

#[test]
fn a_wheel_landing_exactly_on_a_step_back_takes_it_once_and_returns() {
    // Whole-pixel wheel deltas often sum to exactly a step's cost; going left, that left the row
    // giving the book back and taking it again forever.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut left = shelf(21, 10);
        left.wheel(-115.0, 1000.0);
        let mut right = shelf(21, 10);
        right.wheel(115.0, 1000.0);
        // Back the other way after landing exactly: the book goes back.
        let mut back = shelf(21, 10);
        back.wheel(-115.0, 1000.0);
        back.wheel(120.0, 1016.0);
        tx.send((left.selected, right.selected, back.selected)).ok();
    });
    let got = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("the wheel loop never ends");
    assert_eq!(got, (9, 11, 10));
}

/// Over a turn back of the first leaf (the cover, on a paperback): its bend half way over (the turn
/// of its tangent from spine to fore-edge, where it stands nearest upright) and its largest curl.
fn first_leaf_turn(binding: Binding) -> (f32, f32) {
    let mut r = Run::new(40, 1, 60.0);
    r.book.set_binding(binding);
    r.seconds(2.0);
    assert!(r.book.flip(-1));
    let (mut bend, mut upright, mut curl) = (0.0f32, f32::MAX, 0.0f32);
    for _ in 0..180 {
        r.frame();
        let l = r.leaf(0);
        let n = &l.nodes;
        let (a, b) = (n[1] - n[0], n[NODES - 1] - n[NODES - 2]);
        if (l.render_angle - 0.5 * PI).abs() < upright {
            (upright, bend) = ((l.render_angle - 0.5 * PI).abs(), a.angle_to(b).abs());
        }
        curl = curl.max(l.curl_uniforms.amount);
    }
    assert_eq!(r.book.split(), 0);
    (bend, curl)
}

#[test]
fn a_paperback_cover_turns_as_a_stiffer_leaf_and_curls_less() {
    let (case_bend, case_curl) = first_leaf_turn(Binding::Case);
    let (bend, curl) = first_leaf_turn(Binding::Paperback);
    assert!(case_bend > 0.2 && bend < 0.75 * case_bend, "bend {bend} against a page's {case_bend}");
    assert!(case_curl > 0.0 && (curl - COVER_CURL * case_curl).abs() < 0.05 * case_curl, "curl {curl} against a page's {case_curl}");
    // Its covers are its first and last leaves; a hardcover's are boards.
    let mut b = Book::new(40, 1, 0.8, Params::default());
    assert!(!b.paper_covers());
    b.set_binding(Binding::Paperback);
    assert!(b.paper_covers());
}

#[test]
fn a_paperbacks_pages_turn_as_a_hardcovers() {
    // Leaves other than the covers pose exactly as a hardcover's.
    for binding in [Binding::Case, Binding::Paperback] {
        let mut r = Run::new(40, 10, 60.0);
        r.book.set_binding(binding);
        r.seconds(1.0);
        r.book.flip(1);
        r.seconds(0.3);
        let mut c = Run::new(40, 10, 60.0);
        c.seconds(1.0);
        c.book.flip(1);
        c.seconds(0.3);
        assert_eq!(r.leaf(10).nodes, c.leaf(10).nodes, "{binding:?}");
    }
}

#[test]
fn a_thread_bound_books_paper_cover_turns_softer_than_a_paperbacks() {
    let (case_bend, case_curl) = first_leaf_turn(Binding::Case);
    let (card_bend, _) = first_leaf_turn(Binding::Paperback);
    let (bend, curl) = first_leaf_turn(Binding::Stab);
    // Paper, not card: it bends more than a paperback's cover, a little less than a page.
    assert!(bend > card_bend * 1.3 && bend < case_bend && bend > 0.6 * case_bend, "bend {bend}: card {card_bend}, a page {case_bend}");
    assert!((curl - STAB_COVER_CURL * case_curl).abs() < 0.05 * case_curl, "curl {curl} against a page's {case_curl}");
    // No boards: its covers are its first and last leaves.
    let mut b = Book::new(40, 1, 0.8, Params::default());
    b.set_binding(Binding::Stab);
    assert!(b.paper_covers());
    // Turned and at rest, the cover lies on its stack as a page does, and a paperback's card too.
    let rest = |binding: Binding| {
        let mut r = Run::new(40, 1, 60.0);
        r.book.set_binding(binding);
        r.seconds(2.0);
        r.leaf(0).nodes
    };
    assert_eq!(rest(Binding::Stab), rest(Binding::Case));
    assert_eq!(rest(Binding::Paperback), rest(Binding::Case));
}

#[test]
fn a_thread_bound_books_pages_turn_as_a_hardcovers() {
    // Its leaves between the covers pose exactly as a hardcover's, at any frame rate.
    for hz in [30.0, 60.0, 144.0] {
        let run = |binding: Binding| {
            let mut r = Run::new(60, 20, hz);
            r.book.set_binding(binding);
            r.seconds(1.0);
            r.book.flip(1);
            r.seconds(0.3);
            r.leaf(20).nodes
        };
        assert_eq!(run(Binding::Stab), run(Binding::Case), "{hz} Hz");
    }
}

/// A spiral book of `leaves`, open at `split`, stepped at `hz`.
fn spiral(leaves: usize, split: usize, hz: f32) -> Run {
    let mut r = Run::new(leaves, split, hz);
    r.book.set_binding(Binding::Spiral);
    r.book.set_bound(Some(&SPIRAL));
    r.seconds(1.0);
    r
}

#[test]
fn a_spiral_leaf_turns_flat_round_the_coil_with_no_gutter_curve() {
    let mut r = spiral(30, 10, 60.0);
    assert!(r.book.flip(1));
    for _ in 0..40 {
        r.frame();
        for l in r.book.live() {
            let d = (l.nodes[NODES - 1] - l.nodes[0]).normalize();
            for p in &l.nodes {
                assert!((*p - l.nodes[0]).perp_dot(d).abs() < 1e-3, "leaf {} bends", l.leaf);
            }
        }
    }
    r.settle(5.0);
    assert_eq!(r.book.split(), 11);
    // Open, the two sides lie level in the world (the page frame's turn taken back), a gap between them
    // where the coil is.
    let (l, rt) = (r.book.block(0), r.book.block(1));
    let yaw = r.book.frame_yaw();
    let level = |a: Vec2, b: Vec2| (b - a).to_angle() + yaw;
    assert!(level(rt.layers[0][0], rt.layers[0][BLOCK_NODES - 1]).abs() < 1e-3);
    assert!((level(l.layers[0][0], l.layers[0][BLOCK_NODES - 1]).abs() - PI).abs() < 1e-3);
    let gap = (rt.layers[0][0] - l.layers[0][0]).length();
    assert!(gap > 0.5, "gap {gap}");
}

#[test]
fn a_spiral_folds_its_left_side_all_the_way_round_behind_and_back_at_any_frame_rate() {
    for hz in [30.0, 60.0, 144.0] {
        let mut r = spiral(30, 10, hz);
        assert!(r.book.set_folded(true));
        let t = r.settle(5.0);
        assert!((0.3..2.0).contains(&t), "{hz} Hz: {t} s");
        assert_eq!(r.book.fold(), (1.0, true));
        // The left side lies behind the right-hand stack, under its bottom, turned right round.
        let (l, rt) = (r.book.block(0), r.book.block(1));
        // In the world, where the page frame's turn is taken back.
        let rot = Vec2::from_angle(r.book.frame_yaw());
        let up = |p: &Vec2| rot.rotate(*p).y;
        let bottom = rt.layers[2].iter().map(up).fold(f32::MAX, f32::min);
        let top = l.layers.iter().flatten().filter(|p| rot.rotate(**p).x > 1.0).map(up).fold(f32::MIN, f32::max);
        assert!(top < bottom, "{hz} Hz: folded side reaches {top}, the right stack's bottom is {bottom}");
        // Turning on lays the leaf round behind with the rest.
        assert!(r.book.flip(1));
        r.settle(5.0);
        assert_eq!(r.book.split(), 11);
        let rot = Vec2::from_angle(r.book.frame_yaw());
        assert!(r.book.live().iter().filter(|x| x.leaf < 11).all(|x| rot.rotate(x.nodes[NODES - 1]).x > 1.0));
        assert!(r.book.set_folded(false));
        r.settle(5.0);
        assert_eq!(r.book.fold(), (0.0, false));
        // A hardcover doesn't fold.
        let mut c = Run::new(30, 10, hz);
        assert!(!c.book.set_folded(true));
    }
}

#[test]
fn a_board_books_card_leaves_turn_flat_and_uncurled_about_the_spine_keeping_their_thickness() {
    let mut r = Run::new(10, 4, 60.0);
    r.book.set_binding(Binding::Board);
    r.book.set_bound(Some(&BOARDS));
    r.seconds(1.0);
    assert!(!r.book.paper_covers());
    assert!(!r.book.set_folded(true));
    assert!(r.book.flip(1));
    for _ in 0..30 {
        r.frame();
        for l in r.book.live() {
            assert_eq!(l.curl_uniforms.amount, 0.0);
            let d = (l.nodes[NODES - 1] - l.nodes[0]).normalize();
            assert!(l.nodes.iter().all(|p| (*p - l.nodes[0]).perp_dot(d).abs() < 1e-3));
            // Turning about the spine itself: no gap, no coil.
            assert!(l.nodes[0].length() < 1.5);
        }
    }
    r.settle(5.0);
    // At rest, the leaves lie level in the world a leaf's thickness apart.
    let rot = Vec2::from_angle(r.book.frame_yaw());
    let mut right: Vec<f32> = r.book.live().iter().filter(|l| l.leaf >= r.book.split()).map(|l| rot.rotate(l.nodes[NODES / 2]).y).collect();
    right.sort_by(f32::total_cmp);
    for w in right.windows(2) {
        assert!((w[1] - w[0] - r.book.leaf_step()).abs() < 1e-3, "{right:?}");
    }
}

#[test]
fn an_accordions_leaves_turn_flat_about_the_spine_fold_curl_under_the_hand_and_its_boards_stay_rigid() {
    for hz in [30.0, 60.0, 144.0] {
        let mut r = Run::new(12, 1, hz);
        r.book.set_binding(Binding::Accordion);
        r.book.set_bound(Some(&ACCORDION));
        r.seconds(1.0);
        // Its boards are its first and last leaves; nothing folds round behind.
        assert!(r.book.paper_covers());
        assert!(!r.book.set_folded(true));
        // A page under the hand curls, as paper does; the board beside it never does.
        r.book.set_hover(Some(Hover { ndc: Vec2::new(0.5, 0.0), hit: Some(Hit { left: false, u: 0.9, v: 0.5, edge: None }) }));
        r.seconds(1.0);
        assert!(r.leaf(1).curl_uniforms.amount > 0.5, "{hz} Hz: {}", r.leaf(1).curl_uniforms.amount);
        r.book.set_hover(None);
        r.settle(12.0);
        // The front board turns over rigidly about the fold at the spine, uncurled.
        assert!(r.book.flip(-1));
        for _ in 0..(hz as usize / 2) {
            r.frame();
            for l in r.book.live() {
                let d = (l.nodes[NODES - 1] - l.nodes[0]).normalize();
                assert!(l.nodes.iter().all(|p| (*p - l.nodes[0]).perp_dot(d).abs() < 1e-3), "{hz} Hz: leaf {} bends", l.leaf);
                assert!(l.nodes[0].length() < 1.5, "{hz} Hz: no gap at the fold");
                if l.leaf == 0 {
                    assert_eq!(l.curl_uniforms.amount, 0.0);
                }
            }
        }
        r.settle(6.0);
        assert_eq!(r.book.split(), 0);
        assert!(r.book.flip(1));
        r.settle(6.0);
        // At rest, the leaves lie level in the world a leaf's thickness apart, as the folded strip does.
        let rot = Vec2::from_angle(r.book.frame_yaw());
        let mut right: Vec<f32> = r.book.live().iter().filter(|l| l.leaf >= r.book.split()).map(|l| rot.rotate(l.nodes[NODES / 2]).y).collect();
        right.sort_by(f32::total_cmp);
        for w in right.windows(2) {
            assert!((w[1] - w[0] - r.book.leaf_step()).abs() < 1e-3, "{hz} Hz: {right:?}");
        }
    }
}

/// How far a cover's middle line strays from the straight line between its hinge's end and its edge.
fn bow(c: &Cover) -> f32 {
    let mid: Vec<Vec2> = c.inner.iter().zip(&c.outer).map(|(a, b)| 0.5 * (*a + *b)).collect();
    let (a, b) = (mid[c.hinge_end], mid[COVER_NODES - 1]);
    let d = (b - a).normalize_or(Vec2::X);
    mid[c.hinge_end..].iter().map(|p| (*p - a).perp_dot(d).abs()).fold(0.0, f32::max)
}

#[test]
fn limp_covers_lie_open_as_boards_do_and_bow_where_a_board_swings_stiff() {
    let shut = |bound: Option<&'static dyn Bound>, flap: f32| {
        let mut b = Book::new(60, 1, 1.0, Params::default());
        b.set_bound(bound);
        b.set_instant(true);
        b.set_open(false);
        b.set_flaps(flap, 0.0);
        b.step(1.0 / 60.0, 16.0);
        b
    };
    // Swung in the hand: a board stays straight past its joint, limp leather bows along its length,
    // its edge turned as far round as the board (lagging behind it, as a flexing sheet's does).
    let (board, limp) = (shut(None, 0.4), shut(Some(&LIMP), 0.4));
    assert!(bow(board.cover(0)) < 1e-3, "{}", bow(board.cover(0)));
    assert!(bow(limp.cover(0)) > 0.3, "{}", bow(limp.cover(0)));
    let edge = |b: &Book| {
        let c = b.cover(0);
        (c.outer[COVER_NODES - 1] - c.outer[COVER_NODES - 2]).to_angle()
    };
    assert!((edge(&board) - edge(&limp)).abs() < 1e-3, "{} {}", edge(&board), edge(&limp));
    assert!(limp.cover(0).outer[COVER_NODES - 1].y < board.cover(0).outer[COVER_NODES - 1].y);
    // Leather is thinner than board, and lies as close on the block.
    let c = limp.cover(0);
    assert!(((c.outer[8] - c.inner[8]).length() - LEATHER).abs() < 1e-4);
    assert!((c.inner[0].y - board.cover(0).inner[0].y).abs() < 1e-4);
    // Open, its covers lie under the blocks as boards do; only the edge past the block droops back.
    let mut open = Book::new(60, 20, 1.0, Params::default());
    open.set_bound(Some(&LIMP));
    let mut plain = Book::new(60, 20, 1.0, Params::default());
    for _ in 0..240 {
        open.step(1.0 / 60.0, 16.0);
        plain.step(1.0 / 60.0, 16.0);
    }
    for side in 0..2 {
        // The leather's point at the block's fore-edge, and the board's edge a little past it.
        let (l, p) = (open.cover(side).inner[13], plain.cover(side).inner[COVER_NODES - 1]);
        assert!((l - p).length() < 0.6, "{side}: {l} {p}");
    }
}

#[test]
fn a_yapp_folds_round_the_fore_edge_shut_and_relaxes_open() {
    let mut shut = Book::new(60, 1, 1.0, Params::default());
    shut.set_bound(Some(&YAPP));
    shut.set_instant(true);
    shut.set_open(false);
    shut.step(1.0 / 60.0, 16.0);
    let half = shut.stack_half();
    // Shut, each cover's edge has turned in past the block's fore-edge toward the other's.
    for side in 0..2 {
        let e = shut.cover(side).outer[COVER_NODES - 1];
        assert!(e.x > PAGE_WIDTH && e.y.abs() < 0.5 * half, "{side}: {e}");
    }
    // Open, the fold relaxes: the edges stand further off the block's plane.
    let mut open = Book::new(60, 20, 1.0, Params::default());
    open.set_bound(Some(&YAPP));
    for _ in 0..240 {
        open.step(1.0 / 60.0, 16.0);
    }
    let turn = |c: &Cover| (c.outer[COVER_NODES - 1] - c.outer[COVER_NODES - 3]).angle_to(c.outer[11] - c.outer[6]).abs();
    assert!(turn(open.cover(1)) < turn(shut.cover(1)) - 0.3, "{} {}", turn(open.cover(1)), turn(shut.cover(1)));
}

#[test]
fn vellum_bends_less_as_it_turns_and_curls_less_than_paper() {
    let turning = |stock: [f32; 2]| {
        let mut b = Book::new(40, 10, 1.0, Params::default());
        b.set_stock(stock);
        b.flip(1);
        for _ in 0..20 {
            b.step(1.0 / 60.0, 16.0);
        }
        b.live().iter().find(|l| l.angle > 0.3 && l.angle < 2.8).expect("a leaf in the air").clone()
    };
    let (paper, vellum) = (turning([1.0, 1.0]), turning(VELLUM));
    // The same turn (its angle), drawn with a smaller sweep (as a paperback's cover is), the page's
    // length kept; and half the curl.
    assert!((paper.angle - vellum.angle).abs() < 1e-6 && paper.nodes != vellum.nodes);
    assert!((length(&vellum.nodes) - length(&paper.nodes)).abs() < 1e-3);
    assert!((vellum.curl_uniforms.amount - VELLUM[1] * paper.curl_uniforms.amount).abs() < 1e-5);
    // Paper's stock is exactly a page's.
    let mut b = Book::new(40, 10, 1.0, Params::default());
    let before = b.live()[3].nodes;
    b.set_stock([1.0, 1.0]);
    assert_eq!(b.live()[3].nodes, before);
}

/// One frame of a row's trace: whether it was still moving, the book in hand, and what it drew (each
/// book's x, z and turn, then the tilt's yaw and pitch, the lead and the row's offset).
struct RowFrame {
    moving: bool,
    selected: usize,
    values: Vec<f32>,
}

/// A fixed script of input through a row (keys, a sideways wheel, a mouse drag and fling, a click, the
/// hover and the pointer's tilt, opening and shutting), every frame. `pace` is 1 (more runs the row's
/// own clock fast by as much). `jitter` is 0, or a seed that moves each frame's step by up to two units
/// in the last place and the row's offset by up to four, either way: rougher than what another
/// platform's `exp` and `powf` do to them, which is a last bit of some of their results.
fn row_trace(hz: f32, pace: f32, jitter: u32) -> Vec<RowFrame> {
    let mut row = shelf(21, 10);
    let mut now = 1000.0;
    let dt = pace / hz;
    let mut out = Vec::new();
    let mut trace = Vec::new();
    let mut noise = jitter;
    let mut ulps = |v: f32, most: u32| {
        if jitter == 0 || v == 0.0 {
            return v;
        }
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        f32::from_bits(v.to_bits().wrapping_add_signed((noise % (2 * most + 1)) as i32 - most as i32))
    };
    let mut frames = |row: &mut Row, now: &mut f64, s: f32, trace: &mut Vec<RowFrame>| {
        for _ in 0..(s * hz).round() as usize {
            *now += 1000.0 / f64::from(hz);
            let moving = row.update(ulps(dt, 2), *now);
            row.layout(&mut out);
            let mut values: Vec<f32> = out.iter().flat_map(|b| [b.x, b.z, b.turn]).collect();
            let (yaw, pitch) = row.tilt();
            values.extend([yaw, pitch, row.lead(), row.offset]);
            trace.push(RowFrame { moving, selected: row.selected, values });
            row.offset = ulps(row.offset, 4);
        }
    };
    frames(&mut row, &mut now, 1.5, &mut trace);
    for dir in [1, 1, 1, -1, 1] {
        row.step(dir, false);
        frames(&mut row, &mut now, 0.1, &mut trace);
    }
    frames(&mut row, &mut now, 1.0, &mut trace);
    for k in 0..40 {
        now += 12.0;
        row.wheel(if k < 30 { 14.0 } else { 14.0 * 0.85f32.powi(k - 29) }, now);
        frames(&mut row, &mut now, 0.0 + 1.0 / hz, &mut trace);
    }
    frames(&mut row, &mut now, 1.0, &mut trace);
    row.press(600.0, 400.0, now, false);
    for k in 0..12 {
        now += 10.0;
        row.drag(600.0 - 22.0 * k as f32, 400.0 + k as f32, now);
        frames(&mut row, &mut now, 1.0 / hz, &mut trace);
    }
    row.release(now);
    frames(&mut row, &mut now, 1.2, &mut trace);
    row.select(3, now);
    frames(&mut row, &mut now, 0.5, &mut trace);
    row.hover(Some(5));
    row.pointer(0.4, -0.3);
    frames(&mut row, &mut now, 0.6, &mut trace);
    row.hover(None);
    row.free(true);
    frames(&mut row, &mut now, 1.0, &mut trace);
    row.free(false);
    frames(&mut row, &mut now, 3.0, &mut trace);
    row.free(true);
    frames(&mut row, &mut now, 0.3, &mut trace);
    row.free(false);
    frames(&mut row, &mut now, 3.0, &mut trace);
    trace
}

/// A trace hashed bit for bit (FNV-1a): every frame's moving flag, places, tilt, selection, lead and
/// offset, in the order they were first recorded in.
fn row_hash(trace: &[RowFrame]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: u32| {
        for b in v.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for f in trace {
        let n = f.values.len() - 4;
        mix(u32::from(f.moving));
        f.values[..n + 2].iter().for_each(|v| mix(v.to_bits()));
        mix(f.selected as u32);
        f.values[n + 2..].iter().for_each(|v| mix(v.to_bits()));
    }
    h
}

/// A frame of a trace in brief: the book in hand and the seven numbers `ROW_MARKS` names.
type RowMark = (usize, [f32; 7]);

const ROW_MARKS: [&str; 7] =
    ["offset", "lead", "tilt's yaw", "tilt's pitch", "parting (the books' x less the offset, summed)", "books' z, summed", "books' turns, summed"];

/// How near each of a checkpoint's numbers must be to the recorded one (world units for the offset, the
/// parting and z; radians for the tilt). One platform's `exp` and `powf` differ from another's in the
/// last bit of some results, and the row is damped, so those bits never grow: run through correctly
/// rounded ones (which gives the hash CI's Linux machine had at 30 Hz) no checkpoint moved by more
/// than 1e-7, and the jitter, far rougher, moved none by 2e-4. What a last bit can do is bring on a
/// frame sooner or later the snap that ends each motion, and a snap is no larger than its threshold:
/// 1e-3 for the offset and for a pop (3.8e-3 of z), 1e-4 for a book's turn (1.3e-2 of parting at the
/// worst, at the row's end; 2e-3 of z), 1e-5 for the tilt, and none for the lead, a plain clock. Each
/// of these is two to four times its threshold's worth. Of the changes tried against them, a fiftieth
/// more or less to one of the row's rates and a two hundredth to one of its sizes each went past one
/// (where the script reaches that rate or size at all: it never comes to an end of the row).
const ROW_NEAR: [f32; 7] = [4e-3, 5e-4, 4e-5, 4e-5, 3e-2, 1.5e-2, 1e-3];

fn row_brief(f: &RowFrame) -> RowMark {
    let n = f.values.len() - 4;
    let offset = f.values[n + 3];
    let sum = |k: usize, less: f32| f.values[..n].iter().skip(k).step_by(3).map(|v| f64::from(v - less)).sum::<f64>() as f32;
    (f.selected, [offset, f.values[n + 2], f.values[n], f.values[n + 1], sum(0, offset), sum(1, 0.0), sum(2, 0.0)])
}

/// A trace's checkpoints: every half second of it, and its last frame.
fn row_marks(trace: &[RowFrame], hz: f32) -> Vec<RowMark> {
    let every = (0.5 * hz).round() as usize;
    let last = trace.len() - 1;
    (every - 1..last).step_by(every).chain([last]).map(|i| row_brief(&trace[i])).collect()
}

/// A row's trace as it was recorded at one frame rate: its hash bit for bit (on an Apple silicon Mac),
/// the frames it was moving for, and its checkpoints.
struct RowGolden {
    hz: f32,
    hash: u64,
    moving: usize,
    marks: &'static [RowMark],
}

/// How a trace has left the recorded one, if it has: a checkpoint's book in hand is another, one of its
/// numbers is further off than `ROW_NEAR`, the row was moving for a twentieth of a second more or less
/// in all (each motion's last frame may come one sooner or later), or it never came to rest.
fn row_differs(trace: &[RowFrame], want: &RowGolden) -> Option<String> {
    let got = row_marks(trace, want.hz);
    if got.len() != want.marks.len() {
        return Some(format!("{} checkpoints, {} recorded", got.len(), want.marks.len()));
    }
    for (i, (g, w)) in got.iter().zip(want.marks).enumerate() {
        if g.0 != w.0 {
            return Some(format!("checkpoint {i}: book {} is in hand, {} recorded", g.0, w.0));
        }
        for ((g, w), (near, name)) in g.1.iter().zip(w.1).zip(ROW_NEAR.iter().zip(ROW_MARKS)) {
            let off = (g - w).abs();
            if !off.is_finite() || off > *near {
                return Some(format!("checkpoint {i}: the {name} is {g}, {w} recorded ({off:e} off, {near:e} allowed)"));
            }
        }
    }
    let moving = trace.iter().filter(|f| f.moving).count();
    if moving.abs_diff(want.moving) > (0.05 * want.hz).round() as usize {
        return Some(format!("moving for {moving} frames, {} recorded", want.moving));
    }
    trace.last().is_some_and(|f| f.moving).then(|| "still moving at its end".to_owned())
}

const ROW_GOLDEN: [RowGolden; 3] = [
    RowGolden {
        hz: 30.0,
        hash: 0xf358_95e4_0316_8c9e,
        moving: 361,
        marks: &[
            (10, [-32.115, 0.0, 0.0, 0.0, 681.125, -1118.75, 1.0]),
            (10, [-32.115, 0.0, 0.0, 0.0, 681.125, -1118.75, 1.0]),
            (10, [-32.115, 0.0, 0.0, 0.0, 681.125, -1118.75, 1.0]),
            (11, [-36.554333, 0.0, 0.0, 0.0, 666.282, -1118.75, 0.65382177]),
            (12, [-38.763454, 0.0, 0.0, 0.0, 656.1712, -1118.75, 0.91282815]),
            (12, [-39.02928, 0.0, 0.0, 0.0, 655.34125, -1118.75, 0.99206454]),
            (13, [-42.124977, 0.0, 0.0, 0.0, 641.28326, -1118.75, 0.9383581]),
            (13, [-42.608063, 0.0, 0.0, 0.0, 639.9815, -1118.75, 0.87080294]),
            (13, [-41.9275, 0.0, 0.0, 0.0, 640.7585, -1118.75, 0.98585415]),
            (13, [-41.9275, 0.0, 0.0, 0.0, 640.8315, -1118.75, 0.99880046]),
            (14, [-44.441742, 0.0, 0.0, 0.0, 636.975, -1118.75, 0.6600627]),
            (17, [-50.3545, 0.0, 0.0, 0.0, 590.4934, -1118.75, 0.8069005]),
            (17, [-50.3545, 0.0, 0.0, 0.0, 587.39874, -1118.75, 0.981572]),
            (3, [-49.85131, 0.0, 0.0, 0.0, 594.9059, -1118.75, 0.7943093]),
            (3, [-15.0755005, 0.0, 0.0037451466, 0.0017555375, 754.2915, -1116.9108, 0.49248114]),
            (3, [-15.0755005, 0.0, 0.014341487, 0.006722571, 768.2773, -1114.983, 0.9434241]),
            (3, [-10.342235, 0.71794873, 0.015775546, 0.0073947865, 769.4528, -1115.1407, 0.99557]),
            (3, [-9.679692, 1.0, 0.015969625, 0.007485761, 769.528, -1114.5, 1.0]),
            (3, [-14.386616, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.048333, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.074652, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.0755005, 0.84615386, 0.016, 0.0075000003, 769.528, -1114.7012, 1.0]),
            (3, [-15.0755005, 0.076923124, 0.016, 0.0075000003, 769.528, -1118.6997, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-12.326727, 0.20512822, 0.016, 0.0075000003, 769.528, -1118.3923, 1.0]),
            (3, [-14.904634, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.069436, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.075318, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
        ],
    },
    RowGolden {
        hz: 60.0,
        hash: 0x246e_a857_0f5a_a0c6,
        moving: 671,
        marks: &[
            (10, [-32.115, 0.0, 0.0, 0.0, 681.125, -1118.75, 1.0]),
            (10, [-32.115, 0.0, 0.0, 0.0, 681.125, -1118.75, 1.0]),
            (10, [-32.115, 0.0, 0.0, 0.0, 681.125, -1118.75, 1.0]),
            (11, [-36.55402, 0.0, 0.0, 0.0, 666.282, -1118.75, 0.65382177]),
            (12, [-38.763157, 0.0, 0.0, 0.0, 656.1712, -1118.75, 0.91282815]),
            (12, [-39.029263, 0.0, 0.0, 0.0, 655.34125, -1118.75, 0.99206465]),
            (13, [-42.555008, 0.0, 0.0, 0.0, 640.32764, -1118.75, 0.8883784]),
            (13, [-41.9275, 0.0, 0.0, 0.0, 640.7495, -1118.75, 0.98429483]),
            (13, [-41.9275, 0.0, 0.0, 0.0, 640.83075, -1118.75, 0.9986651]),
            (18, [-49.75279, 0.0, 0.0, 0.0, 595.5338, -1118.75, 0.56994164]),
            (18, [-49.7545, 0.0, 0.0, 0.0, 584.18524, -1118.75, 0.9583415]),
            (18, [-49.7545, 0.0, 0.0, 0.0, 583.3663, -1118.75, 0.99646455]),
            (3, [-17.504107, 0.0, 0.0, 0.0, 720.91345, -1118.75, 0.29217494]),
            (3, [-15.0755005, 0.0, 0.01317289, 0.0061747916, 767.35205, -1115.0197, 0.8956508]),
            (3, [-11.145686, 0.51282054, 0.015617391, 0.0073206527, 769.3725, -1116.3829, 0.9911234]),
            (3, [-9.719163, 1.0, 0.015948221, 0.007475728, 769.52563, -1114.5, 0.9996474]),
            (3, [-13.584489, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.008901, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.073327, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.0755005, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.0755005, 0.28205132, 0.016, 0.0075000003, 769.528, -1118.0739, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-11.294402, 0.41025642, 0.016, 0.0075000003, 769.528, -1117.3193, 1.0]),
            (3, [-14.682217, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.060353, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.075031, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
        ],
    },
    RowGolden {
        hz: 144.0,
        hash: 0x00c2_c97c_a466_3202,
        moving: 1536,
        marks: &[
            (10, [-32.115, 0.0, 0.0, 0.0, 681.125, -1118.75, 1.0]),
            (10, [-32.115, 0.0, 0.0, 0.0, 681.125, -1118.75, 1.0]),
            (10, [-32.115, 0.0, 0.0, 0.0, 681.125, -1118.75, 1.0]),
            (12, [-35.888424, 0.0, 0.0, 0.0, 664.372, -1118.75, 0.5997998]),
            (12, [-38.775745, 0.0, 0.0, 0.0, 656.0144, -1118.75, 0.92803365]),
            (12, [-39.06315, 0.0, 0.0, 0.0, 655.3123, -1118.75, 0.9911844]),
            (13, [-41.9275, 0.0, 0.0, 0.0, 640.7667, -1118.75, 0.97376937]),
            (13, [-41.9275, 0.0, 0.0, 0.0, 640.83215, -1118.75, 0.9977612]),
            (19, [-49.95446, 0.0, 0.0, 0.0, 586.90906, -1118.75, 0.50731546]),
            (19, [-49.9545, 0.0, 0.0, 0.0, 568.98694, -1118.75, 0.9464365]),
            (19, [-49.9545, 0.0, 0.0, 0.0, 567.58905, -1118.75, 0.99542904]),
            (3, [-16.701447, 0.0, 0.0, 0.0, 723.3053, -1118.75, 0.29853296]),
            (3, [-15.0755005, 0.0, 0.013369875, 0.0062671294, 767.08215, -1115.0114, 0.8991251]),
            (3, [-10.980219, 0.54487216, 0.015644053, 0.00733315, 769.36285, -1116.1515, 0.9916308]),
            (3, [-9.710339, 1.0, 0.015951827, 0.0074774195, 769.52405, -1114.5, 0.9995664]),
            (3, [-13.749651, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.017716, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.073633, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.0755005, 1.0, 0.016, 0.0075000003, 769.528, -1114.5, 1.0]),
            (3, [-15.0755005, 0.26281953, 0.016, 0.0075000003, 769.528, -1118.1628, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-11.352779, 0.3739318, 0.016, 0.0075000003, 769.528, -1117.5615, 1.0]),
            (3, [-14.733459, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.062551, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.075104, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
            (3, [-15.0755005, 0.0, 0.016, 0.0075000003, 769.528, -1118.75, 1.0]),
        ],
    },
];

#[test]
fn the_rows_golden_trace_is_unchanged() {
    // Recorded from the row before the shelf's scenes were added (8883d80), and again when the hint at
    // its start was taken out (the trace rests where the hint ran: its other steps are as they were).
    // Held near on every platform; bit for bit in the test below.
    for want in &ROW_GOLDEN {
        if let Some(how) = row_differs(&row_trace(want.hz, 1.0, 0), want) {
            panic!("{} Hz: {how}", want.hz);
        }
    }
}

#[test]
#[cfg_attr(not(all(target_os = "macos", target_arch = "aarch64")), ignore = "bit for bit only where it was recorded: an Apple silicon Mac's maths library")]
fn the_rows_golden_trace_is_unchanged_bit_for_bit_where_it_was_recorded() {
    // Should this fail while the test above passes, only last bits have moved (the maths library's, or
    // an operation's order): `record_the_rows_golden_trace` prints the trace to record anew.
    for want in &ROW_GOLDEN {
        let got = row_hash(&row_trace(want.hz, 1.0, 0));
        assert_eq!(got, want.hash, "{} Hz: {got:#018x}", want.hz);
    }
}

#[test]
fn the_rows_golden_trace_holds_through_last_bits_and_not_through_a_small_change() {
    for want in &ROW_GOLDEN {
        // Last bits moved every frame: no hash survives it, and every checkpoint does.
        let plain = row_hash(&row_trace(want.hz, 1.0, 0));
        for seed in 1..=16u32 {
            let trace = row_trace(want.hz, 1.0, seed.wrapping_mul(2_654_435_761) | 1);
            assert_ne!(row_hash(&trace), plain, "{} Hz, seed {seed}", want.hz);
            assert_eq!(row_differs(&trace, want), None, "{} Hz, seed {seed}", want.hz);
        }
        // The row's own clock half a percent fast, or slow: caught.
        for pace in [1.005, 0.995] {
            assert!(row_differs(&row_trace(want.hz, pace, 0), want).is_some(), "{} Hz at {pace} of its pace", want.hz);
        }
    }
}

#[test]
#[ignore = "prints the row's trace, to record it anew: cargo test -p books3d-sim record_the_rows -- --ignored --nocapture"]
fn record_the_rows_golden_trace() {
    println!("const ROW_GOLDEN: [RowGolden; 3] = [");
    for hz in [30.0, 60.0, 144.0] {
        let trace = row_trace(hz, 1.0, 0);
        let (hash, moving) = (row_hash(&trace), trace.iter().filter(|f| f.moving).count());
        let hash = [48, 32, 16, 0].map(|by| format!("{:04x}", (hash >> by) & 0xffff)).join("_");
        println!("    RowGolden {{ hz: {hz:?}, hash: 0x{hash}, moving: {moving}, marks: &{:?} }},", row_marks(&trace, hz));
    }
    println!("];");
}

#[test]
fn a_row_on_its_own_track_steps_along_it_and_without_ends_centres_every_book() {
    // Slots of a scene's own (piles: a wide gap every third book), no ends holding the row.
    let slots: Vec<f32> = (0..9).map(|i| i as f32 * 3.0 + (i / 3) as f32 * 6.0).collect();
    let mut row = Row::new(vec![2.0; 9], 0).with_slots(slots.clone()).with_ends(false).with_lead_s(1.0);
    row.view(16.75 * 1.6, 0.11, 800.0 / 33.5);
    let mut now = 1000.0;
    for (i, slot) in slots.iter().enumerate().skip(1) {
        row.step(1, false);
        row_for(&mut row, &mut now, 2.0);
        assert_eq!(row.selected, i);
        // The selected book stands in the middle, at either end too.
        assert!((placed(&row)[i].x - 0.11).abs() < 1e-3, "{i}");
        assert!((row.offset + slot - 0.11).abs() < 1e-3);
    }
    // The lead takes its own time: half way at 0.5 s of 1 s.
    row.free(true);
    row_for(&mut row, &mut now, 0.5);
    assert!((row.lead() - 0.5).abs() < 0.02, "{}", row.lead());
    row_for(&mut row, &mut now, 0.6);
    assert_eq!(row.lead(), 1.0);
    let p = placed(&row)[8];
    assert_eq!((p.lead, p.share, p.pop), (1.0, 1.0, 0.0));
}

#[test]
fn the_scenes_critical_spring_lands_without_overshoot_at_any_frame_rate() {
    for hz in [30.0f32, 60.0, 144.0] {
        let (mut x, mut v) = (1.0f32, 0.0f32);
        let mut frames = 0;
        while scenes::critical(&mut x, &mut v, 0.0, 14.0, 1.0 / hz) {
            assert!(x >= 0.0, "{hz}: {x}");
            frames += 1;
            assert!(frames < 10 * hz as usize);
        }
        assert_eq!((x, v), (0.0, 0.0));
        // About the same time at each rate.
        let t = frames as f32 / hz;
        assert!((0.6..1.4).contains(&t), "{hz}: {t}");
    }
}

#[test]
fn a_scene_carries_a_book_exactly_into_the_rows_stance() {
    let b = Shelved { x: 0.11, z: ROW_Z + FACE_Z + LEAD, turn: 1.0, lead: 1.0, pop: 0.0, share: 1.0 };
    let own = scenes::Placed { at: glam::Vec3::new(9.0, 4.0, -60.0), frame: glam::Quat::from_rotation_z(1.2), turn: 0.0, pick: true, seat: 0.0 };
    let s = scenes::stance(&b);
    assert_eq!(s.at, glam::Vec3::new(0.11, ROW_Y, ROW_Z + FACE_Z + LEAD));
    assert_eq!(scenes::carry(own, s, 1.0), s);
    assert_eq!(scenes::carry(own, s, 0.0), own);
    let half = scenes::carry(own, s, 0.5);
    assert!(half.at.distance(own.at.lerp(s.at, 0.5)) < 1e-5 && (half.turn - 0.5).abs() < 1e-6 && (half.seat - 0.5).abs() < 1e-6);
    assert!((-1.0..=1.0).contains(&scenes::jitter(7, 3)) && scenes::jitter(7, 3) != scenes::jitter(8, 3));
}

/// A stack and its row, driven as the stage drives them, every frame checked: no book into another
/// or into the board.
struct StackRun {
    stack: scenes::stack::Stack,
    view: (f32, f32),
    dims: Vec<scenes::Dims>,
    drive: scenes::check::Drive,
    placed: Vec<scenes::Placed>,
    board: Vec<scenes::Slab>,
    frames: usize,
}

impl StackRun {
    fn new(dims: Vec<scenes::Dims>, selected: usize, view: (f32, f32), hz: f32) -> Self {
        let mut stack = scenes::stack::Stack::new(dims.clone());
        let zoom = stack.view(view.0, view.1, EYE);
        let widths: Vec<f32> = dims.iter().map(|d| d.width).collect();
        let mut row = Row::new(widths.clone(), selected).with_faces(widths).with_slots(stack.slots()).with_ends(false).with_lead_s(0.8);
        row.view(view.1 / zoom, EYE.x, 800.0 / (2.0 * view.1) * zoom);
        let board = stack.board();
        Self { stack, view, dims, drive: scenes::check::Drive::new(row, hz), placed: Vec::new(), board, frames: 0 }
    }

    /// The books' boxes and the board's now, in the piles' own frame.
    fn shot(&self) -> scenes::check::Shot {
        use scenes::check::Obb;
        let back = self.stack.world(&self.drive.shelved, EYE.x, EYE).inverse();
        let home = |mut o: Obb| {
            o.c = back.transform_point3(o.c);
            o.r = glam::Mat3::from(back.matrix3) * o.r;
            o
        };
        scenes::check::Shot {
            books: self.placed.iter().zip(&self.dims).map(|(p, d)| home(Obb::of_book(p, d))).collect(),
            scenery: self.board.iter().map(Obb::of_slab).collect(),
        }
    }

    fn run(&mut self, s: f32) {
        let (stack, placed, dims, board, frames) = (&self.stack, &mut self.placed, &self.dims, &self.board, &mut self.frames);
        let hz = self.drive.hz;
        let view = self.view;
        self.drive.run(s, &mut |row, shelved, _| {
            stack.place(shelved, EYE.x, EYE, placed);
            *frames += 1;
            let world = stack.world(shelved, EYE.x, EYE);
            let shot = scenes::check::Shot {
                books: placed.iter().zip(dims).map(|(p, d)| scenes::check::Obb::of_book(p, d)).collect(),
                scenery: board.iter().map(|s| scenes::check::Obb::of_slab(&s.moved(&world))).collect(),
            };
            let (deep, i, j) = scenes::check::worst(&shot);
            assert!(
                deep <= INTO,
                "{hz} Hz, frame {frames}: book {i} is {deep} into {j} (book {} in hand, lead {}; shares {:?}, turns {:?}, pops {:?})",
                row.selected,
                row.lead(),
                [i, j.min(placed.len() - 1)].map(|k| shelved[k].share),
                [i, j.min(placed.len() - 1)].map(|k| placed[k].turn),
                [i, j.min(placed.len() - 1)].map(|k| shelved[k].pop)
            );
            // The framing: while nothing comes out to open, every book and the board are inside the
            // view up and down; across too where the piles all show, and the pile in hand (at rest)
            // inside the mists where one does.
            if row.lead() > 0.0 {
                return;
            }
            let zoom = stack.scale(0.0);
            let unit = EYE.z - ROW_Z;
            let seen = |o: &scenes::check::Obb| {
                o.corners().iter().fold((0.0f32, 0.0f32), |(u, v), c| {
                    let d = EYE.z - c.z;
                    (u.max((c.x - EYE.x).abs() / d * zoom / (view.0 / unit)), v.max((c.y - EYE.y).abs() / d * zoom / (view.1 / unit)))
                })
            };
            let hand = stack.pile_of(row.selected).0;
            let rest = shelved[row.selected].share > 0.999;
            for (i, o) in shot.books.iter().enumerate() {
                let (u, v) = seen(o);
                assert!(v <= 0.985, "{hz} Hz, frame {frames}: book {i} is {v} of the way up or down the view");
                if stack.whole() {
                    assert!(u <= 0.985, "{hz} Hz, frame {frames}: book {i} is {u} of the way across the view");
                } else if rest {
                    let own = stack.pile_of(i).0 == hand;
                    assert!(if own { u <= 0.81 } else { u >= 1.0 }, "{hz} Hz, frame {frames}: book {i} is {u} of the way across the view");
                }
            }
            for o in &shot.scenery {
                let (u, v) = seen(o);
                assert!(v <= 0.985 && (u <= 0.985 || !stack.whole()), "{hz} Hz, frame {frames}: the board is {u}, {v} of the way out of the view");
            }
        });
    }

    fn step_to(&mut self, to: usize, pace: f32) {
        while self.drive.row.selected != to {
            let dir = if to > self.drive.row.selected { 1 } else { -1 };
            self.drive.row.step(dir, false);
            self.run(pace);
        }
    }
}

#[test]
fn a_stacks_books_rest_on_each_other_with_their_weight_over_the_one_below_and_the_one_in_hand_leans_on_its_pile() {
    use scenes::check::{into, studio};
    for (rtl, view) in [(false, WIDE), (true, WIDE), (false, PHONE)] {
        let dims = studio(rtl);
        let n = dims.len();
        let mut run = StackRun::new(dims.clone(), 10, view, 60.0);
        for sel in [10usize, 0, 14, n - 1, 11, 17, 5] {
            run.step_to(sel, 0.25);
            run.run(1.6);
            let shot = run.shot();
            let low = |i: usize| shot.books[i].corners().iter().map(|c| c.y).fold(f32::MAX, f32::min);
            let on_board = |i: usize| shot.scenery.iter().map(|w| into(&shot.books[i], w)).fold(f32::MIN, f32::max);
            // A book's reach across and in depth, and its volume.
            let reach = |i: usize| (shot.books[i].span(glam::Vec3::X), shot.books[i].span(glam::Vec3::Z));
            let weight = |i: usize| shot.books[i].h.x * shot.books[i].h.y * shot.books[i].h.z;
            for i in 0..n {
                let (pile, at) = run.stack.pile_of(i);
                if i == sel {
                    // In hand: stood on the board before its pile, leaning back on it (touching it),
                    // into nothing.
                    assert!(low(i).abs() < 2e-3 && on_board(i).abs() <= INTO, "book {i} in hand is {} off the board", low(i));
                    let lean = shot
                        .books
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i && run.stack.pile_of(*j).0 == pile)
                        .map(|(_, o)| into(&shot.books[i], o))
                        .fold(f32::MIN, f32::max);
                    assert!((-0.05..=INTO).contains(&lean), "book {i} in hand is {lean} from its pile");
                    let other = shot
                        .books
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| run.stack.pile_of(*j).0 != pile)
                        .map(|(_, o)| into(&shot.books[i], o))
                        .fold(f32::MIN, f32::max);
                    assert!(other < -1.0, "book {i} in hand is {other} from another pile");
                    continue;
                }
                // Lying: its head to the left, so its spine reads as the others' do (its cover up, or
                // a right-to-left book's down), on the book under it (the next of its pile but the one
                // in hand) or on the board.
                let b = &shot.books[i];
                let up = if dims[i].rtl { -b.r.z_axis.y } else { b.r.z_axis.y };
                assert!(up > 0.999 && b.r.y_axis.x < -0.99, "book {i} lies {:?}, its head to {:?}", b.r.z_axis, b.r.y_axis);
                let under = (i + 1..n).find(|j| *j != sel && run.stack.pile_of(*j).0 == pile);
                let Some(j) = under else {
                    assert!(low(i).abs() < 2e-3 && on_board(i).abs() <= INTO, "book {i} is {} off the board", low(i));
                    continue;
                };
                let top = shot.books[j].corners().iter().map(|c| c.y).fold(f32::MIN, f32::max);
                assert!((low(i) - top).abs() < 2e-3 && into(b, &shot.books[j]).abs() <= INTO, "book {i} is {} off book {j} (book {sel} in hand)", low(i) - top);
                // Its weight, and that of all the books on it with it, over the book under it: well
                // inside its edges.
                let ((x0, x1), (z0, z1)) = reach(j);
                let above: Vec<usize> = (0..=i).filter(|k| *k != sel && run.stack.pile_of(*k).0 == pile).collect();
                let all: f32 = above.iter().map(|k| weight(*k)).sum();
                let both = above.iter().fold(glam::Vec3::ZERO, |m, k| m + shot.books[*k].c * weight(*k)) / all;
                for c in [b.c, both] {
                    assert!(
                        c.x > x0 + 2.0 && c.x < x1 - 2.0 && c.z > z0 + 2.0 && c.z < z1 - 2.0,
                        "book {i} (place {at}) on book {j}: its weight at {c}, over {x0}..{x1}, {z0}..{z1}"
                    );
                }
            }
        }
    }
    // Eleven to a pile at most, shared evenly: 31 books lie in three piles.
    let stack = scenes::stack::Stack::new(studio(false));
    assert_eq!((stack.pile_of(0), stack.pile_of(10), stack.pile_of(11), stack.pile_of(30)), ((0, 0), (0, 10), (1, 0), (2, 9)));
}

#[test]
fn a_stacks_books_never_run_into_each_other_or_the_board_drawn_out_stood_hovered_or_opened() {
    use scenes::check::{reading_room, studio, Obb};
    // (The last: a short, wide view, where it is the view's height that the piles are fitted to.)
    for (hz, rtl, view) in [(30.0f32, false, WIDE), (60.0, true, WIDE), (144.0, false, WIDE), (60.0, true, PHONE), (60.0, false, (38.65, 16.75))] {
        let dims = studio(rtl);
        let n = dims.len();
        let mut run = StackRun::new(dims.clone(), 10, view, hz);
        run.run(0.2);
        // Through every book both ways: one at a time, then as fast as the keys go.
        run.run(1.3);
        run.step_to(0, 0.5);
        run.step_to(n - 1, 0.16);
        run.run(0.8);
        run.step_to(8, 0.16);
        run.run(0.8);
        // A drag and a fling; a wheel gesture; a click on a far book.
        let mut now = run.drive.now;
        run.drive.row.press(-400.0, 600.0, now, false);
        for k in 0..14 {
            now += 12.0;
            run.drive.now = now;
            run.drive.row.drag(-400.0 - 26.0 * k as f32, 600.0, now);
            run.run(1.0 / hz);
            now = run.drive.now;
        }
        run.drive.row.release(now);
        run.run(1.4);
        for k in 0..30 {
            now = run.drive.now + 4.0;
            run.drive.now = now;
            run.drive.row.wheel(if k < 22 { 16.0 } else { -22.0 }, now);
            run.run(1.0 / hz);
        }
        run.run(1.2);
        let to = (run.drive.row.selected + 13).min(n - 1);
        run.drive.row.select(to, run.drive.now);
        run.run(1.8);
        // Every book hovered in turn (the one in hand takes no hover).
        for i in 0..n {
            run.drive.row.hover(Some(i));
            run.run(0.25);
        }
        run.drive.row.hover(None);
        run.run(0.5);
        // Taken out, opened and shut: the tallest, the deepest (the landscape one), the thickest, a
        // spiral-bound, the top-bound and (where there is one) a right-to-left book, the first and
        // the last.
        let by = |f: &dyn Fn(&scenes::Dims) -> f32| (0..n).max_by(|a, b| f(&dims[*a]).total_cmp(&f(&dims[*b]))).unwrap_or(0);
        let picks = [
            by(&|d| d.solid().size().y),
            by(&|d| d.solid().size().x),
            by(&|d| d.solid().size().z),
            by(&|d| f32::from(u8::from(d.binding == 3))),
            by(&|d| f32::from(u8::from(d.top))),
            by(&|d| f32::from(u8::from(d.rtl))),
            0,
            n - 1,
        ];
        for sel in picks {
            run.step_to(sel, 0.2);
            run.run(1.2);
            run.drive.row.free(true);
            run.run(1.0);
            // Come forward, it is exactly where the row would put it, and the piles, the board and
            // every other book have left the view (below it) and the room it opens in.
            assert_eq!(run.drive.row.lead(), 1.0);
            assert_eq!(run.placed[sel], scenes::stance(&run.drive.shelved[sel]));
            let world = run.stack.world(&run.drive.shelved, EYE.x, EYE);
            let room = reading_room(EYE.x);
            let others = run.placed.iter().zip(&dims).enumerate().filter(|(i, _)| *i != sel).map(|(_, (p, d))| Obb::of_book(p, d));
            for o in others.chain(run.board.iter().map(|s| Obb::of_slab(&s.moved(&world)))) {
                assert!(scenes::check::into(&o, &room) < -1.0);
                let slope = view.1 / (EYE.z - ROW_Z);
                assert!(o.corners().iter().all(|c| c.y - EYE.y < -slope * (EYE.z - c.z) - 1.0), "in view with book {sel} open");
            }
            run.run(1.5);
            run.drive.row.free(false);
            run.run(3.4);
            assert_eq!(run.drive.row.lead(), 0.0);
        }
        assert!(run.frames > 1000);
    }
}

/// The stage's eye and the middle of its view across, and the view at the row's plane (half its width
/// and height) at 1280 × 800 and on a phone (390 × 844).
const EYE: glam::Vec3 = glam::Vec3::new(0.11, -1.32, 54.0);
const WIDE: (f32, f32) = (26.8, 16.75);
const PHONE: (f32, f32) = (7.74, 16.75);
/// Books and scenery may be this far into each other (a dust jacket's paper, rounding).
const INTO: f32 = 0.03;

/// A crate and its row, driven as the stage drives them, every frame checked: no book into another
/// or into a plank.
struct CrateRun {
    bin: scenes::bin::Bin,
    dims: Vec<scenes::Dims>,
    drive: scenes::check::Drive,
    placed: Vec<scenes::Placed>,
    planks: Vec<scenes::Slab>,
    frames: usize,
}

impl CrateRun {
    fn new(dims: Vec<scenes::Dims>, selected: usize, view: (f32, f32), hz: f32) -> Self {
        let mut bin = scenes::bin::Bin::new(dims.clone());
        let zoom = bin.view(view.0, view.1);
        let mut row =
            Row::new(dims.iter().map(|d| d.width).collect(), selected).with_faces(bin.faces()).with_slots(bin.slots()).with_ends(false).with_lead_s(0.85);
        row.view(view.1 / zoom, EYE.x, 800.0 / (2.0 * view.1) * zoom);
        let planks = bin.planks();
        Self { bin, dims, drive: scenes::check::Drive::new(row, hz), placed: Vec::new(), planks, frames: 0 }
    }

    /// The books' boxes and the planks' now, in the crate's own frame.
    fn shot(&self) -> scenes::check::Shot {
        use scenes::check::Obb;
        let back = self.bin.world(&self.drive.shelved, EYE.x, EYE, glam::Quat::IDENTITY).inverse();
        let home = |mut o: Obb| {
            o.c = back.transform_point3(o.c);
            o.r = glam::Mat3::from(back.matrix3) * o.r;
            o
        };
        scenes::check::Shot {
            books: self.placed.iter().zip(&self.dims).map(|(p, d)| home(Obb::of_book(p, d))).collect(),
            scenery: self.planks.iter().map(Obb::of_slab).collect(),
        }
    }

    fn run(&mut self, s: f32) {
        let (bin, placed, dims, planks, frames) = (&mut self.bin, &mut self.placed, &self.dims, &self.planks, &mut self.frames);
        let hz = self.drive.hz;
        self.drive.run(s, &mut |row, shelved, dt| {
            bin.update(row.lead(), dt);
            bin.place(shelved, EYE.x, EYE, glam::Quat::IDENTITY, placed);
            *frames += 1;
            let world = bin.world(shelved, EYE.x, EYE, glam::Quat::IDENTITY);
            let shot = scenes::check::Shot {
                books: placed.iter().zip(dims).map(|(p, d)| scenes::check::Obb::of_book(p, d)).collect(),
                scenery: planks.iter().map(|s| scenes::check::Obb::of_slab(&s.moved(&world))).collect(),
            };
            let (deep, i, j) = scenes::check::worst(&shot);
            assert!(deep <= INTO, "{hz} Hz, frame {frames}: book {i} is {deep} into {j} (book {} in hand)", row.selected);
        });
    }

    fn step_to(&mut self, to: usize, pace: f32) {
        while self.drive.row.selected != to {
            let dir = if to > self.drive.row.selected { 1 } else { -1 };
            self.drive.row.step(dir, false);
            self.run(pace);
        }
    }
}

#[test]
fn a_crates_books_rest_face_to_face_on_its_floor_and_the_one_in_hand_stands_clear() {
    use scenes::check::{into, studio, Obb};
    for (rtl, view) in [(false, WIDE), (true, WIDE), (false, PHONE)] {
        let dims = studio(rtl);
        let n = dims.len();
        let mut run = CrateRun::new(dims.clone(), 10, view, 60.0);
        for sel in [10usize, 0, 14, n - 1, 17] {
            run.step_to(sel, 0.2);
            run.run(1.5);
            let shot = run.shot();
            let inside = run.bin.inside;
            // (The floor is the first plank.)
            let walls: Vec<&Obb> = shot.scenery.iter().skip(1).collect();
            let up = |i: usize, o: &Obb| if dims[i].top { -o.r.x_axis } else { o.r.y_axis };
            for (i, b) in shot.books.iter().enumerate() {
                // On the floor, by its lower edge; inside the crate's sides.
                let low = b.corners().iter().map(|c| c.y).fold(f32::MAX, f32::min);
                assert!(low.abs() < 2e-3, "book {i} is {low} off the floor (book {sel} in hand)");
                let (l, r) = b.span(glam::Vec3::X);
                assert!(l > -0.5 * inside.x + 0.3 && r < 0.5 * inside.x - 0.3, "book {i} from {l} to {r} in a crate {} wide", inside.x);
                if i == sel {
                    // In hand: upright (within what it can stand at), clear of every other book and plank but the floor.
                    assert!(up(i, b).y > 0.997, "{:?}", up(i, b));
                    let near = shot.books.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| into(b, o)).fold(f32::MIN, f32::max);
                    assert!(near < -0.5, "book {i} in hand is {near} from the next book");
                    continue;
                }
                // Resting: against its neighbour in the pack, face to face (or the end wall), touching.
                let next = if i > sel { i + 1 } else { i.wrapping_sub(1) };
                let lean = up(i, b).z;
                assert!((lean.abs() - scenes::bin::LEAN.sin()).abs() < 1e-4 && (lean > 0.0) == (i < sel), "book {i} leans {lean}");
                let on = shot.books.get(next).map_or(f32::MIN, |o| into(b, o)).max(walls.iter().map(|w| into(b, w)).fold(f32::MIN, f32::max));
                assert!(on.abs() <= INTO, "book {i} is {on} from what it leans on (book {sel} in hand)");
            }
        }
    }
    // A crate is as long as its books need and no longer: the tightest book has the gap and its own
    // leaning thickness between its two places; the walls come up past half the tallest book's reach.
    let bin = scenes::bin::Bin::new(studio(false));
    assert!(bin.inside.x > 20.0 && bin.inside.y > 8.5 && bin.inside.y < 10.0 && bin.inside.z > 100.0 && bin.inside.z < 150.0, "{}", bin.inside);
    let few = scenes::bin::Bin::new(studio(false)[..6].to_vec());
    assert!(few.inside.z < 50.0, "{}", few.inside);
}

#[test]
fn a_crates_books_never_run_into_each_other_or_its_planks_flipped_hovered_pulled_or_opened() {
    use scenes::check::{reading_room, studio, Obb};
    for (hz, rtl, view) in [(30.0f32, false, WIDE), (60.0, false, WIDE), (144.0, false, WIDE), (60.0, true, PHONE)] {
        let dims = studio(rtl);
        let n = dims.len();
        let mut run = CrateRun::new(dims.clone(), 10, view, hz);
        run.run(0.2);
        // Through every book both ways: one at a time, then as fast as the keys go.
        run.run(1.3);
        run.step_to(0, 0.45);
        run.step_to(n - 1, 0.16);
        run.run(0.8);
        run.step_to(8, 0.16);
        run.run(0.8);
        // A drag down the screen and a fling; a wheel gesture.
        let mut now = run.drive.now;
        run.drive.row.press(-400.0, 600.0, now, false);
        for k in 0..14 {
            now += 12.0;
            run.drive.now = now;
            run.drive.row.drag(-400.0 - 26.0 * k as f32, 600.0, now);
            run.run(1.0 / hz);
            now = run.drive.now;
        }
        run.drive.row.release(now);
        run.run(1.4);
        for k in 0..30 {
            now = run.drive.now + 4.0;
            run.drive.now = now;
            run.drive.row.wheel(if k < 22 { 16.0 } else { -22.0 }, now);
            run.run(1.0 / hz);
        }
        run.run(1.2);
        // Every book hovered in turn (the one in hand takes no hover).
        for i in 0..n {
            run.drive.row.hover(Some(i));
            run.run(0.25);
        }
        run.drive.row.hover(None);
        run.run(0.5);
        // A pull up on the book in hand: held, let go short of half way (it drops back, never below
        // its place), then past it (it comes out to open).
        let sel = run.drive.row.selected;
        for k in 1..=10 {
            run.bin.pull(Some(0.04 * k as f32));
            run.run(0.03);
        }
        let held = run.placed[sel].at;
        assert!(!run.bin.pull(None));
        let rest = {
            let mut b = scenes::bin::Bin::new(dims.clone());
            b.view(view.0, view.1);
            let mut out = Vec::new();
            b.place(&run.drive.shelved, EYE.x, EYE, glam::Quat::IDENTITY, &mut out);
            out[sel].at
        };
        assert!(held.y > rest.y + 1.5, "{held} {rest}");
        let mut low = f32::MAX;
        for _ in 0..(1.2 * hz) as usize {
            run.run(1.0 / hz);
            low = low.min((run.placed[sel].at - rest).dot(held - rest));
        }
        assert!(run.placed[sel].at.distance(rest) < 1e-3 && low > -1e-3, "{hz}: {low}");
        // Opened and shut: the tallest, the widest, the thickest, a spiral-bound and the top-bound
        // book, and the first and the last.
        let by = |f: &dyn Fn(&scenes::Dims) -> f32| (0..n).max_by(|a, b| f(&dims[*a]).total_cmp(&f(&dims[*b]))).unwrap_or(0);
        let picks = [
            by(&|d| d.faced().size().y),
            by(&|d| d.faced().size().x),
            by(&|d| d.faced().size().z),
            by(&|d| f32::from(u8::from(d.binding == 3))),
            by(&|d| f32::from(u8::from(d.top))),
            0,
            n - 1,
        ];
        for (k, sel) in picks.into_iter().enumerate() {
            run.step_to(sel, 0.2);
            run.run(0.9);
            if k == 0 {
                for j in 1..=8 {
                    run.bin.pull(Some(0.1 * j as f32));
                    run.run(0.03);
                }
                assert!(run.bin.pull(None));
            }
            run.drive.row.free(true);
            run.run(1.0);
            // Come forward, it is exactly where the row would put it, and the crate and every other
            // book have left the view (below it) and the room it opens in.
            assert_eq!(run.drive.row.lead(), 1.0);
            assert_eq!(run.placed[sel], scenes::stance(&run.drive.shelved[sel]));
            let world = run.bin.world(&run.drive.shelved, EYE.x, EYE, glam::Quat::IDENTITY);
            let room = reading_room(EYE.x);
            let others = run.placed.iter().zip(&dims).enumerate().filter(|(i, _)| *i != sel).map(|(_, (p, d))| Obb::of_book(p, d));
            for o in others.chain(run.planks.iter().map(|s| Obb::of_slab(&s.moved(&world)))) {
                assert!(scenes::check::into(&o, &room) < -1.0);
                let slope = view.1 / (EYE.z - ROW_Z);
                assert!(o.corners().iter().all(|c| c.y - EYE.y < -slope * (EYE.z - c.z) - 1.0), "in view with book {sel} open");
            }
            run.run(1.5);
            run.drive.row.free(false);
            run.run(3.4);
            assert_eq!(run.drive.row.lead(), 0.0);
        }
        assert!(run.frames > 1000);
    }
}

/// A spiral bookcase and its row, driven as the stage drives them, every frame checked: no book into
/// another, the newel or a tread.
struct SpiralRun {
    spiral: scenes::spiral::Spiral,
    dims: Vec<scenes::Dims>,
    drive: scenes::check::Drive,
    placed: Vec<scenes::Placed>,
    case: Vec<scenes::Slab>,
    frames: usize,
}

impl SpiralRun {
    fn new(dims: Vec<scenes::Dims>, selected: usize, view: (f32, f32), hz: f32) -> Self {
        let mut spiral = scenes::spiral::Spiral::new(dims.clone());
        let zoom = spiral.view(view.0, view.1);
        let widths: Vec<f32> = dims.iter().map(|d| d.width).collect();
        let mut row = Row::new(widths.clone(), selected).with_faces(widths).with_slots(spiral.slots()).with_ends(false).with_lead_s(0.8);
        row.view(view.0 / zoom, EYE.x, 800.0 / (2.0 * view.1) * zoom);
        let case = spiral.case();
        Self { spiral, dims, drive: scenes::check::Drive::new(row, hz), placed: Vec::new(), case, frames: 0 }
    }

    /// The books' boxes and the case's now, in the case's own frame.
    fn shot(&self) -> scenes::check::Shot {
        use scenes::check::Obb;
        let back = self.spiral.world(&self.drive.shelved, EYE.x, EYE).inverse();
        let home = |mut o: Obb| {
            o.c = back.transform_point3(o.c);
            o.r = glam::Mat3::from(back.matrix3) * o.r;
            o
        };
        scenes::check::Shot {
            books: self.placed.iter().zip(&self.dims).map(|(p, d)| home(Obb::of_book(p, d))).collect(),
            scenery: self.case.iter().map(Obb::of_slab).collect(),
        }
    }

    fn run(&mut self, s: f32) {
        let (spiral, placed, dims, case, frames) = (&self.spiral, &mut self.placed, &self.dims, &self.case, &mut self.frames);
        let hz = self.drive.hz;
        self.drive.run(s, &mut |row, shelved, _| {
            spiral.place(shelved, EYE.x, EYE, placed);
            *frames += 1;
            let world = spiral.world(shelved, EYE.x, EYE);
            let shot = scenes::check::Shot {
                books: placed.iter().zip(dims).map(|(p, d)| scenes::check::Obb::of_book(p, d)).collect(),
                scenery: case.iter().map(|s| scenes::check::Obb::of_slab(&s.moved(&world))).collect(),
            };
            let (deep, i, j) = scenes::check::worst(&shot);
            assert!(deep <= INTO, "{hz} Hz, frame {frames}: book {i} is {deep} into {j} (book {} in hand, lead {})", row.selected, row.lead());
        });
    }

    fn step_to(&mut self, to: usize, pace: f32) {
        while self.drive.row.selected != to {
            let dir = if to > self.drive.row.selected { 1 } else { -1 };
            self.drive.row.step(dir, false);
            self.run(pace);
        }
    }
}

#[test]
fn a_spiral_bookcases_books_stand_each_on_its_tread_and_the_one_in_hand_out_before_the_case() {
    use scenes::check::{into, studio};
    for (rtl, view) in [(false, WIDE), (true, WIDE), (false, PHONE)] {
        let dims = studio(rtl);
        let n = dims.len();
        let mut run = SpiralRun::new(dims.clone(), 10, view, 60.0);
        // A stair of about two turns, rising at least the tallest book, a tread and some air a turn.
        let tallest = dims.iter().map(|d| d.solid().size().y).fold(0.0f32, f32::max);
        assert!((1.6..2.4).contains(&run.spiral.turns()), "{}", run.spiral.turns());
        assert!(run.spiral.pitch >= tallest + scenes::spiral::TREAD + 2.0 && run.spiral.pitch < tallest + 9.0, "{}", run.spiral.pitch);
        for sel in [10usize, 0, 14, n - 1, 11, 17] {
            run.step_to(sel, 0.25);
            run.run(1.5);
            let shot = run.shot();
            // (The newel is the first six boxes, its base and cap the next twelve; then a tread a book.)
            let newel = &shot.scenery[..6];
            for (i, b) in shot.books.iter().enumerate() {
                // Level with its own tread, by its foot.
                let low = b.corners().iter().map(|c| c.y).fold(f32::MAX, f32::min);
                assert!(
                    (low - run.spiral.tread_of(i)).abs() < 2e-3,
                    "book {i} is {} off its tread's height (book {sel} in hand)",
                    low - run.spiral.tread_of(i)
                );
                let near = shot.books.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| into(b, o)).fold(f32::MIN, f32::max);
                if i == sel {
                    // In hand: out before the case, clear of every other book and of the treads.
                    assert!(near < -1.0, "book {i} in hand is {near} from the next book");
                    let wood = shot.scenery.iter().map(|w| into(b, w)).fold(f32::MIN, f32::max);
                    assert!(wood < -0.5, "book {i} in hand is {wood} from the case");
                    continue;
                }
                // Spine out: standing on its tread, upright, its fore-edge just off the newel, clear
                // of its neighbours (they fan apart from their fore-edges).
                assert!(into(b, &shot.scenery[18 + i]).abs() <= INTO, "book {i} is {} into its tread", into(b, &shot.scenery[18 + i]));
                let reach = b.corners().iter().map(|c| Vec2::new(c.x, c.z).length()).fold(f32::MAX, f32::min);
                assert!(reach >= run.spiral.inner - 1e-3, "book {i} reaches in to {reach}");
                let off = newel.iter().map(|w| into(b, w)).fold(f32::MIN, f32::max);
                assert!((-0.6..=-0.15).contains(&off), "book {i} is {off} from the newel");
                assert!(near < -0.3 && (near > -1.5 || i == sel + 1 || i + 1 == sel), "book {i} is {near} from the next book");
            }
        }
    }
    // A few books make a part of a turn, no nearer the axis than their depth lets them be reached.
    let few = scenes::spiral::Spiral::new(studio(false)[..6].to_vec());
    assert!(few.turns() < 0.6 && few.inner >= 5.5, "{} {}", few.turns(), few.inner);
}

#[test]
fn a_spiral_bookcases_books_never_run_into_each_other_or_the_case_turned_hovered_or_opened() {
    use scenes::check::{reading_room, studio, Obb};
    for (hz, rtl, view) in [(30.0f32, false, WIDE), (60.0, true, WIDE), (144.0, false, WIDE), (60.0, true, PHONE)] {
        let dims = studio(rtl);
        let n = dims.len();
        let mut run = SpiralRun::new(dims.clone(), 10, view, hz);
        run.run(0.2);
        // Through every book both ways: one at a time, then as fast as the keys go.
        run.run(1.3);
        run.step_to(0, 0.5);
        run.step_to(n - 1, 0.16);
        run.run(0.8);
        run.step_to(8, 0.16);
        run.run(0.8);
        // A drag across the screen and a fling; a wheel gesture; a click on a book round the side.
        let mut now = run.drive.now;
        run.drive.row.press(600.0, 400.0, now, false);
        for k in 0..14 {
            now += 12.0;
            run.drive.now = now;
            run.drive.row.drag(600.0 - 26.0 * k as f32, 400.0, now);
            run.run(1.0 / hz);
            now = run.drive.now;
        }
        run.drive.row.release(now);
        run.run(1.4);
        for k in 0..30 {
            now = run.drive.now + 4.0;
            run.drive.now = now;
            run.drive.row.wheel(if k < 22 { 16.0 } else { -22.0 }, now);
            run.run(1.0 / hz);
        }
        run.run(1.2);
        let to = (run.drive.row.selected + 7).min(n - 1);
        run.drive.row.select(to, run.drive.now);
        run.run(1.6);
        // Every book hovered in turn (the one in hand takes no hover).
        for i in 0..n {
            run.drive.row.hover(Some(i));
            run.run(0.25);
        }
        run.drive.row.hover(None);
        run.run(0.5);
        // Opened and shut: the tallest, the deepest, the thickest, a spiral-bound, the top-bound and
        // (where there is one) a right-to-left book, and the first and the last.
        let by = |f: &dyn Fn(&scenes::Dims) -> f32| (0..n).max_by(|a, b| f(&dims[*a]).total_cmp(&f(&dims[*b]))).unwrap_or(0);
        let picks = [
            by(&|d| d.solid().size().y),
            by(&|d| d.solid().size().x),
            by(&|d| d.solid().size().z),
            by(&|d| f32::from(u8::from(d.binding == 3))),
            by(&|d| f32::from(u8::from(d.top))),
            by(&|d| f32::from(u8::from(d.rtl))),
            0,
            n - 1,
        ];
        for sel in picks {
            run.step_to(sel, 0.2);
            run.run(1.0);
            run.drive.row.free(true);
            run.run(1.0);
            // Come forward, it is exactly where the row would put it, and the case and every other
            // book have left the view (to the left) and the room it opens in.
            assert_eq!(run.drive.row.lead(), 1.0);
            assert_eq!(run.placed[sel], scenes::stance(&run.drive.shelved[sel]));
            let world = run.spiral.world(&run.drive.shelved, EYE.x, EYE);
            let room = reading_room(EYE.x);
            let others = run.placed.iter().zip(&dims).enumerate().filter(|(i, _)| *i != sel).map(|(_, (p, d))| Obb::of_book(p, d));
            for o in others.chain(run.case.iter().map(|s| Obb::of_slab(&s.moved(&world)))) {
                assert!(scenes::check::into(&o, &room) < -1.0);
                let slope = WIDE.0 / (EYE.z - ROW_Z);
                assert!(o.corners().iter().all(|c| c.x - EYE.x < -slope * (EYE.z - c.z) - 1.0), "in view with book {sel} open");
            }
            run.run(1.5);
            run.drive.row.free(false);
            run.run(3.4);
            assert_eq!(run.drive.row.lead(), 0.0);
        }
        assert!(run.frames > 1000);
    }
}

#[test]
fn the_library_of_babels_camera_is_out_over_the_shaft_and_comes_back_to_the_stages_own() {
    use scenes::babel::{self, Babel};
    let eye = glam::Vec3::new(0.11, -1.32, 54.0);
    let target = glam::Vec3::new(0.11, -1.32, -36.13);
    let room = Babel::new(40.0);
    // Browsing, the camera is out over the shaft (past the railing before the books' wall, short of
    // the one across) with a wider view; as the book comes forward to open it eases back, and at 1
    // it is the stage's own exactly.
    let (view, at) = Babel::camera(eye, target, 0.11, 0.0);
    let from_wall = at.z - babel::WALL_Z;
    assert!(view != glam::Mat4::IDENTITY && at.y > -1.16);
    assert!(from_wall > babel::WALK + 40.0 && from_wall < 2.0 * room.apothem() - babel::WALK, "{from_wall}");
    let mut last = at;
    for k in 1..=20 {
        let (_, e) = Babel::camera(eye, target, 0.11, k as f32 / 20.0);
        assert!(e.distance(last) < 10.0, "{k}");
        last = e;
    }
    assert_eq!(Babel::camera(eye, target, 0.11, 1.0), (glam::Mat4::IDENTITY, eye));
    // A wall long enough for every book, 32 to a shelf at least.
    assert!(room.side >= 100.0 && Babel::new(300.0).side > 300.0);
}

/// The Library of Babel's books stand on their shelf as the row puts them: through every step, drag,
/// fling, wheel, hover, click and books opened and shut, none is more than a hair into the wall behind
/// it, the board under it or over it, or the rows of other books beside the row, and each stands on
/// its board.
#[test]
fn the_library_of_babels_books_stand_on_their_shelf_clear_of_the_wall_the_boards_and_the_books_beside_them() {
    use scenes::check::{into, studio, Obb};
    for (hz, rtl, half) in [(30.0f32, false, WIDE.0), (60.0, true, WIDE.0), (144.0, false, WIDE.0), (60.0, true, PHONE.0)] {
        let dims = studio(rtl);
        let n = dims.len();
        let widths: Vec<f32> = dims.iter().map(|d| d.width).collect();
        let faces: Vec<f32> = dims.iter().map(|d| d.face).collect();
        let reach = 0.5 * faces.iter().copied().fold(0.0f32, f32::max) + 0.6;
        let length = widths.iter().sum::<f32>() + GAP * n as f32 + 2.0 * reach;
        let room = scenes::babel::Babel::new(length);
        let mut row = Row::new(widths, 10).with_faces(faces).with_ends(false).with_lead_s(1.0);
        row.view(half, EYE.x, 800.0 / 33.5);
        let mut drive = scenes::check::Drive::new(row, hz);
        let mut frames = 0usize;
        let mut check = |row: &mut Row, shelved: &[Shelved], _: f32| {
            frames += 1;
            let (first, last) = (shelved[0].x, shelved[n - 1].x);
            let near = room.near(0.5 * (first + last), first - reach, last + reach);
            let (wall, under) = (Obb::of_slab(&near[0]), Obb::of_slab(&near[1]));
            for (i, b) in shelved.iter().enumerate() {
                let mut stood = scenes::stance(b);
                stood.at.y += scenes::babel::Babel::lift(&dims[i], stood.turn);
                let book = Obb::of_book(&stood, &dims[i]);
                for (k, s) in near.iter().enumerate() {
                    let deep = into(&book, &Obb::of_slab(s));
                    assert!(
                        deep <= INTO,
                        "{hz} Hz, frame {frames}: book {i} is {deep} into the room's solid {k} (book {} in hand, lead {})",
                        row.selected,
                        row.lead()
                    );
                }
                // On its board (a book out in the hand, coming forward, is off it; the row seats a
                // book by its nominal height, and a pad's box ends 0.35 above that at its foot),
                // before the wall.
                if b.lead <= 0.0 {
                    assert!(into(&book, &under) > -0.5, "{hz} Hz, frame {frames}: book {i} is {} off its board", -into(&book, &under));
                }
                assert!(into(&book, &wall) < 0.0);
            }
        };
        drive.run(1.6, &mut check);
        for (to, pace) in [(0usize, 0.4f32), (n - 1, 0.14), (9, 0.14)] {
            while drive.row.selected != to {
                let dir = if to > drive.row.selected { 1 } else { -1 };
                drive.row.step(dir, false);
                drive.run(pace, &mut check);
            }
            drive.run(0.8, &mut check);
        }
        let mut now = drive.now;
        drive.row.press(300.0, 400.0, now, false);
        for k in 0..14 {
            now += 12.0;
            drive.now = now;
            drive.row.drag(300.0 - 26.0 * k as f32, 400.0, now);
            drive.run(1.0 / hz, &mut check);
            now = drive.now;
        }
        drive.row.release(now);
        drive.run(1.4, &mut check);
        for k in 0..30 {
            now = drive.now + 4.0;
            drive.now = now;
            drive.row.wheel(if k < 22 { 16.0 } else { -22.0 }, now);
            drive.run(1.0 / hz, &mut check);
        }
        drive.run(1.2, &mut check);
        let to = (drive.row.selected + 13).min(n - 1);
        drive.row.select(to, drive.now);
        drive.run(1.8, &mut check);
        for i in 0..n {
            drive.row.hover(Some(i));
            drive.run(0.2, &mut check);
        }
        drive.row.hover(None);
        drive.run(0.5, &mut check);
        // Taken out and put back: the first, the last, the tallest, the deepest and the thickest.
        let by = |f: &dyn Fn(&scenes::Dims) -> f32| (0..n).max_by(|a, b| f(&dims[*a]).total_cmp(&f(&dims[*b]))).unwrap_or(0);
        for pick in [0, n - 1, by(&|d| d.solid().size().y), by(&|d| d.solid().size().x), by(&|d| d.solid().size().z)] {
            drive.row.select(pick, drive.now);
            drive.run(1.6, &mut check);
            drive.row.free(true);
            drive.run(1.6, &mut check);
            drive.row.free(false);
            drive.run(1.8, &mut check);
        }
        drop(check);
        assert!(frames > 600);
    }
}

#[test]
fn rigid_books_boards_turn_without_a_step_as_their_pages_start() {
    // A spiral-bound pad and a board book opened and shut: the boards are hinged boards while shut
    // and as the stage begins to open the book, and lie with the sides they hold from the frame its
    // pages start. Each board's turn from one frame to the next stays what its swing and the
    // fold-over move it (0.13 rad at 60 Hz at their quickest), through that frame too: the front
    // board used to drop flat on it, from the hundred degrees the opening had lifted it (1.77 rad in
    // one frame), then set off again (a board book's front board swung open, snapped shut and
    // opened a second time).
    for hz in [30.0f32, 60.0, 144.0] {
        for (split, card) in [(1usize, false), (4, false), (12, false), (4, true)] {
            let mut r = Run::new(24, split, hz);
            // (A board book's boards are laid out by the same rules, and are what it draws.)
            r.book.set_binding(if card { Binding::Board } else { Binding::Spiral });
            r.book.set_bound(Some(if card { &BOARDS } else { &SPIRAL }));
            r.book.set_open(false);
            r.settle(5.0);
            let lie = |b: &Book, side: usize| {
                let c = b.cover(side);
                let d = c.inner[COVER_NODES - 1] - c.inner[c.hinge_end];
                // (In the world: the page frame is turned by its own turn, which the reading sets, and
                // the hinged boards' swing with it, so that the two go together.)
                d.to_angle() + b.frame_yaw()
            };
            for open in [true, false] {
                r.book.set_open(open);
                let mut was = [lie(&r.book, 0), lie(&r.book, 1)];
                let mut mode = r.book.blocks_mode();
                let mut switched = false;
                for frame in 0..(4.0 * hz) as usize {
                    r.frame();
                    for (side, was) in was.iter_mut().enumerate() {
                        let is = lie(&r.book, side);
                        let turn = shortest(*was, is).abs();
                        assert!(turn < 0.16 * 60.0 / hz, "{hz} Hz, at leaf {split}, open {open}, frame {frame}: board {side} turned {turn} in a frame");
                        *was = is;
                    }
                    switched |= (mode == Blocks::Halves) != (r.book.blocks_mode() == Blocks::Halves);
                    mode = r.book.blocks_mode();
                }
                assert!(switched && !r.book.moving(), "{hz} Hz, open {open}: the pages started or stopped, and it settled");
            }
        }
    }
}

/// How far the stacks' fore-edge ends move on each frame of a run of key turns, asked for on the
/// frames `asks` (a turn each, the way `dir`): the blocks' sides on their boards, and every live
/// leaf lying on a stack. Returns each frame's largest move.
fn edge_moves(book: &mut Book, asks: &[usize], dir: i32, frames: usize) -> Vec<f32> {
    let mut now = 0.0;
    let mut step = |b: &mut Book| {
        now += 1000.0 / 60.0;
        b.step(1.0 / 60.0, now);
    };
    for _ in 0..300 {
        step(book);
    }
    assert!(!book.moving() && book.level() == book.split() as f32, "at rest the level is the reading index");
    let ends = |b: &Book| {
        let mut at = vec![(usize::MAX, b.block(0).layers[2][BLOCK_NODES - 1]), (usize::MAX - 1, b.block(1).layers[2][BLOCK_NODES - 1])];
        at.extend(b.live().iter().filter(|l| l.render_angle == 0.0 || l.render_angle == PI).map(|l| (l.leaf, l.nodes[NODES - 1])));
        at
    };
    let mut was = ends(book);
    (0..frames)
        .map(|f| {
            if asks.contains(&f) {
                book.flip(dir);
            }
            step(book);
            let at = ends(book);
            let far = at.iter().filter_map(|(k, p)| was.iter().find(|(w, _)| w == k).map(|(_, w)| (*p - *w).length())).fold(0.0, f32::max);
            was = at;
            far
        })
        .collect()
}

#[test]
fn the_stacks_do_not_step_on_the_frame_the_reading_index_does() {
    // A key turn steps the reading index on the frame it is asked for. The stack is laid out about a
    // level that rolls with the leaf instead (`Book::level`): its edges move no further on that frame
    // than on the next. (Laid out about the reading index, they moved 0.125 on it and 0.048 on the
    // next in a 21-leaf book, and 0.76 against 0.04 in a thick one of 26.)
    for (count, thick) in [(21usize, 1.0f32), (26, 5.4)] {
        for dir in [1, -1] {
            let mut book = Book::new(count, count / 2, thick, Params::default());
            let moves = edge_moves(&mut book, &[2], dir, 120);
            assert!(moves[0] == 0.0 && moves[1] == 0.0);
            assert!(moves[2] > 0.0 && moves[2] <= 1.25 * moves[3], "{count} leaves, {dir}: {} on the frame asked, {} on the next", moves[2], moves[3]);
            // And nowhere along the turn, or as it lands, more than a little over the frames either side.
            for f in 3..119 {
                assert!(moves[f] <= 1.6 * moves[f - 1].max(moves[f + 1]) + 2e-3, "{count} leaves, {dir}, frame {f}: {:?}", &moves[f - 1..=f + 1]);
            }
            // Once it has landed and nothing moves, the level is the reading index again, exactly.
            let mut now = 1e6;
            let mut left = 600;
            while book.moving() && left > 0 {
                now += 1000.0 / 60.0;
                book.step(1.0 / 60.0, now);
                left -= 1;
            }
            assert!(left > 0 && book.level() == book.split() as f32, "{count} leaves, {dir}: level {} at {}", book.level(), book.split());
        }
        // A held key: a turn asked for every other frame.
        let mut book = Book::new(count, 4, thick, Params::default());
        let asks: Vec<usize> = (0..8).map(|i| 2 + 2 * i).collect();
        let moves = edge_moves(&mut book, &asks, 1, 160);
        for f in 3..159 {
            assert!(moves[f] <= 2.0 * moves[f - 1].max(moves[f + 1]) + 2e-3, "{count} leaves held, frame {f}: {:?}", &moves[f - 1..=f + 1]);
        }
    }
}

#[test]
fn a_leaf_handed_between_a_block_and_the_window_keeps_its_face_in_place() {
    // A block's face is its top leaf's own (half a leaf off the leaf's middle); a live leaf is drawn
    // along its middle. On the frame a block takes a lying leaf in, or gives one to the window, the
    // face there moves no further than the rest of the stack does plus a small share of a leaf: the
    // newcomer starts seated where the face was and settles. (Without the seats it moved half a
    // leaf's offset at once: 0.11 against 0.065 allowed in a 21-leaf book, 0.3 against 0.13 in a
    // thick one of 26.)
    for (count, thick) in [(21usize, 1.0f32), (26, 5.4)] {
        for dir in [1, -1] {
            let mut book = Book::new(count, count / 2, thick, Params::default());
            let mut now = 0.0;
            let mut step = |b: &mut Book| {
                now += 1000.0 / 60.0;
                b.step(1.0 / 60.0, now);
            };
            for _ in 0..300 {
                step(&mut book);
            }
            let n = book.leaf_step();
            let e = BLOCK_NODES - 1;
            book.flip(dir);
            let (mut taken, mut given, mut block_run, mut leaf_run) = (0, 0, 0, 0);
            for f in 0..240 {
                let was = [book.block(0).clone(), book.block(1).clone()];
                let leaves: Vec<(usize, Vec2)> = book.live().iter().map(|l| (l.leaf, l.nodes[NODES - 1])).collect();
                step(&mut book);
                let allowed =
                    (book.block(0).layers[2][e] - was[0].layers[2][e]).length().max((book.block(1).layers[2][e] - was[1].layers[2][e]).length()) + 0.15 * n;
                for (side, w) in was.iter().enumerate() {
                    let b = book.block(side);
                    // The leaf a block's face is, and the one it was.
                    let face = |b: &Block| if side == 0 { b.hi - 1 } else { b.lo };
                    if b.hi <= b.lo || w.hi <= w.lo || face(b) == face(w) {
                        continue;
                    }
                    // The block took the leaf its face now is from the window: the face is where that leaf lay.
                    if let Some((_, at)) = leaves.iter().find(|(l, _)| *l == face(b)) {
                        let d = (b.layers[0][e] - *at).length();
                        assert!(d <= allowed, "{count} leaves, {dir}, frame {f}: a block's face {d} from the leaf it took in ({allowed} allowed)");
                        taken += 1;
                    }
                    // The block gave the leaf its face was to the window: the leaf lies where the face was.
                    if let Some(l) = book.live().iter().find(|l| l.leaf == face(w)) {
                        let d = (l.nodes[NODES - 1] - w.layers[0][e]).length();
                        assert!(d <= allowed, "{count} leaves, {dir}, frame {f}: a leaf gone live {d} from the face it was ({allowed} allowed)");
                        given += 1;
                    }
                }
                // A seat lasts its settle and no longer (half a leaf to a hundredth of one in 0.18 s; a
                // leaf gone live is hidden its first three frames), so it is gone long before the turning
                // leaf lands and keeps nothing awake after it.
                block_run = if book.block(0).seat + book.block(1).seat == 0.0 { 0 } else { block_run + 1 };
                leaf_run = if book.live().iter().all(|l| l.seat == 0.0) { 0 } else { leaf_run + 1 };
                assert!(block_run <= 12 && leaf_run <= 15, "{count} leaves, {dir}, frame {f}: seated for {block_run} and {leaf_run} frames");
                assert!(f < 20 || block_run + leaf_run == 0, "{count} leaves, {dir}, frame {f}: a seat after the hand-over");
            }
            assert!(taken >= 1 && given >= 1, "{count} leaves, {dir}: {taken} taken, {given} given");
            assert!(!book.moving());
        }
    }
}

#[test]
fn a_soft_cover_at_rest_lies_on_its_stack_as_a_page_does() {
    // A paperback's cover kept its stiffness at rest: turned, it stood 78° up at the spine while the
    // leaves turned after it lay down, through them, as long as it was among the live leaves (the
    // first three openings; and its back cover the same at the end of the book). At rest a soft
    // cover lies exactly as the same leaf of a hardcover does, on either side, in a thin book and a
    // thick one of few leaves.
    let mut seen = 0;
    for (count, thick) in [(8usize, 2.4f32), (21, 1.0), (74, 2.4)] {
        for at in [1, 2, 3, count - 3, count - 2, count - 1] {
            let rest = |binding: Binding| {
                let mut r = Run { book: Book::new(count, at, thick, Params::default()), now: 1000.0, hz: 60.0 };
                r.book.set_binding(binding);
                r.seconds(3.0);
                assert!(!r.book.moving());
                let covers: Vec<_> = r.book.live().iter().filter(|l| l.leaf == 0 || l.leaf == count - 1).map(|l| (l.leaf, l.nodes)).collect();
                covers
            };
            let page = rest(Binding::Case);
            seen += page.len();
            for binding in [Binding::Paperback, Binding::Stab] {
                assert_eq!(rest(binding), page, "{binding:?}, {count} leaves at {at}");
            }
            // (Out to its fore-edge, not on end: the paperback's stood with its end 3 across and 15 up.)
            assert!(page.iter().all(|(_, n)| n[NODES - 1].x.abs() > 0.4 * PAGE_WIDTH), "{count} leaves at {at}: {page:?}");
        }
    }
    assert!(seen >= 12, "{seen} covers among the live leaves");
}

#[test]
fn a_leaf_shows_as_turned_as_far_as_its_shape_has_gone() {
    // What the page shader fades the other side's print by (`LiveLeaf::shown`) ends with the leaf's
    // shape, not with its angle: a turned leaf's shape is its resting one from 0.9 π on, while its
    // angle takes another second to crawl the rest. (By the angle, a landed leaf was still a tenth of
    // a turn from down when it lay flat, 0.9 s after the key, and a fiftieth 1.8 s after it: the print
    // behind stayed in the page for that second and went in the last fifth of one.)
    for hz in [60.0, 120.0] {
        for dir in [1, -1] {
            let mut r = Run::new(34, 12, hz);
            r.seconds(3.0);
            let leaf = if dir > 0 { 12 } else { 11 };
            assert!(r.book.flip(dir));
            let mut track = Vec::new();
            for _ in 0..(2.6 * hz) as usize {
                r.frame();
                let l = r.leaf(leaf);
                track.push((l.nodes, l.shown(), l.render_angle));
            }
            assert!(!r.book.moving());
            let rest = track[track.len() - 1].0;
            let far = |n: &[Vec2; NODES]| n.iter().zip(&rest).map(|(a, b)| (*a - *b).length()).fold(0.0f32, f32::max);
            let end = if dir > 0 { 1.0 } else { 0.0 };
            // Lying as it will lie (within a hundredth of a page's width): shown as turned as it will be.
            let lain = track.iter().position(|(n, _, _)| far(n) < 0.01 * PAGE_WIDTH).expect("it lands");
            let done = track.iter().position(|(_, s, _)| (*s - end).abs() < 0.01).expect("its turn ends");
            let crawl = track.iter().position(|(_, _, a)| (a - end * PI).abs() < 1e-3).expect("its angle gets there");
            assert!((done as f32 - lain as f32).abs() <= 0.15 * hz, "{hz} Hz, {dir}: lain at frame {lain}, shown turned at {done}");
            assert!(crawl as f32 - done as f32 > 0.5 * hz, "{hz} Hz, {dir}: the angle there at frame {crawl}, shown turned at {done}");
            // And it gets there steadily: no frame's step more than a twentieth of the turn.
            let step = track.windows(2).map(|w| (w[1].1 - w[0].1).abs()).fold(0.0f32, f32::max);
            assert!(step < 0.05 * 60.0 / hz, "{hz} Hz, {dir}: a step of {step}");
        }
    }
}

#[test]
fn a_spin_asked_for_goes_round_and_lands_facing_forward() {
    let mut s = Spin::default();
    s.yaw = 0.3;
    s.spin(1.0, 0.8, 1.0);
    let mut now = 1000.0;
    let mut flapped = 0.0f32;
    let mut half = None;
    for k in 0..90 {
        s.step(1.0 / 60.0, 1.0, now);
        flapped = flapped.max(s.flaps()[0].max(s.flaps()[1]));
        if half.is_none() && s.yaw >= PI {
            half = Some(k);
        }
        now += 1000.0 / 60.0;
    }
    assert!(!s.turning());
    assert_eq!((s.pitch, s.yaw), (0.0, 2.0 * PI));
    // Half way round at half the time (it eases in and out alike), the boards flapping meanwhile.
    assert!(half.is_some_and(|k| (22..=26).contains(&k)), "{half:?}");
    assert!(flapped > 0.1, "{flapped}");
    // Asked to flap less, the boards stay nearly shut, in proportion.
    let mut calm = Spin::default();
    calm.spin(1.0, 0.8, 0.15);
    let mut gentle = 0.0f32;
    for k in 0..90 {
        calm.step(1.0 / 60.0, 1.0, 1000.0 + f64::from(k) * 1000.0 / 60.0);
        gentle = gentle.max(calm.flaps()[0].max(calm.flaps()[1]));
    }
    assert!(gentle > 0.02 && gentle < 0.25 * flapped, "{gentle} against {flapped}");
    // A press takes it from wherever it has got to.
    s.spin(-1.0, 0.8, 1.0);
    s.step(1.0 / 60.0, 1.0, now);
    s.step(1.0 / 60.0, 1.0, now + 200.0);
    let at = s.yaw;
    s.press(500.0, 400.0, now + 201.0, false);
    s.step(1.0 / 60.0, 1.0, now + 300.0);
    assert!(!s.turning());
    assert_eq!(s.yaw, at);
}
