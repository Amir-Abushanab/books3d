//! The engine's optional parts. On the web each is a wasm chunk (a `#[wasm_split(name)]` split point,
//! cut out by crates/books3d-web/build-web.sh) that downloads the first time it is wanted; natively
//! they are linked in and load at once. `load` fetches a part; the stage then uses it without
//! waiting, from here.
//!
//! - `shelf`: a row of books and the way it steps (`books3d_sim::Row`);
//! - `binding`: a zine's own rules (`books3d_sim::ZINE`), the other bindings' (a spiral's, a board
//!   book's, an accordion's, limp covers') and what they draw beside the case (`crate::extras`): a
//!   spiral's coil, an accordion's boards and folds, a thread-bound book's sewing, a board book's and
//!   rounded corners' rounded blocks, boards and leaf grid, a yapp's lips;
//! - `strip`: an accordion's strip pulled out of its boards and laid flat (`crate::strip`);
//! - `details`: a paperback's spine, a dust jacket, the headbands and ribbons, and a top binding's turn;
//! - `thumbs`: a thumb index (`crate::thumbs`): its notches' floors and tabs, its blocks' fore-edges
//!   round them, and the page shader's uniform for its cuts;
//! - `metal`: clasps and bosses (`crate::hardware`);
//! - `scroll`: a scroll's sheet and rollers (`crate::scroll`);
//! - `read`: read mode, for phones (`books3d_sim::ReadView` and the stage's touch handling);
//! - `spin`: the closed book turned in the hand, its boards flapping (`books3d_sim::Spin`).
//!
//! A book loads only the parts its design draws (`Design::needs`). A part's code is reached only
//! through what its split point returns (a constructor, a trait object or a kit of functions), so
//! nothing in the main module calls into it directly; code that two parts share (the rounded blocks,
//! the `binding` and `thumbs` parts') is a chunk of its own that downloads with whichever comes first.

use books3d_sim::{Bound, Row, Shelved, Spin, Zine};
use std::sync::OnceLock;

/// A lazily loaded part of the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Shelf,
    Binding,
    Details,
    Thumbs,
    Metal,
    Scroll,
    Read,
    Spin,
    Strip,
}

impl Part {
    pub const ALL: [Part; 9] = [Part::Shelf, Part::Binding, Part::Details, Part::Thumbs, Part::Metal, Part::Scroll, Part::Read, Part::Spin, Part::Strip];
    /// The parts a book's design may need (`Design::needs`).
    pub const DRAWN: [Part; 6] = [Part::Binding, Part::Details, Part::Thumbs, Part::Metal, Part::Scroll, Part::Strip];

    /// Its split point's name (the web build's `split_<name>` chunk).
    pub const fn name(self) -> &'static str {
        match self {
            Part::Shelf => "shelf",
            Part::Binding => "binding",
            Part::Details => "details",
            Part::Thumbs => "thumbs",
            Part::Metal => "metal",
            Part::Scroll => "scroll",
            Part::Read => "read",
            Part::Spin => "spin",
            Part::Strip => "strip",
        }
    }

    pub fn from_name(name: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// What a split point returns when its wasm chunk couldn't be downloaded; `load` turns it into a
/// [`LoadError`] naming the part. Natively it never happens.
#[derive(Debug)]
pub(crate) struct ChunkUnavailable;

impl From<wasm_split_helpers::SplitLoaderError> for ChunkUnavailable {
    fn from(_: wasm_split_helpers::SplitLoaderError) -> Self {
        ChunkUnavailable
    }
}

/// A part of the engine couldn't be downloaded: a network problem, not a GPU one. Loading it again
/// retries the download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadError {
    pub part: Part,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "couldn't download the book engine's {} part", self.part.name())
    }
}

/// The shelf's row as the stage drives it: `books3d_sim::Row` behind a trait object, so that its
/// code (the row's layout, its motion and its input) is the `shelf` part.
pub(crate) trait Shelf {
    fn selected(&self) -> usize;
    fn view(&mut self, half: f32, centre: f32, px: f32);
    fn step(&mut self, dir: i32, repeat: bool) -> bool;
    fn select(&mut self, i: usize, now: f64) -> bool;
    fn wheel(&mut self, dx: f32, now: f64) -> bool;
    fn press(&mut self, x: f32, y: f32, now: f64, touch: bool);
    fn drag(&mut self, x: f32, y: f32, now: f64);
    fn dragged(&self) -> bool;
    fn release(&mut self, now: f64);
    fn hint(&mut self);
    fn hover(&mut self, i: Option<usize>);
    fn pointer(&mut self, x: f32, y: f32);
    fn tilt(&self) -> (f32, f32);
    /// One frame; `free` while the selected book is open (the row's ends don't hold it).
    fn update(&mut self, dt: f32, now: f64, free: bool) -> bool;
    fn layout(&self, out: &mut Vec<Shelved>);
    /// How far the selected book has come forward to open (1: its boards may swing).
    fn lead(&self) -> f32;
}

impl Shelf for Row {
    fn selected(&self) -> usize {
        self.selected
    }
    fn view(&mut self, half: f32, centre: f32, px: f32) {
        Row::view(self, half, centre, px);
    }
    fn step(&mut self, dir: i32, repeat: bool) -> bool {
        Row::step(self, dir, repeat)
    }
    fn select(&mut self, i: usize, now: f64) -> bool {
        Row::select(self, i, now)
    }
    fn wheel(&mut self, dx: f32, now: f64) -> bool {
        Row::wheel(self, dx, now)
    }
    fn press(&mut self, x: f32, y: f32, now: f64, touch: bool) {
        Row::press(self, x, y, now, touch);
    }
    fn drag(&mut self, x: f32, y: f32, now: f64) {
        Row::drag(self, x, y, now);
    }
    fn dragged(&self) -> bool {
        Row::dragged(self)
    }
    fn release(&mut self, now: f64) {
        Row::release(self, now);
    }
    fn hint(&mut self) {
        Row::hint(self);
    }
    fn hover(&mut self, i: Option<usize>) {
        Row::hover(self, i);
    }
    fn pointer(&mut self, x: f32, y: f32) {
        Row::pointer(self, x, y);
    }
    fn tilt(&self) -> (f32, f32) {
        Row::tilt(self)
    }
    fn update(&mut self, dt: f32, now: f64, free: bool) -> bool {
        self.free(free);
        Row::update(self, dt, now)
    }
    fn layout(&self, out: &mut Vec<Shelved>) {
        Row::layout(self, out);
    }
    fn lead(&self) -> f32 {
        Row::lead(self)
    }
}

/// The closed book's turn in the hand and its flapping boards: `books3d_sim::Spin` behind a trait
/// object, so that its code is the `spin` part.
pub(crate) trait Hand {
    /// Its turn: pitch and yaw.
    fn turn(&self) -> (f32, f32);
    fn spinning(&self) -> bool;
    fn flaps(&self) -> [f32; 2];
    fn press(&mut self, x: f32, y: f32, t: f64, touch: bool);
    fn drag(&mut self, x: f32, y: f32, t: f64);
    fn release(&mut self, t: f64);
    fn wakes_in(&self, now: f64) -> Option<f64>;
    fn step(&mut self, dt: f32, fdt: f32, now: f64) -> bool;
    fn reset(&mut self);
}

impl Hand for Spin {
    fn turn(&self) -> (f32, f32) {
        (self.pitch, self.yaw)
    }
    fn spinning(&self) -> bool {
        Spin::spinning(self)
    }
    fn flaps(&self) -> [f32; 2] {
        Spin::flaps(self)
    }
    fn press(&mut self, x: f32, y: f32, t: f64, touch: bool) {
        Spin::press(self, x, y, t, touch);
    }
    fn drag(&mut self, x: f32, y: f32, t: f64) {
        Spin::drag(self, x, y, t);
    }
    fn release(&mut self, t: f64) {
        Spin::release(self, t);
    }
    fn wakes_in(&self, now: f64) -> Option<f64> {
        Spin::wakes_in(self, now)
    }
    fn step(&mut self, dt: f32, fdt: f32, now: f64) -> bool {
        Spin::step(self, dt, fdt, now)
    }
    fn reset(&mut self) {
        Spin::reset(self);
    }
}

/// A hand to turn the closed book in.
pub(crate) type NewHand = fn() -> Box<dyn Hand>;

fn new_hand() -> Box<dyn Hand> {
    Box::<Spin>::default()
}

/// A shelf's row: books this wide (world units), taking this much room face-out, `selected` face-out.
pub(crate) type NewRow = fn(Vec<f32>, Vec<f32>, usize) -> Box<dyn Shelf>;

fn new_row(widths: Vec<f32>, faces: Vec<f32>, selected: usize) -> Box<dyn Shelf> {
    Box::new(Row::new(widths, selected).with_faces(faces))
}

#[wasm_split_helpers::wasm_split(shelf, fallible)]
fn shelf_part() -> Result<NewRow, ChunkUnavailable> {
    Ok(new_row)
}

/// The `binding` part: a zine's rules, the other bindings', and what they draw.
#[derive(Clone, Copy)]
pub(crate) struct BindingKit {
    zine: &'static dyn Zine,
    spiral: &'static dyn Bound,
    boards: &'static dyn Bound,
    accordion: &'static dyn Bound,
    limp: [&'static dyn Bound; 2],
    /// Drawn after the boards, and after a thumb index's (the sewing).
    pub(crate) extras: Extras,
    pub(crate) sewing: Extras,
    rounded: (Faces, Edges),
    grid: Grid,
}

#[wasm_split_helpers::wasm_split(binding, fallible)]
fn binding_part() -> Result<BindingKit, ChunkUnavailable> {
    Ok(BindingKit {
        zine: &books3d_sim::ZINE,
        spiral: &books3d_sim::SPIRAL,
        boards: &books3d_sim::BOARDS,
        accordion: &books3d_sim::ACCORDION,
        limp: [&books3d_sim::LIMP, &books3d_sim::YAPP],
        extras: crate::extras::bindings,
        sewing: crate::extras::sewing,
        rounded: (crate::extras::rounded_faces, crate::extras::rounded_edges),
        grid: crate::extras::grid,
    })
}

/// The `details` part: a paperback's spine (drawn first after the boards), the details (last), and a
/// top binding's turn.
#[derive(Clone, Copy)]
pub(crate) struct DetailsKit {
    pub(crate) spine: Extras,
    pub(crate) extras: Extras,
    turn: Turn,
}

#[wasm_split_helpers::wasm_split(details, fallible)]
fn details_part() -> Result<DetailsKit, ChunkUnavailable> {
    Ok(DetailsKit { spine: crate::extras::spine, extras: crate::extras::details, turn: crate::extras::turn })
}

#[wasm_split_helpers::wasm_split(thumbs, fallible)]
fn thumbs_part() -> Result<ThumbKit, ChunkUnavailable> {
    Ok(ThumbKit {
        uniform: crate::thumbs::uniform,
        first: crate::thumbs::first,
        of: crate::thumbs::Thumbs::of,
        draw: crate::thumbs::draw,
        extras: crate::thumbs::extras,
        blocks: (crate::extras::rounded_faces, crate::extras::rounded_edges),
        pick: crate::thumbs::pick,
        keyed: crate::thumbs::keyed,
    })
}

#[wasm_split_helpers::wasm_split(metal, fallible)]
fn metal_part() -> Result<Extras, ChunkUnavailable> {
    Ok(crate::hardware::append)
}

/// The `scroll` part: its sheet (in its blocks' place, and no edges) and its rollers.
#[derive(Clone, Copy)]
pub(crate) struct ScrollKit {
    blocks: (Faces, Edges),
    pub(crate) extras: Extras,
    /// A point on the open sheet's left or right page (`crate::scroll::page_point`).
    pub(crate) point: fn(&books3d_sim::Book, bool, f32, f32) -> Option<glam::Vec3>,
}

#[wasm_split_helpers::wasm_split(scroll, fallible)]
fn scroll_part() -> Result<ScrollKit, ChunkUnavailable> {
    Ok(ScrollKit { blocks: (crate::scroll::faces, crate::scroll::edges), extras: crate::scroll::rollers, point: crate::scroll::page_point })
}

/// The `strip` part: an accordion's strip pulled out (`crate::strip`), its handling and what it draws
/// (all the book draws then).
#[derive(Clone, Copy)]
pub(crate) struct StripKit {
    pub(crate) new: fn() -> Box<dyn crate::strip::Strip>,
    pub(crate) frieze: Frieze,
}

#[wasm_split_helpers::wasm_split(strip, fallible)]
fn strip_part() -> Result<StripKit, ChunkUnavailable> {
    Ok(StripKit { new: crate::strip::new_strip, frieze: crate::strip::frieze })
}

#[wasm_split_helpers::wasm_split(read, fallible)]
fn read_part() -> Result<&'static dyn crate::read::Reader, ChunkUnavailable> {
    Ok(&crate::read::READER)
}

/// A top-bound book's view (and its rotation) from its own: turned `share` of a quarter clockwise on
/// screen about the axis along the view through this point.
pub(crate) type Turn = fn(glam::Vec3, f32) -> (glam::Mat4, glam::Mat4);

/// A book's blocks' page faces (returning how many vertices a turning chunk's are, last), and their
/// edges: square in the main module (`mesh`), rounded in the `binding` and `thumbs` parts, a scroll's
/// sheet in the `scroll` part.
pub(crate) type Faces = fn(&books3d_sim::Book, &crate::Design, &dyn Fn(f32) -> f32, &mut Vec<crate::mesh::Vertex>) -> u32;
pub(crate) type Edges = fn(&books3d_sim::Book, &crate::Design, &mut Vec<crate::mesh::Vertex>);

/// An accordion's strip pulled out: its whole mesh, returning `mesh::book_mesh`'s counts.
pub(crate) type Frieze = fn(&books3d_sim::Book, &crate::Design, &dyn Fn(f32) -> f32, &mut Vec<crate::mesh::Vertex>) -> [u32; 5];

/// The leaves' grid for a book of a stretch (`grid`).
pub(crate) type Grid = fn(f32) -> Vec<[f32; 4]>;

/// What a book's binding and details add to its mesh, after its boards.
pub(crate) type Extras = fn(&books3d_sim::Book, &crate::Design, &mut Vec<crate::mesh::Vertex>);

#[wasm_split_helpers::wasm_split(spin, fallible)]
fn spin_part() -> Result<NewHand, ChunkUnavailable> {
    Ok(new_hand)
}

static SHELF: OnceLock<NewRow> = OnceLock::new();
static SPIN: OnceLock<NewHand> = OnceLock::new();
static BINDING: OnceLock<BindingKit> = OnceLock::new();
static DETAILS: OnceLock<DetailsKit> = OnceLock::new();
static THUMBS: OnceLock<ThumbKit> = OnceLock::new();
static METAL: OnceLock<Extras> = OnceLock::new();
static SCROLL: OnceLock<ScrollKit> = OnceLock::new();
static READ: OnceLock<&'static dyn crate::read::Reader> = OnceLock::new();
static STRIP: OnceLock<StripKit> = OnceLock::new();

/// Loads `part` (on the web, downloads its chunk the first time). Fails only when the download
/// does; a later call tries again.
pub async fn load(part: Part) -> Result<(), LoadError> {
    let err = |_| LoadError { part };
    match part {
        Part::Shelf if SHELF.get().is_none() => _ = SHELF.set(shelf_part().await.map_err(err)?),
        Part::Binding if BINDING.get().is_none() => _ = BINDING.set(binding_part().await.map_err(err)?),
        Part::Details if DETAILS.get().is_none() => _ = DETAILS.set(details_part().await.map_err(err)?),
        Part::Thumbs if THUMBS.get().is_none() => _ = THUMBS.set(thumbs_part().await.map_err(err)?),
        Part::Metal if METAL.get().is_none() => _ = METAL.set(metal_part().await.map_err(err)?),
        Part::Scroll if SCROLL.get().is_none() => _ = SCROLL.set(scroll_part().await.map_err(err)?),
        Part::Read if READ.get().is_none() => _ = READ.set(read_part().await.map_err(err)?),
        Part::Spin if SPIN.get().is_none() => _ = SPIN.set(spin_part().await.map_err(err)?),
        Part::Strip if STRIP.get().is_none() => _ = STRIP.set(strip_part().await.map_err(err)?),
        _ => {}
    }
    Ok(())
}

/// Whether `part` is loaded.
pub fn loaded(part: Part) -> bool {
    match part {
        Part::Shelf => SHELF.get().is_some(),
        Part::Binding => BINDING.get().is_some(),
        Part::Details => DETAILS.get().is_some(),
        Part::Thumbs => THUMBS.get().is_some(),
        Part::Metal => METAL.get().is_some(),
        Part::Scroll => SCROLL.get().is_some(),
        Part::Read => READ.get().is_some(),
        Part::Spin => SPIN.get().is_some(),
        Part::Strip => STRIP.get().is_some(),
    }
}

pub(crate) fn shelf() -> Option<NewRow> {
    SHELF.get().copied()
}

pub(crate) fn hand() -> Option<NewHand> {
    SPIN.get().copied()
}

pub(crate) fn turn() -> Option<Turn> {
    DETAILS.get().map(|k| k.turn)
}

pub(crate) fn boards() -> Option<&'static dyn Bound> {
    BINDING.get().map(|k| k.boards)
}

pub(crate) fn accordion() -> Option<&'static dyn Bound> {
    BINDING.get().map(|k| k.accordion)
}

/// The `thumbs` part: the page shader's uniform for a design (its tab count, notch radius and
/// stretch), the first tab whose notch cuts a leaf (of a book of so many), a design's index, and what
/// it draws: the fore-edges round its notches (`draw`, for the blocks' edges), the floors and tabs
/// after the boards (`extras`), and the blocks (square, as rounded corners draws them round).
#[derive(Clone, Copy)]
pub(crate) struct ThumbKit {
    pub(crate) uniform: fn(&crate::Design) -> [f32; 3],
    pub(crate) first: fn(&crate::Design, usize, usize) -> f32,
    pub(crate) of: fn(&crate::Design, usize) -> Option<crate::thumbs::Thumbs>,
    pub(crate) draw: Draw,
    pub(crate) extras: Extras,
    blocks: (Faces, Edges),
    /// The section under a point on the canvas, and the one a key goes to (`thumbs::pick`, `keyed`).
    pub(crate) pick: Pick,
    pub(crate) keyed: fn(&crate::Design, usize, u8) -> Option<usize>,
}

/// `thumbs::pick`: the section under a point on the canvas (`screen` puts the page frame's points there).
pub(crate) type Pick = fn(&books3d_sim::Book, &crate::Design, &dyn Fn(glam::Vec3) -> glam::Vec2, glam::Vec2) -> Option<usize>;

/// `thumbs::draw`: a block's fore-edge round a thumb index's notches, and the rest of it.
pub(crate) type Draw = fn(&books3d_sim::Book, &crate::Design, &crate::thumbs::Thumbs, f32, &mut Vec<crate::mesh::Vertex>, &mut Vec<crate::mesh::Vertex>);

pub(crate) fn thumbs() -> Option<ThumbKit> {
    THUMBS.get().copied()
}

/// Limp covers' rules, with a yapp or without.
pub(crate) fn limp(yapp: bool) -> Option<&'static dyn Bound> {
    BINDING.get().map(|k| k.limp[usize::from(yapp)])
}

pub(crate) fn spiral() -> Option<&'static dyn Bound> {
    BINDING.get().map(|k| k.spiral)
}

pub(crate) fn zine() -> Option<&'static dyn Zine> {
    BINDING.get().map(|k| k.zine)
}

/// A book's blocks, where a part draws them (`Design::own_blocks`): a scroll's sheet, or rounded
/// blocks (a board book's, rounded corners', a thumb index's, whichever part brought them).
pub(crate) fn blocks(design: &crate::Design) -> Option<(Faces, Edges)> {
    if design.binding == crate::SCROLL {
        SCROLL.get().map(|k| k.blocks)
    } else if design.own_blocks() {
        BINDING.get().map(|k| k.rounded).or_else(|| THUMBS.get().map(|k| k.blocks))
    } else {
        None
    }
}

/// The leaves' grid (`gpu::grid`'s vertices) for the book in hand: a board book's (its stretch; 0 for
/// any other) has its corners rounded.
pub(crate) fn grid() -> Option<Grid> {
    BINDING.get().map(|k| k.grid)
}

/// A book's metal fittings (clasps, bosses), drawn in the metal pass.
pub(crate) fn metal() -> Option<Extras> {
    METAL.get().copied()
}

pub(crate) fn binding() -> Option<BindingKit> {
    BINDING.get().copied()
}

pub(crate) fn details() -> Option<DetailsKit> {
    DETAILS.get().copied()
}

pub(crate) fn scroll() -> Option<ScrollKit> {
    SCROLL.get().copied()
}

pub(crate) fn strip() -> Option<StripKit> {
    STRIP.get().copied()
}

pub(crate) fn reader() -> Option<&'static dyn crate::read::Reader> {
    READ.get().copied()
}
