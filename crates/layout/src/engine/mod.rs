//! The layout engine: turns a formula tree into positioned glyphs and rules,
//! plus the geometry of every editable row for caret placement.
//!
//! Positioning follows TeX's rules, with the constants taken from the
//! font's OpenType MATH table. Coordinates are in pixels, y grows downwards,
//! and a box's origin is its left edge on the baseline.

use crate::font::{map_char, MathFont, Stretched, Variant};
use miktexit_core::commands::{self, Kind};
use miktexit_core::macros::{param_number, Macro, Macros, Param};
use miktexit_core::model::{Formula, Grid, Hull, Node, Path, Row, Step};
use miktexit_core::symbols::{self, Class, Limits};
use std::cell::RefCell;

mod command;
mod grids;
mod leaves;
mod macros;
mod nodes;
mod rows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Display,
    Text,
    Script,
    ScriptScript,
}

impl Style {
    fn script(self) -> Style {
        match self {
            Style::Display | Style::Text => Style::Script,
            _ => Style::ScriptScript,
        }
    }

    fn fraction_part(self) -> Style {
        match self {
            Style::Display => Style::Text,
            Style::Text => Style::Script,
            _ => Style::ScriptScript,
        }
    }

    fn is_script(self) -> bool {
        matches!(self, Style::Script | Style::ScriptScript)
    }
}

/// How an item is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Normal,
    /// Placeholders, phantoms and other non-printing hints.
    Dim,
    /// Commands the editor does not know.
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Glyph { id: u16, x: f32, y: f32, size: f32, ink: Ink },
    /// Filled rectangle; `y` is its top edge.
    Rect { x: f32, y: f32, w: f32, h: f32, ink: Ink },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, width: f32, ink: Ink },
    /// Outlined rectangle; `y` is its top edge.
    Frame { x: f32, y: f32, w: f32, h: f32, ink: Ink },
}

impl Item {
    fn shift(&mut self, dx: f32, dy: f32) {
        match self {
            Item::Glyph { x, y, .. } | Item::Rect { x, y, .. } | Item::Frame { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Item::Line { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *x2 += dx;
                *y1 += dy;
                *y2 += dy;
            }
        }
    }

    fn set_ink(&mut self, new: Ink) {
        match self {
            Item::Glyph { ink, .. } | Item::Rect { ink, .. } | Item::Line { ink, .. } | Item::Frame { ink, .. } => {
                *ink = new
            }
        }
    }
}

/// Geometry of one editable row.
#[derive(Debug, Clone, PartialEq)]
pub struct RowGeom {
    pub path: Path,
    /// Left edge and baseline of the row.
    pub x: f32,
    pub y: f32,
    /// Horizontal offset of each cursor position (`len + 1` entries).
    pub gaps: Vec<f32>,
    pub w: f32,
    /// Extent of the row above and below the baseline (at least one line
    /// of text), used for selections and for finding the row under a click.
    pub h: f32,
    pub d: f32,
    /// Font size of the row in pixels. The caret is this tall, whatever
    /// the row contains.
    pub size: f32,
}

/// A laid-out formula. The origin is the left edge on the baseline, so the
/// drawing spans `-h..d` vertically and `0..w` horizontally.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub w: f32,
    pub h: f32,
    pub d: f32,
    pub items: Vec<Item>,
    pub rows: Vec<RowGeom>,
}

impl Layout {
    pub fn row(&self, path: &[Step]) -> Option<&RowGeom> {
        self.rows.iter().find(|r| r.path == path)
    }

    /// Caret line for a cursor position: `(x, top, bottom)`. The caret has
    /// the height of a line of text in the row's font, not of the row.
    pub fn caret(&self, path: &[Step], pos: usize) -> Option<(f32, f32, f32)> {
        let r = self.row(path)?;
        let gx = r.gaps.get(pos).or(r.gaps.last())?;
        Some((r.x + gx, r.y - r.size * 0.74, r.y + r.size * 0.24))
    }

    /// The cursor position nearest to a point: the innermost row under the
    /// point, or else the closest row.
    pub fn hit(&self, x: f32, y: f32) -> Option<(Path, usize)> {
        // Rank: rows under the point first, deepest first; among equals the
        // one whose middle line is nearest. Otherwise the nearest row.
        let mut best: Option<(&RowGeom, (f32, i32, f32))> = None;
        for r in &self.rows {
            // A little slack sideways makes the ends of a cell easy to hit.
            let slack = r.size * 0.2;
            let dx = (r.x - slack - x).max(x - (r.x + r.w + slack)).max(0.0);
            let dy = (r.y - r.h - y).max(y - (r.y + r.d)).max(0.0);
            let dist = dx * dx + dy * dy;
            let middle = (r.y - (r.h - r.d) / 2.0 - y).abs();
            let rank = (dist, -(r.path.len() as i32), middle);
            let better = match &best {
                None => true,
                Some((_, b)) => rank.partial_cmp(b) == Some(std::cmp::Ordering::Less),
            };
            if better {
                best = Some((r, rank));
            }
        }
        let (r, _) = best?;
        let local = x - r.x;
        let pos = r
            .gaps
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1 - local).abs().total_cmp(&(b.1 - local).abs()))
            .map_or(0, |(i, _)| i);
        Some((r.path.clone(), pos))
    }
}

/// A box under construction.
#[derive(Debug, Clone, Default)]
struct Bx {
    w: f32,
    h: f32,
    d: f32,
    items: Vec<Item>,
    rows: Vec<RowGeom>,
    /// `None` for things that do not take part in spacing (kerns, switches).
    class: Option<Class>,
    italic: f32,
    /// Scripts attach above and below instead of to the side.
    limits: bool,
    single_glyph: bool,
}

impl Bx {
    fn empty() -> Bx {
        Bx::default()
    }

    /// Adds `child` at offset (`dx`, `dy`) without changing this box's size.
    fn place(&mut self, mut child: Bx, dx: f32, dy: f32) {
        for it in &mut child.items {
            it.shift(dx, dy);
        }
        for r in &mut child.rows {
            r.x += dx;
            r.y += dy;
        }
        self.items.append(&mut child.items);
        self.rows.append(&mut child.rows);
    }

    fn with_class(mut self, class: Class) -> Bx {
        self.class = Some(class);
        self
    }

    fn dim(mut self) -> Bx {
        for it in &mut self.items {
            it.set_ink(Ink::Dim);
        }
        self
    }
}

#[derive(Debug, Clone, Copy)]
struct Ctx {
    style: Style,
    variant: Variant,
    /// Inside `\text{}`: characters are literal and take no math spacing.
    text: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    Left,
    Center,
    Right,
}

struct GridSpec {
    aligns: Vec<Align>,
    /// Space before each column (index 0 is unused), in em.
    col_sep: Vec<f32>,
    style: Style,
    left: Option<char>,
    right: Option<char>,
    /// Extra space between rows, in em.
    row_gap: f32,
    /// Cells in even columns start with an invisible ordinary atom, as in
    /// `align`, so a leading `=` keeps its spacing.
    relation_columns: bool,
    /// Vertical rules: how many `|` stand before each column, with one
    /// more entry for those after the last column.
    rules: Vec<u8>,
}

pub struct Engine<'a> {
    font: &'a MathFont,
    /// Size of one em in pixels at text style.
    em: f32,
    /// The user's macros, drawn as what they expand to.
    macros: Option<&'a Macros>,
    /// The arguments of the macros being expanded, innermost last.
    frames: RefCell<Vec<Vec<Slot>>>,
}

/// One argument of a macro that is being expanded.
struct Slot {
    row: Row,
    /// Where the argument is in the formula; [`inert`] if it is not there
    /// (the default of an optional argument that was left out).
    path: Path,
    /// Already drawn once. Only the first place a parameter appears is
    /// editable; further ones are copies.
    used: bool,
}

/// How deep macros may expand into each other before one is given up on
/// as defined in terms of itself.
const MAX_EXPANSION: usize = 24;

/// Path given to rows that are drawn but are not part of the formula, so
/// the cursor can never go there.
fn inert() -> Path {
    vec![Step { node: usize::MAX, cell: 0 }]
}

fn is_inert(path: &[Step]) -> bool {
    path.first().is_some_and(|s| s.node == usize::MAX)
}

impl<'a> Engine<'a> {
    pub fn new(font: &'a MathFont, em: f32) -> Self {
        Engine { font, em, macros: None, frames: RefCell::new(Vec::new()) }
    }

    /// Draws the user's macros expanded instead of as unknown commands.
    pub fn with_macros(mut self, macros: &'a Macros) -> Self {
        self.macros = Some(macros);
        self
    }

    pub fn layout(&self, f: &Formula) -> Layout {
        let style = if f.hull == Hull::Inline { Style::Text } else { Style::Display };
        let ctx = Ctx { style, variant: Variant::Normal, text: false };
        let bx = if f.hull.is_grid() || f.grid.nrows() > 1 || f.grid.ncols() > 1 {
            let name = match &f.hull {
                Hull::Env(n) => n.trim_end_matches('*').to_string(),
                _ => "gather".into(),
            };
            let spec = self.grid_spec(&name, None, &f.grid, ctx);
            self.grid(&f.grid, &spec, &Path::new(), 0, ctx)
        } else {
            self.row(f.body(), &Formula::root_path(), ctx, false)
        };
        Layout { w: bx.w, h: bx.h, d: bx.d, items: bx.items, rows: bx.rows }
    }

    // ---- units ------------------------------------------------------------

    fn size(&self, style: Style) -> f32 {
        let c = self.font.constants();
        match style {
            Style::Display | Style::Text => self.em,
            Style::Script => self.em * c.script_percent_scale_down() as f32 / 100.0,
            Style::ScriptScript => self.em * c.script_script_percent_scale_down() as f32 / 100.0,
        }
    }

    /// Pixels per font design unit in the given style.
    fn u(&self, style: Style) -> f32 {
        self.size(style) / self.font.upem
    }

    fn axis(&self, style: Style) -> f32 {
        self.font.constants().axis_height().value as f32 * self.u(style)
    }
}


fn single_glyph_id(b: &Bx) -> Option<u16> {
    if !b.single_glyph {
        return None;
    }
    b.items.iter().find_map(|it| match it {
        Item::Glyph { id, .. } => Some(*id),
        _ => None,
    })
}

fn style_switch(name: &str) -> Option<Style> {
    Some(match name {
        "displaystyle" => Style::Display,
        "textstyle" => Style::Text,
        "scriptstyle" => Style::Script,
        "scriptscriptstyle" => Style::ScriptScript,
        _ => return None,
    })
}

fn is_font_switch(name: &str) -> bool {
    matches!(name, "rm" | "bf" | "it" | "sf" | "tt" | "cal")
}

/// The glyph for a delimiter given as LaTeX source; `None` for `.`.
pub fn delimiter_char(src: &str) -> Option<char> {
    Some(match src {
        "." | "" => return None,
        "(" => '(',
        ")" => ')',
        "[" | "\\lbrack" => '[',
        "]" | "\\rbrack" => ']',
        "\\{" | "\\lbrace" => '{',
        "\\}" | "\\rbrace" => '}',
        "|" | "\\vert" | "\\lvert" | "\\rvert" => '|',
        "\\|" | "\\Vert" | "\\lVert" | "\\rVert" => '‖',
        "\\langle" | "<" => '⟨',
        "\\rangle" | ">" => '⟩',
        "\\lfloor" => '⌊',
        "\\rfloor" => '⌋',
        "\\lceil" => '⌈',
        "\\rceil" => '⌉',
        "/" => '/',
        "\\backslash" => '\\',
        "\\uparrow" => '↑',
        "\\downarrow" => '↓',
        "\\updownarrow" => '↕',
        "\\Uparrow" => '⇑',
        "\\Downarrow" => '⇓',
        "\\Updownarrow" => '⇕',
        "\\lgroup" => '⟮',
        "\\rgroup" => '⟯',
        other => other.chars().next()?,
    })
}

/// Space between two adjacent atoms, in mu (TeXbook, chapter 18).
fn spacing(left: Class, right: Class, script: bool) -> f32 {
    use Class::*;
    // 0 none, 1 thin, 2 medium, 3 thick; negative = not in script styles.
    let code: i8 = match (left, right) {
        (Ord, Op) => 1,
        (Ord, Bin) => -2,
        (Ord, Rel) => -3,
        (Ord, Inner) => -1,
        (Op, Ord) | (Op, Op) => 1,
        (Op, Rel) => -3,
        (Op, Inner) => -1,
        (Bin, Ord) | (Bin, Op) | (Bin, Open) | (Bin, Inner) => -2,
        (Rel, Ord) | (Rel, Op) | (Rel, Open) | (Rel, Inner) => -3,
        (Close, Op) => 1,
        (Close, Bin) => -2,
        (Close, Rel) => -3,
        (Close, Inner) => -1,
        (Punct, Bin) => 0,
        (Punct, _) => -1,
        (Inner, Ord) => -1,
        (Inner, Op) => 1,
        (Inner, Bin) => -2,
        (Inner, Rel) => -3,
        (Inner, Open) | (Inner, Punct) | (Inner, Inner) => -1,
        _ => 0,
    };
    if code < 0 && script {
        return 0.0;
    }
    match code.abs() {
        1 => 3.0,
        2 => 4.0,
        3 => 5.0,
        _ => 0.0,
    }
}
