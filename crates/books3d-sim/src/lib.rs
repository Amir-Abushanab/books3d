//! The page physics of an open book, with no GPU or platform code: every host (the web builds, native
//! stills, the tests) runs the same numbers.
//!
//! There is no cloth solver. A small window of live leaves each carry a scalar spine angle (0 lying
//! on the right, π on the left) driven by damped one-dimensional dynamics with snap targets. Each
//! frame a leaf's shape across the page is recomputed from that angle as an analytic curve (`curve`):
//! the curve's sweep is a smooth function of the eased angle, so the page rolls from the gutter while
//! its outer part stays nearly flat. The two page blocks and the boards beneath them are posed by the
//! same curve maths. A drag curl, a roll about a pivot line near the fore-edge, is added on top in the
//! vertex shader from the uniforms each leaf computes here.
//!
//! Time: hosts call `step` once per rendered frame with the frame's `dt` (clamped to 0.05 s). The
//! constants are per 60 Hz frame and are applied through `fdt = 60·dt`, so the feel is the same at
//! any refresh rate.
//!
//! Frame: every position here is in the page frame (the "chain frame"): x across the page from the
//! spine (the fore-edge of a flat right page at x = `PAGE_WIDTH`), y through the stack (toward the
//! reader when the book lies open at its first page), the page's height along the third axis. The
//! whole frame turns by `frame_yaw` about the spine as reading progresses (see `Book::frame_yaw`).

mod bound;
mod chunk;
mod cover;
mod curve;
mod leaf;
mod look;
mod params;
mod read;
pub mod scenes;
mod shelf;
mod spin;
mod zine;

pub use bound::{Accordion, Boards, Bound, Limp, Spiral, ACCORDION, BOARDS, LIMP, SPIRAL, YAPP};
use chunk::SEAT_RATE;

/// A leaf this near lying on a side (radians) counts as lying there for the stack's level
/// (`Book::level`): a little more than `LiveLeaf::rests_on` allows a leaf leaving the window.
const LEVEL_REST: f32 = 0.15;
pub use chunk::{duration_ms, turn_progress, Chunk, Phase};
pub use cover::{bone_angles, BlockSpring, Cover, BOARD, BOARD_GAP, BOARD_OVERHANG, CHAIN_GAIN, COVER_NODES, LEATHER, YAPP_RADIUS};
pub use curve::{clamp01, front_relax, integrate, lerp_exp, smooth_damp, smoothstep, smoothstep01, thin_ramp, within, Curve, Thin};
use glam::Vec2;
use leaf::ease_pf;
pub use leaf::{CurlUniforms, LiveLeaf, NODES};
pub use look::{ease_out_cubic, Look};
pub use params::Params;
pub use read::{ReadView, HOLD_MS, SLOP};
pub use shelf::{step_cost, wheel_ease, Row, Shelved, BACK_Z, FACE_WIDTH, FACE_Z, GAP, LEAD, POP, ROW_Y, ROW_Z, STEP_MIN_MS};
pub use spin::{shortest, Spin, DRAG_SLOP};
use std::f32::consts::{FRAC_PI_2, PI};
pub use zine::{Rules as ZineRules, Zine, ZINE};

/// Live leaves at most (a zine has every leaf live, up to `ZINE_MAX`).
pub const WINDOW: usize = 6;
/// The most leaves a zine has.
pub const ZINE_MAX: usize = 32;
/// The most leaves live at once: past the window, a leaf still in the air stays live until it lands
/// (turns quicker than leaves land run the window ahead of them), up to this many.
const LIVE_MAX: usize = ZINE_MAX;
/// Turned leaves kept live behind the reading position.
const LOOK_BEHIND: usize = 2;
/// A page's size in scene units.
pub const PAGE_WIDTH: f32 = 15.6 * 0.96 + 0.07;
pub const PAGE_HEIGHT: f32 = 21.45 * 1.07;
/// The page block's thickness in the reference book (its thickness 3.374): the block fills the
/// boards, and a design's leaves share it out.
pub const BLOCK_THICKNESS: f32 = 2.83;
/// The default `stack_thickness`: at it the leaves fill the block exactly.
const STACK_FULL: f32 = 0.632_022;
/// The two faces of a leaf sit this far either side of its curve (along the stack normal).
pub const FACE_OFFSET: f32 = 0.0035;
/// The reference book's thickness: a design's thickness is taken relative to it.
pub const MODEL_THICKNESS: f32 = 3.374;
/// Profile nodes across a page block.
pub const BLOCK_NODES: usize = 49;
/// Half a leaf step: how far the leaf under the cursor rises.
const CURSOR_LIFT: f32 = 0.0117;
/// Each board's root angle with the book open: 28°, so the two swing 2·28° in all between them.
const OPEN_ROOT: f32 = 28.0 * PI / 180.0;
/// A book opened at more than this many leaves in shows its endpapers first, and the leaves before its
/// place turn over together as the pages start to open.
const OPEN_RIFFLE: usize = 3;
/// Live leaves are drawn (and take the pointer) from this page progress on.
const REVEAL_AT: f32 = 0.25;
/// The reveal: leaf by leaf, 90 ms apart, each over 420 ms.
const REVEAL_STAGGER_MS: f32 = 90.0;
const REVEAL_MS: f32 = 420.0;
/// The landing: inside the heavily damped last 54° a leaf keeps at least this speed toward its side
/// (radians per 60 Hz frame), gathered at `LAND_GATHER` a frame, and lands on it. The spring alone
/// leaves it creeping the last few degrees for seconds, where its shape has stopped changing (the
/// pose's `smoothstep(0.03, 0.9, …)` holds it flat there), so the host would keep drawing for nothing.
const LAND_ZONE: f32 = 0.3 * PI;
const LAND_SPEED: f32 = 0.006;
const LAND_GATHER: f32 = 0.0006;
/// A leaf counts as landed (for a host's sound) as it comes within this of its stack: where its shape
/// has all but stopped changing.
const LAND_CUE: f32 = 0.3;
/// Several leaves in the air at once (a riffle) fly at this pace, radians per 60 Hz frame, for as
/// long as more than one flies; a lone leaf is back on its spring.
const RIFFLE_SPEED: f32 = 0.18;
const RIFFLE_GATHER: f32 = 0.35;

/// How a book is bound (a zine is set apart, by `Book::set_zine`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Binding {
    /// A hardcover: boards hinged at the spine, endpapers inside.
    #[default]
    Case,
    /// A paperback: its first and last leaves are a soft cover glued to the block's spine, turning
    /// as leaves do but stiffer on their way over (down to `COVER_BEND` of a page's bend half way, none
    /// at rest, where they lie on their stack as a page does; `COVER_CURL` of its curl).
    Paperback,
    /// Spiral-bound: its leaves (its first and last its covers) turn rigidly round a coil, by the
    /// rules `Book::set_bound` gives it (`SPIRAL`), and fold all the way back behind the book.
    Spiral,
    /// A board book: a hardcover's boards, and leaves of thick card that turn rigidly about the spine
    /// (`BOARDS`).
    Board,
    /// Thread-bound (stab-sewn, as East Asian books are): no boards and no glued spine, the block sewn
    /// through near its spine edge, its first and last leaves soft paper covers turning as leaves do,
    /// a little stiffer on their way over (down to `STAB_COVER_BEND` of a page's bend half way, none
    /// at rest, where they lie on their stack as a page does; `STAB_COVER_CURL` of its curl).
    Stab,
    /// Accordion-folded (a screenfold, as Mesoamerican codices and East Asian folded books are): one
    /// long strip folded back and forth, each leaf two of its panels folded at the fore-edge and joined
    /// to the next at the spine edge, so it turns flat about the fold (`ACCORDION`); no glued spine,
    /// its first and last leaves its boards.
    Accordion,
}

/// A spiral's left-hand leaf dragged on to the left by this share of the view's width folds the side
/// round behind the book when let go.
const FOLD_PULL: f32 = 0.12;

/// Vellum's leaves bend down to this share of a paper page's bend half way over (none at rest, where
/// they lie on their stack), and curl this share of its curl (`Book::set_stock`): stiffer, they go
/// over flatter and lift less under the hand.
pub const VELLUM: [f32; 2] = [0.72, 0.5];

/// A paperback's cover bends this share of a page's bend half way over, and curls this share of its curl.
pub const COVER_BEND: f32 = 0.45;
pub const COVER_CURL: f32 = 0.4;
/// A thread-bound book's paper cover bends this share of a page's bend, and curls this share of its
/// curl: paper a little heavier than its leaves, not card.
pub const STAB_COVER_BEND: f32 = 0.8;
pub const STAB_COVER_CURL: f32 = 0.75;

impl Binding {
    /// Its covers' bend and curl as shares of a page's, where its covers are leaves that bend.
    fn cover_feel(self) -> (f32, f32) {
        match self {
            Binding::Paperback => (COVER_BEND, COVER_CURL),
            Binding::Stab => (STAB_COVER_BEND, STAB_COVER_CURL),
            _ => (1.0, 1.0),
        }
    }
}

/// Where a pointer is over the open book: which half (left of the spine on screen), U from the spine
/// (0) to the fore-edge (1) and V from the foot (0) to the head (1), and the leaf under it if it is
/// on the fore-edge of that side's block (or of a bunch gathered there).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub left: bool,
    pub u: f32,
    pub v: f32,
    pub edge: Option<usize>,
}

/// The pointer over the canvas, between presses: its position (normalised device coordinates) and
/// what it is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hover {
    pub ndc: Vec2,
    pub hit: Option<Hit>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Idle,
    /// Pressed while leaves were in the air: they brake until a leaf is picked.
    Brake {
        x0: f32,
        y0: f32,
        t0: f64,
        left: bool,
        max_move: f32,
    },
    /// Pressed on a gathered bunch at the fore-edge: a flick (or letting go) turns it over.
    Edge {
        last: Vec2,
        last_t: f64,
        moved: f32,
        vel: f32,
        spent: bool,
    },
    /// Holding leaf `leaf`.
    Drag {
        leaf: usize,
        x0: f32,
        y0: f32,
        angle0: f32,
        last_x: f32,
        max_move: f32,
        snap_before: Option<f32>,
        left_half: bool,
    },
}

/// A static page block: leaves `lo..hi` as one mesh, with its top, middle and bottom surfaces.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub lo: usize,
    pub hi: usize,
    /// How far its reader's face is seated in off its place, in leaves: a block that has just taken a
    /// live leaf in shows its face where the leaf's was, along the leaf's middle, and settles out to
    /// the leaf's own face (half a leaf on). What is anchored to the leaves (the edge's sheets) goes
    /// by it.
    pub seat: f32,
    /// The surface facing the reader when the block lies flat, its middle, and the one on the board.
    pub layers: [[Vec2; BLOCK_NODES]; 3],
}

/// How the stack is cut into blocks this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocks {
    /// Closed: two halves, each following its board's flap.
    Halves,
    /// Opening or closing with the live leaves hidden: split at the reading position.
    Split,
    /// Open: either side of the live leaves.
    Live,
}

pub struct Book {
    pub params: Params,
    leaf_count: usize,
    /// The design's thickness over the reference book's.
    thickness: f32,
    /// The reading index: leaves lying on the left.
    split: usize,
    requested: Option<usize>,
    direction: i32,
    leaves: Vec<LiveLeaf>,
    page_changed: bool,
    last_dragged: Option<usize>,
    fired: bool,
    drop_start: Option<f64>,
    drop_scale: Vec<f32>,
    tip_fold: Vec<f32>,
    /// Whether a leaf's tip fold moved visibly this frame (a leaf landing creeps the last degree onto
    /// its stack for seconds, its fold easing after it).
    tip_easing: bool,
    /// A zine's rules, if it is one: a stapled booklet, every leaf live, no boards (its first and
    /// last leaves are covers).
    zine: Option<&'static dyn Zine>,
    binding: Binding,
    /// Rigid leaves' rules (a spiral's), and how far its left-hand side is folded round behind (0 …
    /// 1), where it is going, and how far left a drag of a left-hand leaf has pulled (a share of the
    /// view's width: past `FOLD_PULL`, letting go folds it).
    bound: Option<&'static dyn Bound>,
    fold: f32,
    folded: bool,
    fold_pull: f32,
    /// The open/close timeline, and its page progress this frame (1: open).
    look: Look,
    open: f32,
    prev_open: f32,
    closing: bool,
    revealed_at: Option<f64>,
    /// The front board's hover peek, and whether the pointer is over the closed book.
    peek: f32,
    peek_hover: bool,
    /// The boards' flaps (root angles) from the closed book's spin.
    flaps: [f32; 2],
    /// The boards' root angles this frame (front, back).
    alpha: [f32; 2],
    /// The closed book's halves following their boards, and the open book's page frame.
    fans: [BlockSpring; 2],
    frame: BlockSpring,
    eased: f32,
    push: f32,
    /// The side the cursor pushes from (−1 left, +1 right; 0 none yet, or reading on a phone), and
    /// the push a change of side cross-fades from, since `push_flip_at`.
    push_side: f32,
    push_from: f32,
    push_flip_at: f64,
    /// The cursor's last x across the canvas (−1…1), kept when it leaves: what the push follows.
    pointer_x: Option<f32>,
    /// Reading on a phone: the page in view (−1 left, +1 right) pushes instead of the cursor.
    read_side: Option<f32>,
    grip: Grip,
    cooldown_until: f64,
    hover: Option<Hover>,
    now: f64,
    instant: bool,
    blocks: [Block; 3],
    blocks_mode: Blocks,
    /// Leaves turning together, a reading index waiting for it to land, and when the pointer left
    /// the fore-edge of a gathered bunch (and when it was last probed).
    chunk: Option<Chunk>,
    goal: Option<usize>,
    /// Opening at a place more than `OPEN_RIFFLE` leaves in: the place, while the book shows its
    /// endpapers and waits for the pages to start opening.
    opening_to: Option<usize>,
    edge_left_at: Option<f64>,
    probed_at: f64,
    covers: [Cover; 2],
    moving: bool,
    /// Leaves that have come down onto a stack, and how fast the last one came (radians a second).
    landings: u32,
    landing_speed: f32,
    /// Its leaves' stock: how much of a page's bend and of its curl they take (1, 1 for paper).
    stock: [f32; 2],
}

impl Book {
    /// A book of `leaf_count` leaves (at least 2) open at `split`, `thickness` relative to the
    /// reference book.
    pub fn new(leaf_count: usize, split: usize, thickness: f32, params: Params) -> Self {
        let leaf_count = leaf_count.max(2);
        let split = split.min(leaf_count - 1);
        let empty_block = Block { lo: 0, hi: 0, seat: 0.0, layers: [[Vec2::ZERO; BLOCK_NODES]; 3] };
        let empty_cover = Cover::hinged(0.0, 0.0, true, PAGE_WIDTH);
        let mut book = Self {
            params,
            leaf_count,
            thickness: thickness.max(0.05),
            split,
            requested: None,
            direction: 1,
            leaves: Vec::new(),
            page_changed: false,
            last_dragged: None,
            fired: false,
            drop_start: None,
            drop_scale: vec![0.0; WINDOW],
            tip_fold: vec![0.0; WINDOW],
            tip_easing: false,
            zine: None,
            binding: Binding::Case,
            bound: None,
            fold: 0.0,
            folded: false,
            fold_pull: 0.0,
            look: Look::new(true),
            open: 1.0,
            prev_open: 1.0,
            closing: false,
            revealed_at: Some(f64::NEG_INFINITY),
            peek: 0.0,
            peek_hover: false,
            flaps: [0.0; 2],
            alpha: [0.0; 2],
            fans: [BlockSpring::default(); 2],
            frame: BlockSpring::default(),
            eased: 0.0,
            push: 0.0,
            push_side: 0.0,
            push_from: 0.0,
            push_flip_at: f64::NEG_INFINITY,
            pointer_x: None,
            read_side: None,
            grip: Grip::Idle,
            cooldown_until: f64::NEG_INFINITY,
            hover: None,
            now: 0.0,
            instant: false,
            blocks: [empty_block.clone(), empty_block.clone(), empty_block],
            blocks_mode: Blocks::Live,
            chunk: None,
            goal: None,
            opening_to: None,
            edge_left_at: None,
            probed_at: f64::NEG_INFINITY,
            covers: [empty_cover.clone(), empty_cover],
            moving: false,
            landings: 0,
            landing_speed: 0.0,
            stock: [1.0; 2],
        };
        let w = book.window();
        let first = book.window_first();
        book.leaves = (first..first + w).map(|leaf| LiveLeaf::new(leaf, if leaf < split { PI } else { 0.0 })).collect();
        book.eased = book.reading_target();
        book.settle_springs();
        book.pose();
        book
    }

    /// Opens (`true`) or closes the book: the boards swing, then the pages follow. With reduced motion
    /// (`set_instant`) it lands at once.
    pub fn set_open(&mut self, open: bool) {
        if self.instant {
            self.look.set(open);
            self.open = self.look.page;
            self.prev_open = self.open;
            self.revealed_at = open.then_some(f64::NEG_INFINITY);
            if open {
                self.snap_all();
            }
            self.settle_springs();
            self.pose();
        } else if open {
            // From shut (not a book still closing), a place well in starts at the endpapers.
            if self.zine.is_none() && self.look.page <= 0.0 && self.split > OPEN_RIFFLE && self.chunk.is_none() {
                self.opening_to = Some(self.split);
                self.split = 0;
                self.requested = None;
                self.place_window(true);
                self.snap_all();
                self.eased = self.reading_target();
            }
            self.look.open();
        } else {
            self.grip = Grip::Idle;
            self.look.close();
            // Shut before its leaves went over: it keeps its place.
            if let Some(to) = self.opening_to.take() {
                self.split = to;
                self.place_window(true);
                self.snap_all();
                self.eased = self.reading_target();
            }
        }
        self.moving = true;
    }

    /// Whether the book is open or opening.
    pub fn is_open(&self) -> bool {
        self.look.opening()
    }

    /// The boards' swing (0 closed … 1 open) and the pages' reveal.
    pub fn cover_progress(&self) -> f32 {
        self.look.cover
    }

    /// While set, an opening book's boards wait to swing (on a shelf, until it has come forward).
    pub fn hold_open(&mut self, hold: bool) {
        self.look.hold = hold;
    }

    pub fn page_progress(&self) -> f32 {
        self.open
    }

    /// Whether the live leaves are drawn (and take the pointer).
    pub fn leaves_shown(&self) -> bool {
        self.revealed_at.is_some()
    }

    /// How the stack is cut into blocks this frame.
    pub fn blocks_mode(&self) -> Blocks {
        self.blocks_mode
    }

    /// The pointer is over the closed book (the front board peeks open a little).
    pub fn set_peek(&mut self, hovered: bool) {
        if hovered != self.peek_hover {
            self.peek_hover = hovered;
            self.moving = true;
        }
    }

    /// The boards' flaps from the closed book's spin: root angles, front and back.
    pub fn set_flaps(&mut self, front: f32, back: f32) {
        let f = [front.max(0.0), back.max(0.0)];
        if f != self.flaps {
            self.flaps = f;
            self.moving = true;
        }
    }

    /// The boards' root angles this frame: front, back.
    pub fn board_angles(&self) -> [f32; 2] {
        self.alpha
    }

    /// Half the stack's thickness: the closed block spans this either side of the frame's origin.
    pub fn stack_half(&self) -> f32 {
        0.5 * self.leaf_count as f32 * self.leaf_step()
    }

    /// Where the closed book's halves part.
    pub fn half_split(&self) -> usize {
        (self.leaf_count - 1) / 2
    }

    /// Reading progress for the boards and the page frame: what the open book's swing is shared out
    /// by, faded in with the boards' swing (a shut book's boards stay shut wherever it is open at).
    fn board_reading(&self) -> f32 {
        self.pushed() * self.look.cover
    }

    /// The boards' root angles from the timeline, the peek and the flaps. A zine has none to draw;
    /// its stand-ins follow its outer leaves (they bound the spread for picking).
    fn board_targets(&self) -> [f32; 2] {
        if let Some(z) = self.zine {
            let [l, r] = z.ends(self);
            return [l.max(0.0) / CHAIN_GAIN, (-r).max(0.0) / CHAIN_GAIN];
        }
        let n = self.board_reading();
        let front = self.flaps[0].max(self.look.cover * OPEN_ROOT * (2.0 - 2.0 * n)) + self.peek;
        let back = self.flaps[1].max(2.0 * n * OPEN_ROOT);
        [front, back]
    }

    /// The closed halves follow their boards' flaps and peek only (the open book's pages follow the
    /// page system), fading out before the pages start to move.
    fn fan_targets(&self) -> [f32; 2] {
        let gate = 1.0 - smoothstep(0.3, 0.5, self.look.cover);
        let look = self.look.cover;
        [BlockSpring::target(self.flaps[0] + self.peek, look) * gate, BlockSpring::target(self.flaps[1], look) * gate]
    }

    /// A zine's spread lies level: its frame turns its right-hand leaves flat (a book's frame turns
    /// with the reading directly, see `frame_yaw`).
    fn frame_target(&self) -> f32 {
        self.zine.map_or(0.0, |z| -z.ends(self)[1])
    }

    /// Every spring at its target, at once.
    fn settle_springs(&mut self) {
        self.alpha = self.board_targets();
        let fans = self.fan_targets();
        self.fans = [BlockSpring::at(fans[0]), BlockSpring::at(fans[1])];
        self.frame = BlockSpring::at(self.frame_target());
    }

    pub fn leaf_count(&self) -> usize {
        self.leaf_count
    }

    /// The reading index: how many leaves lie on the left.
    pub fn split(&self) -> usize {
        self.split
    }

    /// Where the reading index is heading: a turn or jump asked for, or the far side of leaves
    /// turning together (not a bunch only gathered at the edge); otherwise where it is.
    pub fn heading(&self) -> usize {
        let chunk = self.chunk.as_ref().and_then(|c| match c.phase {
            Phase::Turn => Some(c.to()),
            Phase::Release { target } if target > 0.5 => Some(c.to()),
            _ => None,
        });
        self.goal.or(self.requested).or(chunk).or(self.opening_to).unwrap_or(self.split)
    }

    /// One leaf's thickness in the stack.
    pub fn leaf_step(&self) -> f32 {
        BLOCK_THICKNESS * self.thickness / self.leaf_count as f32 * self.params.stack_thickness / STACK_FULL
    }

    /// The live leaves, in leaf order.
    pub fn live(&self) -> &[LiveLeaf] {
        &self.leaves
    }

    /// The left (0) or right (1) block, or (2) the leaves turning together (empty when none are).
    pub fn block(&self, side: usize) -> &Block {
        &self.blocks[side.min(2)]
    }

    /// The leaves turning together, if any.
    pub fn chunk(&self) -> Option<&Chunk> {
        self.chunk.as_ref()
    }

    /// The reading position, a fraction of a leaf in between while a chunk turns.
    pub fn split_f(&self) -> f32 {
        self.chunk.as_ref().map_or(self.split as f32, Chunk::split)
    }

    /// The left (0, front) or right (1, back) board.
    pub fn cover(&self, side: usize) -> &Cover {
        &self.covers[side.min(1)]
    }

    /// The page frame's turn about the spine (radians, toward the reader from the right): the frame
    /// rolls as reading progresses, so that at the middle of the book the pages rise from the gutter
    /// and curl over to either side. Half a turn over the whole book, the push included, taken
    /// directly (the book turns rigidly with the leaf in flight and the cursor, as the leaves and
    /// blocks curl back against it by the same amount); a zine's follows its spread through a spring.
    pub fn frame_yaw(&self) -> f32 {
        if self.zine.is_some() {
            self.frame.yaw
        } else {
            PI * self.board_reading()
        }
    }

    /// Reading progress with the cursor's push: what the stacks' droop, the leaves' lie, the boards
    /// and the page frame all follow.
    pub fn pushed(&self) -> f32 {
        clamp01(self.progress() + self.push)
    }

    /// Reading progress as drawn: the leaves left of the live ones and each live leaf's share of its
    /// turn (its drawn angle over π), over the leaves that can turn. At rest it is the reading
    /// index's share; while leaves turn it rolls with them, without a step anywhere along a turn.
    /// Leaves turning together count as their chunk does; a zine's eases to its reading index.
    pub fn progress(&self) -> f32 {
        if self.zine.is_some() || self.chunk.is_some() || self.leaves.is_empty() {
            return if self.zine.is_some() { self.eased } else { self.reading_target() };
        }
        clamp01((self.leaves[0].leaf as f32 + self.turned(0.0)) / (self.leaf_count - 1) as f32)
    }

    /// The live leaves' shares of their turns, summed: a leaf's runs from `rest` off lying on the
    /// right to `rest` short of lying on the left.
    fn turned(&self, rest: f32) -> f32 {
        let mut n = 0.0;
        for l in &self.leaves {
            n += clamp01((l.render_angle - rest) / (PI - 2.0 * rest));
        }
        n
    }

    /// Whether anything is still moving (the host keeps drawing frames while it is).
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// How many times leaves have come down onto a stack (counted as they reach its last few degrees,
    /// several in one frame once), and how fast the last came, radians a second: for a host's sound.
    pub fn landings(&self) -> (u32, f32) {
        (self.landings, self.landing_speed)
    }

    /// Whether a press holds a leaf (or brakes the leaves in the air).
    pub fn is_held(&self) -> bool {
        self.grip != Grip::Idle
    }

    /// With reduced motion, turns land at once.
    pub fn set_instant(&mut self, on: bool) {
        self.instant = on;
    }

    /// Asks for a turn: `dir` > 0 forward, < 0 back. Returns whether the reading index will change.
    pub fn flip(&mut self, dir: i32) -> bool {
        self.look.opening() && self.request_turn(dir.signum())
    }

    /// Goes to reading index `index`: a few leaves turn one by one, more turn over together as one
    /// chunk; a closed book just moves its place. Returns whether the index will change.
    pub fn go_to(&mut self, index: usize) -> bool {
        let index = index.min(self.leaf_count - 1);
        self.moving = true;
        self.opening_to = None;
        if !self.look.opening() || !self.leaves_shown() {
            if index == self.split {
                return false;
            }
            self.direction = if index > self.split { 1 } else { -1 };
            self.split = index;
            self.requested = None;
            self.grip = Grip::Idle;
            self.place_window(true);
            self.snap_all();
            self.eased = self.reading_target();
            return true;
        }
        if self.chunk.is_some() {
            self.goal = Some(index);
            return index != self.split;
        }
        self.requested = Some(index);
        index != self.split
    }

    /// Starts `count` leaves turning together from the reading position, forward or back.
    fn start_chunk(&mut self, to: usize, gesture: bool) {
        let from = self.split;
        let (lo, hi) = (from.min(to), from.max(to));
        self.grip = Grip::Idle;
        self.requested = None;
        self.direction = if to > from { 1 } else { -1 };
        let mut chunk = Chunk::new(lo, hi, to > from, gesture, self.now);
        // A jump's chunk takes the place of the live leaves it gathers: its face starts where the top
        // leaf's was (a gathered bunch's top leaf stays live over it).
        if !gesture && self.leaves_shown() {
            chunk.seat = 0.5;
        }
        self.chunk = Some(chunk);
        self.moving = true;
    }

    fn request_turn(&mut self, dir: i32) -> bool {
        // A turn asked for while opening turns from where it shows (the endpapers).
        self.opening_to = None;
        let from = self.requested.unwrap_or(self.split) as i64;
        let to = (from + i64::from(dir)).clamp(0, self.leaf_count as i64 - 1) as usize;
        if to as i64 == from {
            return false;
        }
        self.requested = Some(to);
        self.moving = true;
        true
    }

    fn reading_target(&self) -> f32 {
        self.split_f() / (self.leaf_count - 1) as f32
    }

    /// How many leaves are live.
    fn window(&self) -> usize {
        if self.zine.is_some() {
            self.leaf_count
        } else {
            WINDOW.min(self.leaf_count)
        }
    }

    /// Makes this a zine (at most 32 leaves) with its rules (`ZINE`), or (`None`) a book again: every
    /// leaf live, its own paper, no boards.
    pub fn set_zine(&mut self, zine: Option<&'static dyn Zine>) {
        if zine.is_some() == self.zine.is_some() || self.leaf_count > ZINE_MAX {
            return;
        }
        self.zine = zine;
        let w = self.window();
        self.drop_scale = vec![0.0; w];
        self.tip_fold = vec![0.0; w];
        let first = self.window_first();
        let split = self.split;
        self.leaves = (first..first + w).map(|leaf| LiveLeaf::new(leaf, if leaf < split { PI } else { 0.0 })).collect();
        self.settle_springs();
        self.pose();
    }

    pub fn is_zine(&self) -> bool {
        self.zine.is_some()
    }

    /// Binds the book as `binding` (a book is a hardcover until told otherwise).
    pub fn set_binding(&mut self, binding: Binding) {
        self.binding = binding;
        self.pose();
    }

    pub fn binding(&self) -> Binding {
        self.binding
    }

    /// Whether its first and last leaves are its covers (a zine's, a paperback's, a spiral's, a
    /// thread-bound book's or an accordion's), with no boards hinged at a spine.
    pub fn paper_covers(&self) -> bool {
        self.zine.is_some() || matches!(self.binding, Binding::Paperback | Binding::Spiral | Binding::Stab | Binding::Accordion)
    }

    /// Its leaves' stock: `bend` of a paper page's bend as they turn, `curl` of its curl under the hand
    /// and in flight (vellum, stiffer than paper: `VELLUM`).
    pub fn set_stock(&mut self, [bend, curl]: [f32; 2]) {
        self.stock = [bend, curl];
        self.pose();
    }

    /// Gives its leaves rigid rules (a spiral's, `SPIRAL`), or (`None`) none.
    pub fn set_bound(&mut self, bound: Option<&'static dyn Bound>) {
        self.bound = bound;
        self.pose();
    }

    pub fn bound(&self) -> Option<&'static dyn Bound> {
        self.bound
    }

    /// Folds a spiral's left-hand side all the way round behind the book (`true`), or back. Returns
    /// whether it will move.
    pub fn set_folded(&mut self, folded: bool) -> bool {
        let moves = self.bound.is_some_and(|b| b.folds()) && folded != self.folded;
        if moves {
            self.folded = folded;
            self.moving = true;
        }
        moves
    }

    /// How far a spiral's left-hand side is folded round behind (0 … 1), and whether it is going there.
    pub fn fold(&self) -> (f32, bool) {
        (self.fold, self.folded)
    }

    fn window_first(&self) -> usize {
        let w = self.window() as isize;
        let max_first = self.leaf_count as isize - w;
        let s = self.split as isize;
        let first = if self.direction >= 0 { s - LOOK_BEHIND as isize } else { s - (w - 1) + LOOK_BEHIND as isize };
        first.clamp(0, max_first) as usize
    }

    fn slot(&self, leaf: usize) -> Option<usize> {
        self.leaves.iter().position(|l| l.leaf == leaf)
    }

    /// Every live leaf onto its side, at rest.
    fn snap_all(&mut self) {
        let split = self.split;
        for l in &mut self.leaves {
            let side = if l.leaf < split { PI } else { 0.0 };
            let leaf = l.leaf;
            l.reset(leaf, side, l.hide_frames.max(1));
        }
        self.last_dragged = None;
    }

    /// A pending change of the reading index: the leaf it concerns gets its snap and a kick.
    fn apply_request(&mut self) {
        // A chunk in flight finishes first.
        if self.chunk.is_some() {
            return;
        }
        let Some(to) = self.requested.take() else { return };
        let from = self.split;
        if to == from {
            return;
        }
        if to.abs_diff(from) > 3 && self.open >= 0.94 {
            self.start_chunk(to, false);
            return;
        }
        self.page_changed = true;
        self.split = to;
        self.direction = if to > from { 1 } else { -1 };
        if to.abs_diff(from) > 3 {
            // Not open enough for a chunk to show: it lands at once.
            self.grip = Grip::Idle;
            self.place_window(true);
            self.snap_all();
            self.eased = self.reading_target();
            return;
        }
        let (leaf, snap, omega) = if to > from { (from, PI, 0.08) } else { (to, 0.0, -0.08) };
        if let Some(i) = self.slot(leaf) {
            let l = &mut self.leaves[i];
            l.snap = Some(snap);
            l.omega = omega;
            l.brake_start = None;
            // This turn is counted: the kicked leaf must not report it again when it crosses upright
            // (a click releases the leaf it took, which would otherwise count its own flight).
            if self.last_dragged == Some(leaf) {
                self.fired = true;
            }
        }
    }

    /// Slides the window of live leaves to the reading position at once. A leaf that leaves it goes
    /// once it rests on its side (at once, `force`d); one still in the air stays live, the window
    /// running on past it with leaves of its own, until it lands (up to `LIVE_MAX` leaves, past which
    /// the farthest goes).
    fn place_window(&mut self, force: bool) {
        let first = self.window_first();
        let last = first + self.window() - 1;
        // A leaf handed over between a block and the window keeps its face where it was. A block's
        // face is its top leaf's own, half a leaf off the leaf's middle, and a live leaf is drawn along
        // its middle: so a leaf going live starts seated half a leaf off (at the block's face it was),
        // a block taking one in starts half a leaf in (at the leaf's middle), and both settle. (They
        // changed places at once: on a thick-leaved book the page's end moved three or four pixels on
        // that frame.) Not when the window is placed at once: nothing was showing where it lands.
        let seat = if force || !self.leaves_shown() { 0.0 } else { 0.5 };
        while self.leaves.first().is_some_and(|l| l.leaf < first && (force || l.rests_on(PI))) {
            self.leaves.remove(0);
            self.blocks[0].seat = seat;
        }
        while self.leaves.last().is_some_and(|l| l.leaf > last && (force || l.rests_on(0.0))) {
            self.leaves.pop();
            self.blocks[1].seat = seat;
        }
        if self.leaves.is_empty() {
            self.leaves.push(self.fresh(first));
        }
        while let Some(next) = self.leaves.last().map(|l| l.leaf + 1).filter(|&n| n <= last) {
            let mut l = self.fresh(next);
            l.seat = seat;
            self.leaves.push(l);
        }
        while let Some(prev) = self.leaves[0].leaf.checked_sub(1).filter(|&p| p >= first) {
            let mut l = self.fresh(prev);
            l.seat = -seat;
            self.leaves.insert(0, l);
        }
        while self.leaves.len() > LIVE_MAX {
            if self.leaves[0].leaf < first {
                self.leaves.remove(0);
            } else {
                self.leaves.pop();
            }
        }
        // The per-leaf arrays follow the window's size (a leaf beyond it lies on its stack, unfolded).
        let n = self.leaves.len();
        let drop = self.drop_scale.last().copied().unwrap_or(0.0);
        self.drop_scale.resize(n, drop);
        self.tip_fold.resize(n, 0.0);
        if let Grip::Drag { leaf, .. } = self.grip {
            if self.slot(leaf).is_none() {
                self.grip = Grip::Idle;
            }
        }
    }

    /// Leaf `leaf` made live, lying flat on its side (hidden its first 3 frames).
    fn fresh(&self, leaf: usize) -> LiveLeaf {
        let left = leaf < self.split;
        let mut l = LiveLeaf::new(leaf, if left { PI } else { 0.0 });
        l.hide_frames = 3;
        let reading = self.reading_target();
        self.pose_leaf(&mut l, if left { 1.0 - reading } else { -reading });
        l
    }

    /// Poses a freshly recycled leaf flat on its side with curl amplitude `live_curl`.
    fn pose_leaf(&self, l: &mut LiveLeaf, live_curl: f32) {
        let p = &self.params;
        let fill = live_curl.abs();
        let c = Curve::new(
            p.sweep(),
            front_relax(fill, p.page_front_power, 0.0),
            p.end_reverse,
            p.reverse_power,
            thin_ramp(fill, p.thin_ramp_start),
            self.thin(),
            live_curl,
        );
        let n = self.leaf_step();
        integrate(|u| c.theta(u), PAGE_WIDTH, (self.level() - l.leaf as f32) * n, &mut l.nodes);
        let off = self.stack_offset();
        for v in &mut l.nodes {
            v.y += off;
        }
    }

    fn thin(&self) -> Thin {
        Thin { head: self.params.thin_head, turn_start: self.params.thin_turn_start, turn_end: self.params.thin_turn_end }
    }

    /// The level the stack is laid out about: the leaf whose line the others' are offset from, each
    /// by its distance through the stack. At rest it is the reading index; while leaves turn it rolls
    /// with them, each live leaf counting for its share of its turn, and with leaves turning together
    /// it is where their chunk is. A leaf within `LEVEL_REST` of lying on a side counts as lying
    /// there: one coming to rest leaves the window before it has quite landed, and a leaf at rest is
    /// never exactly on its side, so the level is the reading index exactly whenever nothing turns.
    /// (It was the reading index itself, which steps a whole leaf on the frame a turn is asked for:
    /// every leaf and both blocks were laid out afresh about the next leaf's line on that frame, and
    /// wherever the stack curves their edges moved a share of a leaf's thickness at once, three
    /// pixels on a thick book.)
    pub(crate) fn level(&self) -> f32 {
        if self.zine.is_some() || self.chunk.is_some() || self.leaves.is_empty() {
            return self.split_f();
        }
        self.leaves[0].leaf as f32 + self.turned(LEVEL_REST)
    }

    /// Shifts the whole stack so it stays centred on the frame's origin whatever its level.
    fn stack_offset(&self) -> f32 {
        ((self.leaf_count as f32 - 1.0) * 0.5 - self.level()) * self.leaf_step()
    }

    /// One frame: `dt` seconds since the last (clamped to 0.05), `now_ms` the clock the pointer events
    /// use (milliseconds).
    pub fn step(&mut self, dt: f32, now_ms: f64) {
        let raw = dt.max(0.0);
        let dt = raw.min(0.05) * self.params.time_scale;
        let fdt = 60.0 * dt;
        self.now = now_ms;
        if let Some(z) = self.zine {
            z.paper(&mut self.params);
        }
        // The timeline runs on the clock every other rule here does: a frame steps it by 50 ms at most,
        // so a late frame (a host waking from sleep, a stall) can't swing the boards open or shut at once.
        self.look.step(dt * 1000.0);
        self.prev_open = self.open;
        self.open = self.look.page;
        if self.open < self.prev_open && self.prev_open > 0.82 {
            self.closing = true;
        } else if (self.open > self.prev_open && self.prev_open < 0.12) || self.open > 0.985 {
            self.closing = false;
        }
        // The live leaves show from a quarter of the way in, each snapped flat on its side.
        if self.open >= REVEAL_AT && self.revealed_at.is_none() {
            self.revealed_at = Some(now_ms);
            self.grip = Grip::Idle;
            self.snap_all();
        } else if self.open < REVEAL_AT && self.revealed_at.is_some() {
            self.revealed_at = None;
            self.grip = Grip::Idle;
        }
        for l in &mut self.leaves {
            l.hide_frames = l.hide_frames.saturating_sub(1);
        }
        self.brake_timer();
        // The pages start to open: the leaves before the place turn over together.
        if self.open > 0.0 && self.look.opening() && self.chunk.is_none() {
            if let Some(to) = self.opening_to.take() {
                self.start_chunk(to, false);
            }
        }
        self.apply_request();
        self.step_chunk(dt);
        self.place_window(false);
        // The chunk draws the leaves in it, but for a gathered chunk's top leaf, which turns on it.
        let pressed = matches!(self.grip, Grip::Edge { .. });
        let (lo, hi, handoff) = self.chunk.as_ref().map_or((0, 0, None), |c| (c.lo, c.hi, c.handoff()));
        for l in &mut self.leaves {
            l.handoff = (handoff == Some(l.leaf)).then_some(pressed);
            l.chunked = (lo..hi).contains(&l.leaf) && l.handoff.is_none();
        }
        // Frames longer than 1/60 s run the controller in 60 Hz substeps, so a slow display turns
        // pages at the reference pace (the rules are written per 60 Hz frame).
        let substeps = fdt.ceil().max(1.0);
        for _ in 0..substeps as usize {
            self.control(fdt / substeps);
        }
        let chunk_angle = self.chunk.as_ref().map(Chunk::angle);
        for l in &mut self.leaves {
            l.render_angle = ease_pf(l.render_angle, l.angle, 0.85, fdt);
            if self.instant && !l.dragging {
                l.render_angle = l.angle;
            }
            if let (Some(_), Some(a)) = (l.handoff, chunk_angle) {
                (l.angle, l.render_angle, l.omega) = (a, a, 0.0);
            }
        }
        // Closed (and not turning a chunk): every leaf sits on its target.
        if self.open <= 0.01 {
            self.tip_fold.iter_mut().for_each(|t| *t = 0.0);
            for l in &mut self.leaves {
                if let Some(s) = l.snap {
                    if (l.angle - s).abs() > 0.01 || l.omega.abs() > 0.001 {
                        l.angle = s;
                        l.render_angle = s;
                        l.omega = 0.0;
                    }
                }
            }
        }
        let target = self.reading_target();
        self.eased = ease_pf(self.eased, target, 0.25, fdt);
        if (self.eased - target).abs() < 5e-4 {
            self.eased = target;
        }
        let push_settled = self.update_push(dt);
        // Rigid leaves (a spiral's) fold round, or back.
        let fold_was = self.fold;
        if let Some(b) = self.bound {
            b.step(self, fdt);
        }
        // The boards, the closed halves and the page frame.
        let peek_before = self.peek;
        self.peek = cover::ease_peek(self.peek, self.peek_hover && self.grip == Grip::Idle, self.look.cover, fdt);
        self.alpha = self.board_targets();
        let fan_targets = self.fan_targets();
        let look = self.look.cover;
        for (spring, t) in self.fans.iter_mut().zip(fan_targets) {
            spring.step(t, look, dt, fdt);
        }
        let frame_target = self.frame_target();
        if self.zine.is_some() {
            self.frame.step(frame_target, look, dt, fdt);
        }
        self.update_hover();
        self.update_gather();
        let ((_, cover_curl), stock_curl) = (self.binding.cover_feel(), self.stock[1]);
        let last = self.leaf_count - 1;
        for l in &mut self.leaves {
            l.update_flop(&self.params, fdt, now_ms);
            let pointer_y = self.hover.map_or(0.0, |h| h.ndc.y.clamp(-1.0, 1.0));
            l.update_curl(&self.params, self.open, dt, fdt, pointer_y);
            // A paperback's cover (a thread-bound book's) curls less than its pages; vellum less than paper.
            if l.leaf == 0 || l.leaf == last {
                l.curl_uniforms.amount *= cover_curl;
            }
            l.curl_uniforms.amount *= stock_curl;
            // A gathered chunk takes on its top leaf's curl, which goes as they come down over.
            if let Some(c) = self.chunk.as_mut().filter(|_| l.handoff.is_some()) {
                l.curl_uniforms.amount *= 1.0 - smoothstep(0.6, 0.95, c.progress);
                (c.curl, c.grab_v) = (l.curl_uniforms, l.grab_v);
            }
        }
        self.update_cursor_lift(raw.min(0.25));
        self.pose();
        // A leaf seated off its place settles from the frame after it first shows.
        let k = (-SEAT_RATE * dt).exp();
        for l in self.leaves.iter_mut().filter(|l| l.visible()) {
            l.seat *= k;
            if l.seat.abs() < 0.01 {
                l.seat = 0.0;
            }
        }
        // A block's face settles at a steady pace, half a leaf in a sixth of a second: the page on it is
        // in view, and easing out from full speed (as a leaf's seat does) showed as the page holding
        // back for a frame while the stack rolled on.
        for b in &mut self.blocks {
            b.seat = (b.seat - 3.0 * dt).max(0.0);
        }
        let w = self.leaves.len();
        let drop_running = self.drop_start.is_some_and(|t| now_ms - t < (50.0 * w as f64 + 450.0));
        let reveal_ms = if self.zine.is_some() { 2000.0 } else { REVEAL_STAGGER_MS * (w as f32 - 1.0) + REVEAL_MS };
        let reveal_running = self.revealed_at.is_some_and(|t| now_ms - t < f64::from(reveal_ms));
        self.moving = self.grip != Grip::Idle
            || self.requested.is_some()
            || self.chunk.is_some()
            || self.look.moving()
            || drop_running
            || reveal_running
            || !push_settled
            || self.eased != target
            || self.peek != peek_before
            || self.fold != fold_was
            || (self.zine.is_some() && !self.frame.settled(frame_target))
            || self.fans.iter().zip(fan_targets).any(|(s, t)| !s.settled(t))
            || self.leaves.iter().any(|l| l.unsettled() || l.brake_start.is_some() || l.easing())
            || self.blocks[0].seat + self.blocks[1].seat != 0.0
            // The tip fold only spaces out leaves in the air: its slow tail (a leaf creeping the last
            // degree onto its stack) doesn't keep frames coming.
            || (self.tip_easing && self.leaves.iter().any(|l| l.angle > 0.01 && l.angle < PI - 0.01));
    }

    /// Moves the chunk on; when it lands over, the reading index moves to it and every live leaf
    /// snaps to its side. Once it has gone, a reading index asked for meanwhile follows.
    fn step_chunk(&mut self, dt: f32) {
        let now = self.now;
        let Some(c) = &mut self.chunk else { return };
        if c.step(dt, now) {
            let (to, forward) = (c.to(), c.forward);
            self.split = to;
            self.direction = if forward { 1 } else { -1 };
            self.place_window(true);
            self.snap_all();
            // The leaves at the new place take over from the faces the chunk and the block under it
            // showed: each starts where that face was and settles into its own place.
            for l in &mut self.leaves {
                l.seat = if l.leaf < to { -0.5 } else { 0.5 };
            }
            // They lie as the blocks did, opened out all the way: the reveal a book opens with, which
            // a book opened at a place well in is still in the middle of when its leaves land, is not
            // played on them (they showed up flatter than the page they took over from, and dimmer).
            if self.zine.is_none() && self.revealed_at.is_some() {
                self.revealed_at = Some(f64::NEG_INFINITY);
            }
        }
        if self.chunk.as_ref().is_some_and(Chunk::finished) {
            self.chunk = None;
            if let Some(goal) = self.goal.take() {
                self.requested = Some(goal);
            }
        }
    }

    /// Hovering a block's fore-edge gathers the leaves from the reading position down to the one
    /// under the pointer, if that is two or more; leaving the edge for 90 ms lets them down again.
    fn update_gather(&mut self) {
        let now = self.now;
        let edge = self.hover.and_then(|h| h.hit).filter(|h| h.u > 0.8 && h.edge.is_some());
        let split = self.split;
        let last = self.leaf_count - 1;
        let count = |h: &Hit, _: usize| gather_count(h, split, last);
        match &mut self.chunk {
            Some(c) if c.phase == Phase::Gather => {
                let pressed = matches!(self.grip, Grip::Edge { .. });
                match edge.filter(|h| h.left != c.forward) {
                    Some(h) => {
                        self.edge_left_at = None;
                        // Re-gathers as the pointer moves along the edge (a press re-gathers on its own).
                        if !pressed {
                            let n = count(&h, if c.forward { last - split } else { split });
                            if n >= 2 {
                                (c.lo, c.hi) = if c.forward { (split, split + n) } else { (split - n, split) };
                            }
                        }
                    }
                    None if !pressed => {
                        let since = *self.edge_left_at.get_or_insert(now);
                        if now - since > 90.0 {
                            c.release(false);
                            self.edge_left_at = None;
                        }
                    }
                    None => {}
                }
            }
            Some(_) => {}
            None => {
                let Some(h) = edge else { return };
                let idle = self.grip == Grip::Idle && self.requested.is_none() && !self.leaves.iter().any(LiveLeaf::unsettled);
                if !idle || self.open < 0.985 || !self.leaves_shown() || now - self.probed_at < 40.0 {
                    return;
                }
                self.probed_at = now;
                let available = if h.left { split } else { last - split };
                let n = count(&h, available);
                if n >= 2 {
                    self.start_chunk(if h.left { split - n } else { split + n }, true);
                }
            }
        }
    }

    /// The leaf controller (one call per frame for all live leaves).
    fn control(&mut self, fdt: f32) {
        let w = self.leaves.len();
        let current = self.split as isize - self.leaves[0].leaf as isize;
        let damping = self.params.damping;
        let tip_setting = self.params.tip_fold;
        let mut tip_easing = false;
        let now = self.now;
        let progress = self.open;
        let closing = self.closing;
        // Before the pages are a fifth of the way out (and while closing) every leaf stands upright.
        let hold = !closing && progress < 0.2;
        let allow_turns = progress > 0.3 && !(closing && progress < 0.96);
        // A. The gravity drop: the bottom leaf first, 50 ms apart, each over 400 ms; closing, it fades.
        if closing && progress > 0.0 {
            for d in self.drop_scale.iter_mut() {
                *d *= 0.98f32.powf(fdt);
                if *d < 0.001 {
                    *d = 0.0;
                }
            }
            self.drop_start = None;
        } else if !hold && progress > 0.01 {
            let start = *self.drop_start.get_or_insert(now);
            for (i, d) in self.drop_scale.iter_mut().enumerate().take(w) {
                let t = (now - start) as f32 - (50.0 + (w - 1 - i) as f32 * 50.0);
                *d = smoothstep01(t / 400.0);
            }
        } else if progress <= 0.01 {
            self.drop_start = None;
            self.drop_scale.iter_mut().for_each(|d| *d = 0.0);
        }
        // B. Leaves flying to a side on their own.
        let flyers = self
            .leaves
            .iter()
            .filter(|l| {
                !l.dragging && l.handoff.is_none() && l.brake_start.is_none() && matches!(l.snap, Some(s) if s != FRAC_PI_2 && (l.angle - s).abs() > 0.15)
            })
            .count();
        let mut turns = 0i32;
        let mut landed: Option<f32> = None;
        for i in 0..w {
            let ii = i as isize;
            let leaf_index = self.leaves[i].leaf;
            // 1. A release.
            {
                let l = &self.leaves[i];
                if l.was_dragging_prev && !l.dragging {
                    self.last_dragged = Some(leaf_index);
                    self.fired = false;
                    if allow_turns && l.snap == Some(PI) && l.angle >= FRAC_PI_2 && ii == current {
                        turns += 1;
                        self.fired = true;
                    } else if allow_turns && l.snap == Some(0.0) && l.angle <= FRAC_PI_2 && ii == current - 1 {
                        turns -= 1;
                        self.fired = true;
                    }
                }
            }
            let is_last = self.last_dragged == Some(leaf_index);
            let page_changed = self.page_changed;
            let l = &mut self.leaves[i];
            // 2. Busy: its snap target is left alone.
            let side_snap = matches!(l.snap, Some(s) if s != FRAC_PI_2);
            let busy = (!l.dragging && l.snap.is_none() && l.omega.abs() > 1e-4)
                || is_last
                || (side_snap && l.snap.is_some_and(|s| (l.angle - s).abs() > 0.1) && l.omega.abs() > 0.001)
                || (!closing && !hold && side_snap && l.angle > 0.1 && l.angle < PI - 0.1)
                || l.brake_start.is_some()
                || page_changed;
            // 3. Snap assignment.
            if !l.dragging && !busy {
                if (closing && progress < 0.995) || hold {
                    l.snap = Some(FRAC_PI_2);
                } else if ii < current {
                    l.snap = Some(PI);
                } else if ii > current {
                    l.snap = Some(0.0);
                } else if l.snap != Some(FRAC_PI_2) {
                    if l.snap == Some(PI) && l.angle > 0.75 * PI {
                        l.snap = Some(0.0);
                    }
                } else {
                    l.snap = Some(0.0);
                }
            }
            if l.handoff.is_some() {
                // A gathered chunk's top leaf turns on the chunk.
            } else if l.dragging {
                // 4. Follow the pointer: 60% of the gap per 60 Hz frame.
                let prev = l.angle;
                l.angle += (l.drag_target - l.angle) * (1.0 - 0.4f32.powf(fdt));
                l.omega = (l.angle - prev) / fdt.max(1e-4);
            } else if l.snap.is_some() || l.omega.abs() > 1e-4 || l.brake_start.is_some() {
                // 5. Fly free or spring to the snap.
                let b = l.brake_start.map(|t| clamp01(((now - t) / 400.0) as f32));
                let torque = 1.0 - b.unwrap_or(0.0);
                let brake_damp = b.map_or(0.0, |b| 0.035 + (0.5 - 0.035) * b);
                let before = l.angle;
                match l.snap {
                    None => {
                        let side = if l.angle > FRAC_PI_2 { PI } else { 0.0 };
                        let e = side - l.angle;
                        l.omega += 0.003 * sign(e) * e.abs().min(FRAC_PI_2).sin() * fdt * torque;
                        l.omega *= (0.985 - brake_damp).max(0.0).powf(fdt);
                        if b.is_some_and(|b| b >= 1.0) {
                            l.omega = 0.0;
                        }
                        l.angle += l.omega * fdt;
                        clamp_angle(l);
                        if l.omega.abs() < 0.001 && (l.angle < 0.05 || l.angle > PI - 0.05) {
                            l.snap = Some(side);
                        }
                    }
                    Some(snap) => {
                        let e = snap - l.angle;
                        let d = e.abs();
                        let s = sign(e);
                        if self.instant && b.is_none() {
                            l.angle = snap;
                            l.omega = 0.0;
                        } else if flyers > 1 && b.is_none() {
                            // The riffle: while more than one leaf flies, each moves at the riffle's
                            // pace toward its side.
                            // (It gathers to that pace, `RIFFLE_GATHER` of the way a frame: a leaf
                            // creeping the last of its way down, taken to the pace in one frame, was on
                            // its stack the frame the next one set off.)
                            l.omega = ease_pf(l.omega, RIFFLE_SPEED * s, RIFFLE_GATHER, fdt);
                            let step = l.omega * fdt;
                            if step * s >= d {
                                l.angle = snap;
                                l.omega = 0.0;
                            } else {
                                l.angle += step;
                            }
                        } else {
                            let accel = 0.008 * s * d.min(FRAC_PI_2).sin() * fdt * torque;
                            let near = 1.0 - (d / (0.3 * PI)).min(1.0);
                            let loss = (0.4 * damping + 0.55 * near * near + brake_damp).min(0.98);
                            let gathered = (l.omega * s).max(0.0);
                            l.omega += accel;
                            l.omega *= (1.0 - loss).powf(fdt);
                            if b.is_some_and(|b| b >= 1.0) {
                                l.omega = 0.0;
                            }
                            let landing = b.is_none() && snap != FRAC_PI_2 && d > 0.0 && d < LAND_ZONE;
                            if landing {
                                let floor = (gathered + LAND_GATHER * fdt).min(LAND_SPEED);
                                if l.omega * s < floor {
                                    l.omega = s * floor;
                                }
                            }
                            l.angle += l.omega * fdt;
                            if landing && (snap - l.angle) * s <= 0.0 {
                                l.angle = snap;
                                l.omega = 0.0;
                            }
                        }
                        clamp_angle(l);
                        let after = (snap - l.angle).abs();
                        if snap != FRAC_PI_2 && d >= LAND_CUE && after < LAND_CUE {
                            landed = Some(landed.unwrap_or(0.0).max((d - after) / fdt.max(1e-4) * 60.0));
                        }
                        if d < 0.005 && l.omega.abs() < 5e-4 {
                            l.angle = snap;
                            l.omega = 0.0;
                            if is_last {
                                self.last_dragged = None;
                            }
                        }
                    }
                }
                // The dragged leaf's turn counts once it crosses upright.
                if is_last && !self.fired && allow_turns {
                    if l.snap == Some(PI) && l.angle >= FRAC_PI_2 && before < FRAC_PI_2 {
                        turns += 1;
                        self.fired = true;
                    } else if l.snap == Some(0.0) && l.angle <= FRAC_PI_2 && before >= FRAC_PI_2 && ii == current - 1 {
                        turns -= 1;
                        self.fired = true;
                    }
                }
            }
            // 6. Tip fold, from the drop, where the leaf is off its stack.
            let edge = clamp01(l.angle.min(PI - l.angle) / (0.15 * PI));
            let target = if self.drop_scale[i] > 0.01 { tip_setting * self.drop_scale[i] * edge } else { 0.0 };
            let fold = ease_pf(self.tip_fold[i], target, 0.02, fdt);
            // A change under 1e-3 a frame moves a leaf's spacing by under 4e-5 rad: nothing to see.
            tip_easing |= (fold - self.tip_fold[i]).abs() > 1e-3;
            self.tip_fold[i] = fold;
            l.was_dragging_prev = l.dragging;
        }
        self.tip_easing = tip_easing;
        // D. A lower leaf never passes the one above it.
        for i in 0..w.saturating_sub(1) {
            let g = self.tip_fold[i].max(self.tip_fold[i + 1]);
            let (upper, lower) = self.leaves.split_at_mut(i + 1);
            let (upper, lower) = (&upper[i], &mut lower[0]);
            let k = smoothstep01((PI - upper.angle) / 0.15);
            let gap = (0.02 + 0.04 * g) * k;
            if lower.angle > upper.angle - gap {
                lower.angle = (upper.angle - gap).max(0.0);
                lower.omega = lower.omega.min(upper.omega);
            }
        }
        if let Some(speed) = landed {
            self.landings = self.landings.wrapping_add(1);
            self.landing_speed = speed;
        }
        // E.
        self.page_changed = false;
        if turns != 0 {
            self.request_turn(turns);
        }
    }

    /// Reading on a phone, the page in view (−1 the left, +1 the right; none on a desktop) pushes
    /// the book instead of the cursor.
    pub fn set_read_side(&mut self, side: Option<f32>) {
        if side != self.read_side {
            self.read_side = side;
            self.moving = true;
        }
    }

    /// Eases the push: the cursor rolls the book toward the page it is over (a fifth of the way at
    /// the spine, fading out by mid-page) or, near an edge, a little toward that side while there is
    /// room; reading on a phone, the page in view rolls flatter while there is room. Its cursor is
    /// the last one seen over the canvas, raw: crossing the spine flips the target, and the flip
    /// cross-fades over 400 ms from the push as it is (a flip in the middle restarts it).
    fn update_push(&mut self, dt: f32) -> bool {
        let p = &self.params;
        let gesture = self.chunk.as_ref().is_some_and(|c| c.gesture);
        let raw = if self.leaf_count <= self.window() {
            // A book with every leaf live (a zine's spread too) doesn't lean with the cursor.
            0.0
        } else if let Some(side) = self.read_side {
            let e = if side > 0.0 { self.eased } else { 1.0 - self.eased };
            // Its own rule, with no cross-fade: a cursor afterwards starts afresh.
            self.push_side = 0.0;
            self.push_flip_at = f64::NEG_INFINITY;
            sign0(side) * side.abs() * (e / 0.35).min(1.0) * (0.8 - e).max(0.0)
        } else if let Some(px) = self.pointer_x {
            // On the spine counts as the right.
            let s = if px < 0.0 { -1.0 } else { 1.0 };
            let n = px.abs().min(1.0);
            let i = 1.0 - (1.0 - n).powf(p.edge_ease_power);
            let room = (p.edge_curl - if s > 0.0 { self.eased } else { 1.0 - self.eased }).max(0.0);
            if s != self.push_side {
                if self.push_side != 0.0 {
                    self.push_from = self.push;
                    self.push_flip_at = self.now;
                }
                self.push_side = s;
            }
            -s * (1.0 - n) * (1.0 - i) * p.max_reading + s * i * room
        } else {
            0.0
        };
        let cross = smoothstep01(((self.now - self.push_flip_at) / 400.0) as f32);
        // Leaves gathered at the fore-edge (or flicked over) hold the push where it is.
        let target = if gesture { self.push } else { self.push_from + (raw - self.push_from) * cross };
        self.push = lerp_exp(self.push, target, p.push_ease, dt);
        if target == 0.0 && self.push.abs() < 1e-4 {
            self.push = 0.0;
        }
        (self.push - target).abs() < 1e-4 && cross >= 1.0
    }

    fn update_hover(&mut self) {
        let pick = match (self.grip, self.hover.and_then(|h| h.hit)) {
            // A leaf on its way somewhere isn't hovered: it flies with its own curl, and the hover waits
            // for the leaf that comes to rest on top.
            (Grip::Idle, Some(hit)) => self.pick(hit.left, false).filter(|&i| !self.leaves[i].moving()).map(|i| (i, hit)),
            _ => None,
        };
        for (i, l) in self.leaves.iter_mut().enumerate() {
            l.hovered = pick.is_some_and(|(p, _)| p == i);
            if let Some((p, hit)) = pick {
                if p == i {
                    l.grab_u = hit.u;
                    l.grab_v = hit.v;
                }
            }
        }
    }

    /// The top leaf of the side under the pointer rises a little.
    fn update_cursor_lift(&mut self, dt: f32) {
        let hit = self.hover.and_then(|h| h.hit);
        let split = self.split;
        let open = self.open;
        for l in &mut self.leaves {
            let left = l.leaf + 1 == split;
            let under = hit.is_some_and(|h| (h.left && left) || (!h.left && l.leaf == split));
            let target = if under { open * (1.0 - l.angle.sin().abs()) } else { 0.0 };
            l.cursor_lift = lerp_exp(l.cursor_lift, target, 9.0, dt);
            // A thousandth of the lift is a hundred-thousandth of a page: there.
            if (l.cursor_lift - target).abs() < 1e-3 {
                l.cursor_lift = target;
            }
            l.cursor_lift_target = target;
            // Off its stack, toward the reader on the right and away on the left: the direction turns
            // with the leaf (at rest, ±1), so a lifted leaf that sets off doesn't drop through the one
            // under it the frame it stops being the top one.
            l.cursor_lift_offset = l.render_angle.cos() * CURSOR_LIFT * l.cursor_lift;
        }
    }

    /// The curve of a block: `left` mirrors it onto the left side.
    fn block_curve(&self, left: bool) -> Curve {
        if let Some(z) = self.zine {
            return z.block_curve(self, left);
        }
        let p = &self.params;
        let pushed = self.pushed();
        let a = clamp01(if left { 1.0 - pushed } else { pushed });
        let open2 = self.open * self.open;
        let i = clamp01(a * clamp01(open2));
        let g0 = (p.stack_front_power - p.thin_curl_ease * i * (p.stack_front_power - 1.0)).max(1.0);
        let g = front_relax(a, g0, p.thin_front_relax);
        let amp = if left { i } else { -i };
        Curve::new(p.sweep(), g, p.end_reverse, p.reverse_power, thin_ramp(a, p.thin_ramp_start), self.thin(), amp)
    }

    /// A closed half's curve: it turns with its spring's yaw, bending at the spine (more softly as it
    /// curls), `front` toward the front board.
    fn half_curve(&self, front: bool) -> Curve {
        let spring = &self.fans[if front { 0 } else { 1 }];
        let k = spring.curl(self.look.cover);
        let g = 12.0 - 8.0 * k / 0.9;
        let amp = if front { 1.0 } else { -1.0 };
        Curve::new(spring.yaw.abs(), g, 0.0, 1.0, 0.0, self.thin(), amp)
    }

    /// How far leaf `i` of the window is into the reveal (0…1): leaves on the left from the bottom
    /// up, the right ones from the far end in, 90 ms apart.
    fn reveal(&self, i: usize) -> f32 {
        let Some(at) = self.revealed_at else { return 0.0 };
        let w = self.leaves.len();
        let current = self.split as isize - self.leaves[0].leaf as isize;
        let d = if (i as isize) < current { i } else { w - 1 - i };
        smoothstep01(((self.now - at) as f32 - REVEAL_STAGGER_MS * d as f32) / REVEAL_MS)
    }

    /// Poses every live leaf, both blocks and both boards.
    fn pose(&mut self) {
        let p = self.params;
        let pushed = self.pushed();
        let open2 = self.open * self.open;
        let sweep = p.sweep();
        let n = self.leaf_step();
        let split = self.level();
        let off = self.stack_offset();
        let thin = self.thin();
        let reveal: Vec<f32> = (0..self.leaves.len()).map(|i| self.reveal(i)).collect();
        let zine = self.zine;
        let w = self.leaves.len();
        let since = self.revealed_at.map(|t| (self.now - t) as f32);
        let ((cover_bend, _), last) = (self.binding.cover_feel(), self.leaf_count - 1);
        let stock = self.stock[0];
        for (i, (l, reveal)) in self.leaves.iter_mut().zip(reveal).enumerate() {
            let a = l.render_angle;
            let pa = clamp01(a / PI);
            let prog = smoothstep(0.03, 0.9, pa);
            let fill = (1.0 - prog) * pushed + prog * (1.0 - pushed);
            let side = -(1.0 - prog) * pushed + prog * (1.0 - pushed);
            let (live_curl, base) = match zine {
                Some(z) => z.leaf(i, w, since, prog, side, open2, a),
                None => (side * reveal * open2, 0.0),
            };
            let mut c = Curve::new(
                if l.leaf == 0 || l.leaf == last {
                    // A soft cover (a paperback's card, a thread-bound book's paper) bends less only on
                    // its way over: at rest it lies down on its stack as a page does. (A paperback's
                    // kept its stiffness at rest: turned, it stood nearly upright at the spine, 78° up,
                    // through the leaves turned onto it, until its block took it in three leaves on.)
                    sweep * (1.0 - (1.0 - cover_bend) * (pa * PI).sin())
                } else {
                    sweep
                    // Vellum bends less only on its way over: at rest it lies on its stack as paper does.
                } * (1.0 - (1.0 - stock) * (pa * PI).sin()),
                front_relax(fill, p.page_front_power, 0.0),
                p.end_reverse,
                p.reverse_power,
                if zine.is_some() { 0.0 } else { thin_ramp(fill, p.thin_ramp_start) },
                thin,
                live_curl,
            );
            c.base = base;
            c.flop = p.flop * ((pa * PI).sin() - 0.6).max(0.0) / 0.4;
            c.flop_dir = -(8.0 * live_curl).tanh();
            c.tip = l.drag_flop * smoothstep(0.08, 0.3, pa.min(1.0 - pa)) * p.tip_flop;
            c.tip_u0 = p.tip_flop_from.clamp(0.0, 0.98);
            c.tip_pow = p.tip_flop_falloff.max(0.05);
            // A gathered chunk's top leaf lifts at the spine with it.
            if let Some(ch) = self.chunk.as_ref().filter(|_| l.handoff.is_some()) {
                c.lift = ch.spine_lift(open2);
            }
            let offset = (split - l.leaf as f32 + l.seat) * n + l.cursor_lift_offset;
            integrate(|u| c.theta(u), PAGE_WIDTH, offset, &mut l.nodes);
            for v in &mut l.nodes {
                v.y += off;
            }
        }
        // The blocks: either side of the live leaves when they show, else either side of the
        // reading position, or (closed) the two halves.
        self.blocks_mode = if self.leaves_shown() {
            Blocks::Live
        } else if self.open > 0.0 {
            Blocks::Split
        } else {
            Blocks::Halves
        };
        let count = self.leaf_count;
        let (mut cut, pivot) = match self.blocks_mode {
            // A leaf just made live isn't drawn its first frames: until it is, it is still part of its
            // block, which runs on over such leaves at the window's ends. (The block used to stop at
            // the window, so with every leaf new, as when leaves turning together land, the page under
            // the whole window showed for those frames: a page not printed yet, or another's.)
            Blocks::Live if self.zine.is_none() => {
                let (s, shown) = (self.split, |l: &&LiveLeaf| l.hide_frames == 0);
                let first = self.leaves.iter().find(|l| shown(l) || l.leaf >= s).map_or(s, |l| l.leaf);
                let last = self.leaves.iter().rev().find(|l| shown(l) || l.leaf < s).map_or(first, |l| l.leaf + 1);
                ((first, last.max(first)), split)
            }
            Blocks::Live => ((self.leaves[0].leaf, self.leaves[self.leaves.len() - 1].leaf + 1), split),
            Blocks::Split => ((self.split, self.split), split),
            Blocks::Halves => ((self.half_split(), self.half_split()), self.half_split() as f32),
        };
        // A chunk in flight is a block of its own: the blocks stop short of it.
        if let Some(c) = self.chunk.as_ref().filter(|_| self.blocks_mode != Blocks::Halves) {
            cut = (cut.0.min(c.lo), cut.1.max(c.hi));
        }
        // The curves bend about the stack's level at `pivot`.
        let pivot_off = ((count as f32 - 1.0) * 0.5 - pivot) * n;
        for (side, (lo, hi)) in [(0usize, (0, cut.0)), (1, (cut.1, count))] {
            let left = side == 0;
            let c = if self.blocks_mode == Blocks::Halves { self.half_curve(left) } else { self.block_curve(left) };
            let mut b = Block { lo, hi, seat: self.blocks[side].seat, layers: [[Vec2::ZERO; BLOCK_NODES]; 3] };
            if hi > lo {
                // Surface offsets: half a leaf above the top leaf and below the bottom one.
                let (top_leaf, bottom_leaf) = if left { (hi - 1, lo) } else { (lo, hi - 1) };
                let dir = if left { -1.0 } else { 1.0 };
                let at = |leaf: usize| (pivot - leaf as f32) * n;
                let top = at(top_leaf) + dir * (0.5 - b.seat) * n;
                let bottom = at(bottom_leaf) - dir * 0.5 * n;
                for (layer, o) in b.layers.iter_mut().zip([top, 0.5 * (top + bottom), bottom]) {
                    integrate(|u| c.theta(u), PAGE_WIDTH, o, layer);
                    for v in layer.iter_mut() {
                        v.y += pivot_off;
                    }
                }
            }
            self.blocks[side] = b;
        }
        // The chunk: one block posed like a single leaf at its angle, lifted at the spine.
        self.blocks[2] = Block { lo: 0, hi: 0, seat: 0.0, layers: [[Vec2::ZERO; BLOCK_NODES]; 3] };
        if let Some(c) = self.chunk.as_ref().filter(|_| self.blocks_mode != Blocks::Halves) {
            let k = smoothstep(0.03, 0.9, c.angle() / PI);
            let fill = (1.0 - k) * pushed + k * (1.0 - pushed);
            let live_curl = (-(1.0 - k) * pushed + k * (1.0 - pushed)) * open2;
            let mut curve = Curve::new(
                sweep,
                front_relax(fill, p.page_front_power, 0.0),
                p.end_reverse,
                p.reverse_power,
                thin_ramp(fill, p.thin_ramp_start),
                thin,
                live_curl,
            );
            curve.lift = c.spine_lift(open2);
            let mut b = Block { lo: c.lo, hi: c.hi, seat: 0.0, layers: [[Vec2::ZERO; BLOCK_NODES]; 3] };
            // Seated under its place at first (see `Chunk::seat`), toward the face it shows.
            let seat = if c.forward { -c.seat } else { c.seat } * n;
            let top = (split - c.lo as f32) * n + 0.5 * n + seat;
            let bottom = (split - (c.hi - 1) as f32) * n - 0.5 * n + seat;
            for (layer, o) in b.layers.iter_mut().zip([top, 0.5 * (top + bottom), bottom]) {
                integrate(|u| curve.theta(u), PAGE_WIDTH, o, layer);
                for v in layer.iter_mut() {
                    v.y += off;
                }
            }
            self.blocks[2] = b;
        }
        // The boards, hinged either side of the stack; the hinge moves in when a side droops far.
        let half = self.stack_half() + BOARD_GAP + 0.5 * BOARD;
        let cover = self.look.cover;
        let length = PAGE_WIDTH + BOARD_OVERHANG;
        let inset = [cover::hinge_inset(self.open, cover, 1.0 - pushed), cover::hinge_inset(self.open, cover, pushed)];
        self.covers[0] = Cover::hinged(half * inset[0], self.alpha[0], true, length);
        self.covers[1] = Cover::hinged(-half * inset[1], self.alpha[1], false, length);
        // Rigid leaves (a spiral's, a board book's) are posed by their rules instead, boards and all.
        if let Some(b) = self.bound {
            b.repose(self);
        }
    }

    /// The leaf a press or hover on one half takes: a moving leaf heading (or lying) that way, the most
    /// upright first; otherwise the top leaf of that side. `settled_only` skips leaves still moving.
    fn pick(&self, left: bool, settled_only: bool) -> Option<usize> {
        if !settled_only {
            let mut best: Option<(usize, f32)> = None;
            for (i, l) in self.leaves.iter().enumerate() {
                if l.dragging || !l.moving() {
                    continue;
                }
                let ok = if left { l.heading_left() || l.angle > FRAC_PI_2 } else { l.heading_right() || l.angle <= FRAC_PI_2 };
                let s = l.angle.sin();
                if ok && best.is_none_or(|(_, b)| s > b) {
                    best = Some((i, s));
                }
            }
            if let Some((i, _)) = best {
                return Some(i);
            }
        }
        let n = self.leaves.len();
        let limits = if left { [0.85 * PI, FRAC_PI_2] } else { [0.15 * PI, FRAC_PI_2] };
        for a in limits {
            for k in 0..n {
                let i = if left { n - 1 - k } else { k };
                let l = &self.leaves[i];
                let past = if left { l.angle > a } else { l.angle < a };
                if past && !(settled_only && l.moving()) {
                    return Some(i);
                }
            }
        }
        None
    }

    fn lock(&mut self, i: usize, hit: Hit, x0: f32, y0: f32) {
        let l = &mut self.leaves[i];
        let snap_before = l.snap;
        l.snap = None;
        l.dragging = true;
        l.trail_origin = if l.angle > FRAC_PI_2 { PI } else { 0.0 };
        l.grab_u = hit.u;
        l.grab_v = hit.v;
        l.drag_target = l.angle;
        l.brake_start = None;
        l.hovered = false;
        self.grip = Grip::Drag { leaf: l.leaf, x0, y0, angle0: l.angle, last_x: x0, max_move: 0.0, snap_before, left_half: hit.left };
        self.moving = true;
    }

    /// A press at `(x, y)` CSS pixels, at `t` ms, over `hit` (none: off the book). Returns whether it
    /// took hold (the host then captures the pointer).
    pub fn pointer_down(&mut self, x: f32, y: f32, hit: Option<Hit>, t: f64) -> bool {
        let Some(hit) = hit else { return false };
        // Folded round, a press on the left-hand side brings it back.
        if self.folded && hit.left {
            return self.set_folded(false);
        }
        if self.grip != Grip::Idle || !self.leaves_shown() || !self.look.opening() {
            return false;
        }
        // On a bunch gathered at the edge: a flick or a click turns it over. Another chunk in
        // flight takes no presses.
        if let Some(c) = &self.chunk {
            if c.phase == Phase::Gather && hit.left != c.forward {
                self.grip = Grip::Edge { last: Vec2::new(x, y), last_t: t, moved: 0.0, vel: 0.0, spent: false };
                self.moving = true;
                return true;
            }
            // A bunch let down again is still settling for half a second after it looks down: a press
            // then waits for it as one waits for leaves in the air (a click turns the page once the
            // bunch is down, a held press takes the page then), where it used to be lost.
            if c.settling() {
                self.grip = Grip::Brake { x0: x, y0: y, t0: t, left: hit.left, max_move: 0.0 };
                self.moving = true;
                return true;
            }
            return false;
        }
        let mut braked = false;
        for l in &mut self.leaves {
            if l.angle > 0.25 && l.angle < PI - 0.25 && !l.dragging {
                l.brake_start = Some(t);
                braked = true;
            }
        }
        if braked {
            self.grip = Grip::Brake { x0: x, y0: y, t0: t, left: hit.left, max_move: 0.0 };
            self.moving = true;
            return true;
        }
        let Some(i) = self.pick(hit.left, false) else { return false };
        if !self.leaves[i].moving() && t < self.cooldown_until {
            return false;
        }
        self.lock(i, hit, x, y);
        true
    }

    /// The pointer moved while pressed, to `(x, y)` CSS pixels over `hit` (the pointer clamped to the
    /// page), at `t` ms. `width` is the view's width in CSS pixels: dragging `half_turn_width` of it
    /// turns a leaf halfway.
    pub fn pointer_move(&mut self, x: f32, y: f32, hit: Hit, width: f32, t: f64) {
        match self.grip {
            Grip::Idle => {}
            Grip::Edge { last, last_t, moved, vel, spent } => {
                let p = Vec2::new(x, y);
                let dist = (p - last).length();
                let vel = 0.6 * vel + 0.4 * dist / ((t - last_t) as f32).max(4.0);
                let moved = moved + dist;
                let mut spent = spent;
                if let Some(c) = self.chunk.as_mut().filter(|c| c.phase == Phase::Gather) {
                    if moved >= 5.0 && vel > 0.7 {
                        // Flicked through.
                        c.release(true);
                        spent = true;
                    } else if vel < 0.35 && dist <= 12.0 && hit.edge.is_some() {
                        // Slow: gather again where the pointer is now.
                        let n = gather_count(&hit, self.split, self.leaf_count - 1);
                        if n >= 2 {
                            (c.lo, c.hi) = if c.forward { (self.split, self.split + n) } else { (self.split - n, self.split) };
                        }
                    }
                }
                self.grip = Grip::Edge { last: p, last_t: t, moved, vel, spent };
            }
            Grip::Brake { x0, y0, t0, left, max_move } => {
                let moved = Vec2::new(x - x0, y - y0).length().max(max_move);
                self.grip = Grip::Brake { x0, y0, t0, left, max_move: moved };
                if moved >= 5.0 && self.chunk.is_none() {
                    if let Some(i) = self.pick(hit.left, false) {
                        for (j, l) in self.leaves.iter_mut().enumerate() {
                            if j != i && l.brake_start.is_some() {
                                l.unbrake();
                            }
                        }
                        self.lock(i, hit, x0, y0);
                        self.pointer_move(x, y, hit, width, t);
                    }
                }
            }
            Grip::Drag { leaf, x0, y0, angle0, max_move, snap_before, left_half, .. } => {
                let moved = Vec2::new(x - x0, y - y0).length().max(max_move);
                self.grip = Grip::Drag { leaf, x0, y0, angle0, last_x: x, max_move: moved, snap_before, left_half };
                let Some(i) = self.slot(leaf) else { return };
                let m = x - x0;
                let f = 0.08 * (1.0 - (-m.abs() / 12.0).exp()) + 0.92 * (m.abs() / (width.max(1.0) * self.params.half_turn_width)).min(1.0);
                // A spiral's left-hand leaf pulled on to the left: past `FOLD_PULL`, letting go folds round.
                self.fold_pull = if self.bound.is_some() && left_half && angle0 > 3.0 { (-m / width.max(1.0)).max(0.0) } else { 0.0 };
                let l = &mut self.leaves[i];
                l.grab_u = hit.u;
                l.grab_v = hit.v;
                l.drag_target = (angle0 - sign0(m) * PI * f.min(1.0)).clamp(0.0, PI);
            }
        }
    }

    /// The press ended at `t` ms (`cancel`: the pointer was lost).
    pub fn pointer_up(&mut self, t: f64, cancel: bool) {
        if std::mem::take(&mut self.fold_pull) > FOLD_PULL && !cancel {
            self.set_folded(true);
        }
        let grip = std::mem::replace(&mut self.grip, Grip::Idle);
        self.moving = true;
        match grip {
            Grip::Idle => {}
            Grip::Edge { spent, .. } => {
                if let Some(c) = &mut self.chunk {
                    if !spent {
                        c.release(!cancel);
                    }
                }
                self.cooldown_until = t + 250.0;
            }
            Grip::Brake { t0, left, max_move, .. } => {
                let click = !cancel && max_move < 5.0 && t - t0 < 400.0;
                for l in &mut self.leaves {
                    if l.brake_start.is_some() {
                        l.unbrake();
                    }
                }
                if click {
                    if self.zine_cover(left) {
                        self.look.close();
                    } else {
                        self.request_turn(if left { -1 } else { 1 });
                    }
                }
            }
            Grip::Drag { leaf, x0, last_x, max_move, snap_before, left_half, .. } => {
                let Some(i) = self.slot(leaf) else { return };
                let click = max_move < 5.0;
                self.cooldown_until = t + if click || cancel { 60.0 } else { 250.0 };
                let l = &mut self.leaves[i];
                l.dragging = false;
                l.omega = 0.0;
                let own = l.trail_origin;
                if cancel || click {
                    l.snap = Some(snap_before.unwrap_or(own));
                    let cover = self.zine_cover(left_half);
                    let l = &mut self.leaves[i];
                    if click && cover {
                        // A zine's cover, tapped: it closes instead of turning.
                        l.was_dragging_prev = false;
                        self.look.close();
                    } else if click {
                        // A click isn't a release: the turn it asks for kicks the leaf, which is not
                        // tracked as the dragged one (it would count its own flight again), and flies
                        // with a kicked leaf's curl (a let-go leaf's folds flat for the few frames around
                        // upright, which at a turn's pace snapped its curl off and back on).
                        l.was_dragging_prev = false;
                        l.clicked();
                        self.request_turn(if left_half { -1 } else { 1 });
                    }
                } else {
                    let dx = last_x - x0;
                    let toward = if own == PI { dx > 0.0 } else { dx < 0.0 };
                    l.snap = Some(if dx.abs() < 5.0 || !toward { own } else { PI - own });
                }
            }
        }
    }

    /// Whether a click on the right half is on a zine's cover (front unturned, or back): it closes.
    fn zine_cover(&self, left: bool) -> bool {
        self.zine.is_some() && !left && (self.split == 0 || self.split + 1 == self.leaf_count)
    }

    /// The pointer between presses (none: it left the view).
    pub fn set_hover(&mut self, hover: Option<Hover>) {
        if hover != self.hover {
            self.hover = hover;
            self.moving = true;
        }
        // The push keeps the cursor's last place when it leaves.
        if let Some(h) = hover {
            self.pointer_x = Some(h.ndc.x);
        }
    }

    /// A press that has braked the leaves in the air picks one after 200 ms, if one has stopped.
    fn brake_timer(&mut self) {
        let Grip::Brake { x0, y0, t0, left, .. } = self.grip else { return };
        if self.now - t0 < 200.0 || self.chunk.is_some() {
            return;
        }
        if let Some(i) = self.pick(left, true) {
            for (j, l) in self.leaves.iter_mut().enumerate() {
                if j != i && l.brake_start.is_some() {
                    l.unbrake();
                }
            }
            let l = &self.leaves[i];
            let hit = Hit { left, u: l.grab_u, v: l.grab_v, edge: None };
            self.lock(i, hit, x0, y0);
        }
    }
}

/// How many leaves a pointer on a fore-edge gathers: from the reading position to the leaf under it
/// (never past the last leaf).
fn gather_count(h: &Hit, split: usize, last: usize) -> usize {
    let Some(leaf) = h.edge else { return 0 };
    if h.left {
        split.saturating_sub(leaf.min(split))
    } else {
        (leaf.min(last - 1) + 1).saturating_sub(split)
    }
}

/// −1 for negative, else +1.
fn sign(x: f32) -> f32 {
    if x < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// The sign, 0 for 0.
fn sign0(x: f32) -> f32 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn clamp_angle(l: &mut LiveLeaf) {
    if l.angle < 0.0 {
        l.angle = 0.0;
        l.omega = 0.0;
    } else if l.angle > PI {
        l.angle = PI;
        l.omega = 0.0;
    }
}

#[cfg(test)]
mod tests;
