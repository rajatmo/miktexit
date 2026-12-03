//! The layout engine: turns a formula tree into positioned glyphs and rules,
//! plus the geometry of every editable row for caret placement.
//!
//! Positioning follows TeX's rules, with the constants taken from the
//! font's OpenType MATH table. Coordinates are in pixels, y grows downwards,
//! and a box's origin is its left edge on the baseline.

use crate::font::{map_char, MathFont, Stretched, Variant};
use miktexit_core::commands::{self, Kind};
use miktexit_core::macros::{param_number, Macro, Macros, Param};
use std::cell::RefCell;
use miktexit_core::model::{Formula, Grid, Hull, Node, Path, Row, Step};
use miktexit_core::symbols::{self, Class, Limits};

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

    // ---- leaves -----------------------------------------------------------

    fn glyph(&self, id: u16, style: Style, ink: Ink) -> Bx {
        let m = self.font.metrics(id);
        let u = self.u(style);
        Bx {
            w: m.advance * u,
            h: m.height * u,
            d: m.depth * u,
            items: vec![Item::Glyph { id, x: 0.0, y: 0.0, size: self.size(style), ink }],
            italic: m.italic * u,
            single_glyph: true,
            ..Bx::default()
        }
    }

    fn char_glyph(&self, ch: char, style: Style, ink: Ink) -> Bx {
        match self.font.glyph_id(ch).or_else(|| self.font.glyph_id('?')) {
            Some(id) => self.glyph(id, style, ink),
            None => Bx::empty(),
        }
    }

    /// Upright running text.
    fn text(&self, s: &str, style: Style, variant: Variant, ink: Ink) -> Bx {
        let mut out = Bx::empty();
        let space = self.size(style) * 0.333;
        for ch in s.chars() {
            if ch == ' ' {
                out.w += space;
                continue;
            }
            let g = self.char_glyph(map_char(ch, variant), style, ink);
            let (w, h, d) = (g.w, g.h, g.d);
            let x = out.w;
            out.place(g, x, 0.0);
            out.w += w;
            out.h = out.h.max(h);
            out.d = out.d.max(d);
        }
        out
    }

    fn placeholder(&self, style: Style) -> Bx {
        let s = self.size(style);
        let (w, h) = (s * 0.5, s * 0.62);
        Bx {
            w: w + s * 0.08,
            h,
            d: 0.0,
            items: vec![Item::Frame { x: s * 0.04, y: -h, w, h, ink: Ink::Dim }],
            ..Bx::default()
        }
    }

    fn kern(&self, w: f32) -> Bx {
        Bx { w, ..Bx::default() }
    }

    // ---- stretchy glyphs --------------------------------------------------

    /// Places a vertically stretched glyph with its top at `top`. Returns
    /// the items' box: width, and extent in pixels.
    fn vertical(&self, s: &Stretched, style: Style, x: f32, top: f32) -> (Vec<Item>, f32, f32) {
        let u = self.u(style);
        let extent = s.extent * u;
        let mut items = Vec::new();
        let mut width = 0.0f32;
        for p in &s.pieces {
            let m = self.font.metrics(p.id);
            let baseline = top + extent - p.offset * u - m.depth * u;
            items.push(Item::Glyph { id: p.id, x, y: baseline, size: self.size(style), ink: Ink::Normal });
            width = width.max(m.advance * u);
        }
        (items, width, extent)
    }

    /// Places a horizontally stretched glyph with its ink starting at `x`.
    /// Returns the items and the stretched width.
    fn horizontal(&self, s: &Stretched, style: Style, x: f32, baseline: f32) -> (Vec<Item>, f32) {
        let u = self.u(style);
        let mut items = Vec::new();
        for p in &s.pieces {
            let m = self.font.metrics(p.id);
            items.push(Item::Glyph {
                id: p.id,
                x: x + p.offset * u - m.x_min * u,
                y: baseline,
                size: self.size(style),
                ink: Ink::Normal,
            });
        }
        (items, s.extent * u)
    }

    /// An arrow at least `width` wide starting at `x`. Fonts often cannot
    /// stretch arrows, so the shaft is extended with a rule when needed.
    /// Returns the items, the final width, and the arrow's height and depth.
    fn arrow(&self, ch: char, width: f32, style: Style, x: f32, baseline: f32) -> (Vec<Item>, f32, f32, f32) {
        let Some(id) = self.font.glyph_id(ch) else { return (Vec::new(), width, 0.0, 0.0) };
        let u = self.u(style);
        let s = self.font.stretch(id, width / u, false);
        let m = self.font.metrics(s.pieces[0].id);
        let natural = s.extent * u;
        if natural >= width - 0.5 || ch == '↔' {
            let (items, w) = self.horizontal(&s, style, x, baseline);
            return (items, w.max(width), m.height * u, m.depth * u);
        }
        let thick = self.font.constants().fraction_rule_thickness().value as f32 * u;
        let shaft_y = baseline - self.axis(style) - thick / 2.0;
        let overlap = natural * 0.4;
        let mut items = Vec::new();
        if ch == '←' {
            let (g, _) = self.horizontal(&s, style, x, baseline);
            items.extend(g);
            items.push(Item::Rect { x: x + natural - overlap, y: shaft_y, w: width - natural + overlap, h: thick, ink: Ink::Normal });
        } else {
            let (g, _) = self.horizontal(&s, style, x + width - natural, baseline);
            items.extend(g);
            items.push(Item::Rect { x, y: shaft_y, w: width - natural + overlap, h: thick, ink: Ink::Normal });
        }
        (items, width, m.height * u, m.depth * u)
    }

    /// A delimiter tall enough for a body reaching `h` above and `d` below
    /// the baseline, centred on the math axis.
    fn delimiter(&self, ch: Option<char>, h: f32, d: f32, style: Style) -> Bx {
        let Some(ch) = ch else { return self.kern(self.size(style) * 0.12) };
        let Some(id) = self.font.glyph_id(ch) else { return Bx::empty() };
        let axis = self.axis(style);
        let delta = (h - axis).max(d + axis);
        // TeX: \delimiterfactor 901, \delimitershortfall 5pt.
        let target = (delta * 2.0 * 0.901).max(delta * 2.0 - self.size(style) * 0.5);
        let s = self.font.stretch(id, target / self.u(style), true);
        let extent = s.extent * self.u(style);
        let top = -(axis + extent / 2.0);
        let (items, w, _) = self.vertical(&s, style, 0.0, top);
        Bx { w, h: -top, d: top + extent, items, ..Bx::default() }
    }

    // ---- rows -------------------------------------------------------------

    // ---- the user's macros -------------------------------------------------

    /// Lays out what a macro expands to. Its arguments keep their place in
    /// the formula, so the cursor can go into them where the body shows
    /// them. `None` if the macro is defined in terms of itself.
    fn expand(&self, m: &Macro, opt: Option<&Row>, args: &[Row], path: &Path, i: usize, ctx: Ctx) -> Option<Bx> {
        if self.frames.borrow().len() >= MAX_EXPANSION {
            return None;
        }
        let first = usize::from(opt.is_some());
        let missing = |row: Row| Slot { row, path: inert(), used: true };
        let mut slots = Vec::new();
        while let Some(param) = m.param(slots.len() + 1) {
            slots.push(match param {
                Param::Optional => match opt {
                    Some(r) => Slot { row: r.clone(), path: Self::child(path, i, 0), used: false },
                    None => missing(m.default.clone().unwrap_or_default()),
                },
                Param::Arg(k) => match args.get(k) {
                    Some(r) => Slot { row: r.clone(), path: Self::child(path, i, first + k), used: false },
                    None => missing(Row::new()),
                },
            });
        }
        self.frames.borrow_mut().push(slots);
        let mut bx = self.row(&m.body, &inert(), ctx, false);
        let slots = self.frames.borrow_mut().pop().expect("pushed above");
        // An argument the body does not show is drawn after it, dimmed, so
        // that the cursor still has somewhere to be.
        for slot in slots.iter().filter(|s| !s.used) {
            let extra = self.row(&slot.row, &slot.path, ctx, false).dim();
            let (x, w) = (bx.w, extra.w);
            bx.h = bx.h.max(extra.h);
            bx.d = bx.d.max(extra.d);
            bx.place(extra, x, 0.0);
            bx.w += w;
            bx.single_glyph = false;
        }
        bx.rows.retain(|r| !is_inert(&r.path));
        if bx.class.is_none() {
            bx.class = Some(Class::Ord);
        }
        Some(bx)
    }

    /// Lays out parameter `#number` of the macro being expanded.
    fn parameter(&self, number: usize, ctx: Ctx) -> Option<Bx> {
        // The argument was written outside the macro, so while it is laid
        // out the macro's own parameters are out of reach.
        let mut frame = self.frames.borrow_mut().pop()?;
        let bx = frame.get_mut(number - 1).map(|slot| {
            let path = if slot.used { inert() } else { slot.path.clone() };
            slot.used = true;
            self.row(&slot.row, &path, ctx, false)
        });
        self.frames.borrow_mut().push(frame);
        bx
    }

    fn child(path: &Path, node: usize, cell: usize) -> Path {
        let mut p = path.clone();
        p.push(Step { node, cell });
        p
    }

    /// Lays out a row and records its cursor positions. `lead_ord` puts an
    /// invisible ordinary atom in front (see [`GridSpec::relation_columns`]).
    fn row(&self, row: &Row, path: &Path, ctx: Ctx, lead_ord: bool) -> Bx {
        let mut ctx = ctx;
        let mut units: Vec<Bx> = Vec::new();
        // For each node: the unit it belongs to and its offset inside it.
        let mut node_pos: Vec<(usize, f32)> = Vec::with_capacity(row.len());

        for (i, node) in row.iter().enumerate() {
            match node {
                Node::Script { sub, sup } => {
                    // Attach to the nearest preceding unit that is an atom.
                    let k = match units.iter().rposition(|u| u.class.is_some()) {
                        Some(k) => k,
                        None => {
                            units.push(Bx::empty().with_class(Class::Ord));
                            units.len() - 1
                        }
                    };
                    let base = std::mem::take(&mut units[k]);
                    node_pos.push((k, base.w));
                    units[k] = self.scripts(base, sub.as_ref(), sup.as_ref(), path, i, ctx);
                }
                Node::Sym(name) if name == "limits" || name == "nolimits" => {
                    if let Some(last) = units.iter_mut().rev().find(|u| u.class.is_some()) {
                        last.limits = name == "limits";
                    }
                    node_pos.push((units.len(), 0.0));
                    units.push(Bx::empty());
                }
                Node::Sym(name) if style_switch(name).is_some() => {
                    ctx.style = style_switch(name).expect("checked");
                    node_pos.push((units.len(), 0.0));
                    units.push(Bx::empty());
                }
                Node::Sym(name) if is_font_switch(name) => {
                    ctx.variant = Variant::from_command(name).expect("checked");
                    node_pos.push((units.len(), 0.0));
                    units.push(Bx::empty());
                }
                _ => {
                    node_pos.push((units.len(), 0.0));
                    units.push(self.node(node, path, i, ctx));
                }
            }
        }

        // Binary operators in a unary position are ordinary (TeXbook, ch. 18).
        let atoms: Vec<usize> = (0..units.len()).filter(|&k| units[k].class.is_some()).collect();
        let mut classes: Vec<Class> = atoms.iter().map(|&k| units[k].class.expect("atom")).collect();
        for a in 0..classes.len() {
            if classes[a] != Class::Bin {
                continue;
            }
            let prev = if a == 0 { None } else { Some(classes[a - 1]) };
            let prev = if a == 0 && lead_ord { Some(Class::Ord) } else { prev };
            let next = classes.get(a + 1).copied();
            let unary_before =
                matches!(prev, None | Some(Class::Bin | Class::Op | Class::Rel | Class::Open | Class::Punct));
            let unary_after = matches!(next, None | Some(Class::Rel | Class::Close | Class::Punct));
            if unary_before || unary_after {
                classes[a] = Class::Ord;
            }
        }

        let mu = self.size(ctx.style) / 18.0;
        let mut out = Bx::empty();
        let mut unit_x = vec![0.0f32; units.len() + 1];
        let mut prev_class = if lead_ord { Some(Class::Ord) } else { None };
        let mut atom_index = 0;
        let mut x = 0.0f32;
        let mut last_italic = 0.0;
        for (k, unit) in units.into_iter().enumerate() {
            if unit.class.is_some() {
                let class = classes[atom_index];
                atom_index += 1;
                if let Some(p) = prev_class {
                    x += spacing(p, class, ctx.style.is_script()) * mu;
                }
                prev_class = Some(class);
            }
            unit_x[k] = x;
            let (w, h, d) = (unit.w, unit.h, unit.d);
            last_italic = unit.italic;
            out.single_glyph = unit.single_glyph;
            out.limits = unit.limits;
            out.place(unit, x, 0.0);
            x += w;
            out.h = out.h.max(h);
            out.d = out.d.max(d);
        }
        let count = unit_x.len() - 1;
        unit_x[count] = x;
        out.w = x;

        let mut gaps: Vec<f32> = node_pos.iter().map(|&(k, off)| unit_x[k] + off).collect();
        gaps.push(x);

        if row.is_empty() {
            let ph = self.placeholder(ctx.style);
            out.w = ph.w;
            out.h = ph.h;
            out.d = ph.d;
            // The caret sits a third of the way into the placeholder box.
            gaps = vec![ph.w / 3.0];
            out.place(ph, 0.0, 0.0);
        }
        if count != 1 {
            out.single_glyph = false;
            out.limits = false;
            out.italic = 0.0;
        } else {
            out.italic = last_italic;
        }
        out.class = if atoms.len() == 1 { Some(classes[0]) } else { Some(Class::Ord) };

        let s = self.size(ctx.style);
        out.rows.push(RowGeom {
            path: path.clone(),
            x: 0.0,
            y: 0.0,
            gaps,
            w: out.w,
            h: out.h.max(s * 0.74),
            d: out.d.max(s * 0.24),
            size: s,
        });
        out
    }

    /// Attaches sub- and superscripts to `base`.
    fn scripts(&self, base: Bx, sub: Option<&Row>, sup: Option<&Row>, path: &Path, node: usize, ctx: Ctx) -> Bx {
        let c = self.font.constants();
        let u = self.u(ctx.style);
        let sctx = Ctx { style: ctx.style.script(), ..ctx };
        // Cell order: subscript first.
        let sub_cell = 0;
        let sup_cell = usize::from(sub.is_some());
        let sub_bx = sub.map(|r| self.row(r, &Self::child(path, node, sub_cell), sctx, false));
        let sup_bx = sup.map(|r| self.row(r, &Self::child(path, node, sup_cell), sctx, false));

        let mut out = Bx { class: base.class, ..Bx::default() };
        let (bw, bh, bd, italic, is_glyph, is_op) =
            (base.w, base.h, base.d, base.italic, base.single_glyph && base.class != Some(Class::Op), base.class == Some(Class::Op));

        if base.limits {
            // Above and below, centred.
            let w = bw.max(sub_bx.as_ref().map_or(0.0, |b| b.w)).max(sup_bx.as_ref().map_or(0.0, |b| b.w));
            out.w = w;
            out.h = bh;
            out.d = bd;
            out.place(base, (w - bw) / 2.0, 0.0);
            if let Some(s) = sup_bx {
                let gap = (c.upper_limit_gap_min().value as f32 * u)
                    .max(c.upper_limit_baseline_rise_min().value as f32 * u - s.d);
                let y = -(bh + gap + s.d);
                out.h = -y + s.h;
                let x = (w - s.w) / 2.0 + italic / 2.0;
                out.place(s, x, y);
            }
            if let Some(s) = sub_bx {
                let gap = (c.lower_limit_gap_min().value as f32 * u)
                    .max(c.lower_limit_baseline_drop_min().value as f32 * u - s.h);
                let y = bd + gap + s.h;
                out.d = y + s.d;
                let x = (w - s.w) / 2.0 - italic / 2.0;
                out.place(s, x, y);
            }
            return out;
        }

        let mut up = 0.0f32;
        let mut down = 0.0f32;
        if let Some(s) = &sup_bx {
            up = (c.superscript_shift_up().value as f32 * u).max(s.d + c.superscript_bottom_min().value as f32 * u);
            if !is_glyph {
                up = up.max(bh - c.superscript_baseline_drop_max().value as f32 * u);
            }
        }
        if let Some(s) = &sub_bx {
            down = (c.subscript_shift_down().value as f32 * u).max(s.h - c.subscript_top_max().value as f32 * u);
            if !is_glyph {
                down = down.max(bd + c.subscript_baseline_drop_min().value as f32 * u);
            }
        }
        if let (Some(p), Some(b)) = (&sup_bx, &sub_bx) {
            let gap = (up - p.d) - (b.h - down);
            let min = c.sub_superscript_gap_min().value as f32 * u;
            if gap < min {
                down += min - gap;
            }
        }

        // The superscript clears the slant of the base; on a large operator
        // the subscript tucks under it instead.
        let (sup_x, sub_x) = if is_op { (bw, bw - italic) } else { (bw + italic, bw) };
        out.h = bh;
        out.d = bd;
        out.place(base, 0.0, 0.0);
        let after = c.space_after_script().value as f32 * u;
        let mut w = bw;
        if let Some(s) = sup_bx {
            out.h = out.h.max(up + s.h);
            w = w.max(sup_x + s.w + after);
            out.place(s, sup_x, -up);
        }
        if let Some(s) = sub_bx {
            out.d = out.d.max(down + s.d);
            w = w.max(sub_x + s.w + after);
            out.place(s, sub_x, down);
        }
        out.w = w;
        out
    }

    // ---- nodes ------------------------------------------------------------

    fn node(&self, node: &Node, path: &Path, i: usize, ctx: Ctx) -> Bx {
        match node {
            Node::Char(ch) => self.char_node(*ch, ctx),
            Node::Sym(name) => self.symbol(name, ctx),
            Node::Group(r) => self.row(r, &Self::child(path, i, 0), ctx, false).with_class(Class::Ord),
            Node::Cmd { name, opt, args } => self.command(name, opt.as_ref(), args, path, i, ctx),
            Node::Script { .. } => Bx::empty(),
            Node::Delim { left, right, body } => {
                let b = self.row(body, &Self::child(path, i, 0), ctx, false);
                self.delimited(b, delimiter_char(left), delimiter_char(right), ctx.style).with_class(Class::Inner)
            }
            Node::Text { name, body } => {
                let (variant, dim) = match name.as_str() {
                    "textbf" => (Variant::Bold, false),
                    "textit" | "textsl" => (Variant::Italic, false),
                    "textsf" => (Variant::Sans, false),
                    "texttt" => (Variant::Typewriter, false),
                    "label" | "tag" => (Variant::Roman, true),
                    _ => (Variant::Roman, false),
                };
                let tctx = Ctx { variant, text: true, ..ctx };
                let bx = self.row(body, &Self::child(path, i, 0), tctx, false);
                (if dim { bx.dim() } else { bx }).with_class(Class::Ord)
            }
            Node::Env { name, arg, grid } => {
                let spec = self.grid_spec(name, arg.as_deref(), grid, ctx);
                self.grid(grid, &spec, path, i, ctx).with_class(Class::Ord)
            }
            Node::Raw(s) => match s.as_str() {
                "~" => self.kern(self.size(ctx.style) * 0.333),
                p if param_number(p).is_some_and(|_| !self.frames.borrow().is_empty()) => {
                    let n = param_number(p).expect("checked");
                    self.parameter(n, ctx).unwrap_or_else(Bx::empty)
                }
                m if m.starts_with("\\middle") => match delimiter_char(&m["\\middle".len()..]) {
                    // A middle delimiter adds no space of its own.
                    Some(ch) => self.char_glyph(ch, ctx.style, Ink::Normal),
                    None => Bx::empty(),
                },
                _ => self.text(s, ctx.style, Variant::Roman, Ink::Unknown).with_class(Class::Ord),
            },
        }
    }

    fn char_node(&self, ch: char, ctx: Ctx) -> Bx {
        if ctx.text {
            // Class `None`: no inter-atom spacing inside text.
            return match ch {
                ' ' => self.kern(self.size(ctx.style) * 0.333),
                _ => self.char_glyph(map_char(ch, ctx.variant), ctx.style, Ink::Normal),
            };
        }
        let class = symbols::char_class(ch);
        let shown = match ch {
            '-' => '−',
            '*' => '∗',
            _ => map_char(ch, ctx.variant),
        };
        self.char_glyph(shown, ctx.style, Ink::Normal).with_class(class)
    }

    fn symbol(&self, name: &str, ctx: Ctx) -> Bx {
        if let Some(bx) = self.macros.and_then(|m| m.get(name)).and_then(|m| self.expand(m, None, &[], &inert(), 0, ctx)) {
            return bx;
        }
        let em = self.size(ctx.style);
        let mu = em / 18.0;
        // Explicit spaces take no part in atom spacing.
        let space = match name {
            "," | "thinspace" => Some(3.0 * mu),
            ":" | ">" | "medspace" => Some(4.0 * mu),
            ";" | "thickspace" => Some(5.0 * mu),
            "!" | "negthinspace" => Some(-3.0 * mu),
            "negmedspace" => Some(-4.0 * mu),
            "negthickspace" => Some(-5.0 * mu),
            " " | "nobreakspace" | "space" => Some(em * 0.333),
            "enspace" | "enskip" => Some(em * 0.5),
            "quad" => Some(em),
            "qquad" => Some(2.0 * em),
            "\\" | "hline" | "nonumber" | "notag" | "displaylimits" | "allowbreak" => Some(0.0),
            _ => None,
        };
        if let Some(w) = space {
            return self.kern(w);
        }

        if name == "prime" && ctx.style.is_script() {
            // The font's prime is drawn raised already. In a superscript, use
            // it at the size of the base and cancel the script's own raise.
            let big = if ctx.style == Style::Script { Style::Text } else { Style::Script };
            let mut bx = self.char_glyph('′', big, Ink::Normal);
            let drop = self.font.constants().superscript_shift_up().value as f32 * self.u(big);
            for it in &mut bx.items {
                it.shift(0.0, drop);
            }
            bx.h = (bx.h - drop).max(0.0);
            bx.d = 0.0;
            bx.single_glyph = false;
            return bx.with_class(Class::Ord);
        }

        if let Some(sym) = symbols::lookup(name) {
            let ch = match sym.ch {
                c if ('α'..='ω').contains(&c) || "ϵϑϰϕϱϖ∂".contains(c) => {
                    map_char(c, if ctx.variant == Variant::BoldItalic { Variant::BoldItalic } else { Variant::Normal })
                }
                c => c,
            };
            let Some(mut id) = self.font.glyph_id(ch) else {
                return self.text(&format!("\\{name}"), ctx.style, Variant::Roman, Ink::Unknown).with_class(sym.class);
            };
            let big = sym.class == Class::Op;
            if big && ctx.style == Style::Display {
                id = self.font.display_operator(id);
            }
            let mut bx = self.glyph(id, ctx.style, Ink::Normal).with_class(sym.class);
            if big {
                // Centre large operators on the math axis.
                let shift = (bx.h - bx.d) / 2.0 - self.axis(ctx.style);
                for it in &mut bx.items {
                    it.shift(0.0, shift);
                }
                bx.h -= shift;
                bx.d += shift;
                bx.limits = sym.limits == Limits::Display && ctx.style == Style::Display;
            }
            return bx;
        }

        if let Some(limits) = symbols::function(name) {
            let mut bx = self.text(name, ctx.style, Variant::Roman, Ink::Normal).with_class(Class::Op);
            bx.limits = limits && ctx.style == Style::Display;
            return bx;
        }

        self.text(&format!("\\{name}"), ctx.style, Variant::Roman, Ink::Unknown).with_class(Class::Ord)
    }

    fn delimited(&self, body: Bx, left: Option<char>, right: Option<char>, style: Style) -> Bx {
        let l = self.delimiter(left, body.h, body.d, style);
        let r = self.delimiter(right, body.h, body.d, style);
        let mut out = Bx::empty();
        out.h = body.h.max(l.h).max(r.h);
        out.d = body.d.max(l.d).max(r.d);
        let (lw, bw, rw) = (l.w, body.w, r.w);
        out.place(l, 0.0, 0.0);
        out.place(body, lw, 0.0);
        out.place(r, lw + bw, 0.0);
        out.w = lw + bw + rw;
        out
    }

    fn command(&self, name: &str, opt: Option<&Row>, args: &[Row], path: &Path, i: usize, ctx: Ctx) -> Bx {
        if let Some(bx) = self.macros.and_then(|m| m.get(name)).and_then(|m| self.expand(m, opt, args, path, i, ctx)) {
            return bx;
        }
        let Some(cmd) = commands::lookup(name) else {
            return self.text(&format!("\\{name}"), ctx.style, Variant::Roman, Ink::Unknown);
        };
        // Cell numbering: the optional argument, if present, is cell 0.
        let first = usize::from(opt.is_some());
        let cell = |n: usize| Self::child(path, i, first + n);
        let arg = |n: usize, c: Ctx| match args.get(n) {
            Some(r) => self.row(r, &cell(n), c, false),
            None => Bx::empty(),
        };
        let em = self.size(ctx.style);
        let c = self.font.constants();

        match cmd.kind {
            Kind::Frac | Kind::Binom => {
                let fstyle = match name {
                    "dfrac" | "cfrac" | "dbinom" => Style::Display,
                    "tfrac" | "tbinom" => Style::Text,
                    _ => ctx.style,
                };
                let part = if name == "cfrac" { Style::Display } else { fstyle.fraction_part() };
                let pctx = Ctx { style: part, ..ctx };
                let num = arg(0, pctx);
                let den = arg(1, pctx);
                let u = self.u(fstyle);
                let display = fstyle == Style::Display;
                let axis = self.axis(fstyle);
                let rule = cmd.kind == Kind::Frac;
                let v = |a: i16, b: i16| (if display { b } else { a }) as f32 * u;
                let (mut up, mut down, thick);
                if rule {
                    thick = c.fraction_rule_thickness().value as f32 * u;
                    up = v(c.fraction_numerator_shift_up().value, c.fraction_numerator_display_style_shift_up().value);
                    down = v(
                        c.fraction_denominator_shift_down().value,
                        c.fraction_denominator_display_style_shift_down().value,
                    );
                    let gap_n = v(c.fraction_numerator_gap_min().value, c.fraction_num_display_style_gap_min().value);
                    let gap_d =
                        v(c.fraction_denominator_gap_min().value, c.fraction_denom_display_style_gap_min().value);
                    up = up.max(axis + thick / 2.0 + gap_n + num.d);
                    down = down.max(den.h + gap_d - (axis - thick / 2.0));
                } else {
                    thick = 0.0;
                    up = v(c.stack_top_shift_up().value, c.stack_top_display_style_shift_up().value);
                    down = v(c.stack_bottom_shift_down().value, c.stack_bottom_display_style_shift_down().value);
                    let gap = v(c.stack_gap_min().value, c.stack_display_style_gap_min().value);
                    let have = (up - num.d) - (den.h - down);
                    if have < gap {
                        up += (gap - have) / 2.0;
                        down += (gap - have) / 2.0;
                    }
                }
                let pad = self.size(fstyle) * 0.12;
                let inner = num.w.max(den.w);
                let mut out = Bx { w: inner + 2.0 * pad, h: up + num.h, d: down + den.d, ..Bx::default() };
                let (nw, dw) = (num.w, den.w);
                out.place(num, pad + (inner - nw) / 2.0, -up);
                out.place(den, pad + (inner - dw) / 2.0, down);
                if rule {
                    out.items.push(Item::Rect { x: pad, y: -axis - thick / 2.0, w: inner, h: thick, ink: Ink::Normal });
                    out.with_class(Class::Ord)
                } else {
                    self.delimited(out, Some('('), Some(')'), fstyle).with_class(Class::Ord)
                }
            }

            Kind::Sqrt => {
                let body = arg(0, ctx);
                let u = self.u(ctx.style);
                let thick = c.radical_rule_thickness().value as f32 * u;
                let mut gap = if ctx.style == Style::Display {
                    c.radical_display_style_vertical_gap().value as f32 * u
                } else {
                    c.radical_vertical_gap().value as f32 * u
                };
                let extra = c.radical_extra_ascender().value as f32 * u;
                let need = body.h + body.d + gap + thick;
                let surd = self.font.glyph_id('√').unwrap_or(0);
                let s = self.font.stretch(surd, need / u, true);
                let extent = s.extent * u;
                if extent > need {
                    gap += (extent - need) / 2.0;
                }
                let top = -(body.h + gap + thick);
                let mut out = Bx::empty();
                let mut x = 0.0;

                if let Some(deg) = opt {
                    let dctx = Ctx { style: Style::ScriptScript, ..ctx };
                    let d = self.row(deg, &Self::child(path, i, 0), dctx, false);
                    let before = c.radical_kern_before_degree().value as f32 * u;
                    let after = c.radical_kern_after_degree().value as f32 * u;
                    let raise = c.radical_degree_bottom_raise_percent() as f32 / 100.0;
                    let y = top + extent - raise * extent - d.d;
                    out.h = out.h.max(-y + d.h);
                    let dw = d.w;
                    out.place(d, before.max(0.0), y);
                    x = (before + dw + after).max(0.0);
                }

                let (items, rad_w, _) = self.vertical(&s, ctx.style, x, top);
                out.items.extend(items);
                let (bw, bd, bh) = (body.w, body.d, body.h);
                out.items.push(Item::Rect { x: x + rad_w, y: top, w: bw, h: thick, ink: Ink::Normal });
                out.place(body, x + rad_w, 0.0);
                out.w = x + rad_w + bw;
                out.h = out.h.max(bh + gap + thick + extra);
                out.d = bd.max(top + extent);
                out.with_class(Class::Ord)
            }

            Kind::Over => {
                let body = arg(0, ctx);
                let u = self.u(ctx.style);
                let mut out = Bx { w: body.w, h: body.h, d: body.d, ..Bx::default() };
                let (bw, bh, glyph_id) = (body.w, body.h, single_glyph_id(&body));
                let mut class = Class::Ord;
                match name {
                    "overline" => {
                        let gap = c.overbar_vertical_gap().value as f32 * u;
                        let thick = c.overbar_rule_thickness().value as f32 * u;
                        out.items.push(Item::Rect { x: 0.0, y: -(bh + gap + thick), w: bw, h: thick, ink: Ink::Normal });
                        out.h = bh + gap + thick + c.overbar_extra_ascender().value as f32 * u;
                    }
                    "overbrace" | "overrightarrow" | "overleftarrow" | "overleftrightarrow" => {
                        let ch = match name {
                            "overbrace" => '⏞',
                            "overrightarrow" => '→',
                            "overleftarrow" => '←',
                            _ => '↔',
                        };
                        if ch != '⏞' {
                            // Arrow glyphs sit on the axis; lift that above the body.
                            let sstyle = ctx.style.script();
                            let probe = self.arrow(ch, bw, sstyle, 0.0, 0.0);
                            let gap = em * 0.08;
                            let baseline = -(bh + gap + probe.3);
                            let (items, _, ah, _) = self.arrow(ch, bw, sstyle, 0.0, baseline);
                            out.items.extend(items);
                            out.h = -baseline + ah;
                        } else if let Some(id) = self.font.glyph_id(ch) {
                            let s = self.font.stretch(id, bw / u, false);
                            let m = self.font.metrics(s.pieces[0].id);
                            let gap = em * 0.1;
                            let baseline = -(bh + gap) - m.depth * u;
                            let width = s.extent * u;
                            let (items, _) = self.horizontal(&s, ctx.style, (bw - width) / 2.0, baseline);
                            out.items.extend(items);
                            out.h = bh + gap + (m.height + m.depth) * u;
                        }
                        if name == "overbrace" {
                            class = Class::Op;
                            out.limits = true;
                        }
                    }
                    _ => {
                        let (ch, wide) = match name {
                            "hat" => ('\u{0302}', false),
                            "widehat" => ('\u{0302}', true),
                            "tilde" => ('\u{0303}', false),
                            "widetilde" => ('\u{0303}', true),
                            "bar" => ('\u{0304}', false),
                            "vec" => ('\u{20D7}', false),
                            "dot" => ('\u{0307}', false),
                            "ddot" => ('\u{0308}', false),
                            "dddot" => ('\u{20DB}', false),
                            "acute" => ('\u{0301}', false),
                            "grave" => ('\u{0300}', false),
                            "check" => ('\u{030C}', false),
                            "breve" => ('\u{0306}', false),
                            _ => ('\u{030A}', false),
                        };
                        if let Some(id) = self.font.glyph_id(ch) {
                            let s = if wide {
                                self.font.stretch(id, bw / u, false)
                            } else {
                                Stretched { pieces: vec![crate::font::Piece { id, offset: 0.0 }], extent: 0.0 }
                            };
                            let aid = s.pieces[0].id;
                            let m = self.font.metrics(aid);
                            // Where the accent's own centre is, and where the
                            // base wants it (slanted letters lean right).
                            let acc_centre = self.font.accent_attachment(aid).unwrap_or((m.x_min + m.x_max) / 2.0) * u;
                            let base_centre = glyph_id
                                .and_then(|g| self.font.accent_attachment(g))
                                .map_or(bw / 2.0, |a| a * u);
                            let rise = (bh - c.accent_base_height().value as f32 * u).max(0.0);
                            if wide && s.pieces.len() > 1 {
                                let (items, _) = self.horizontal(&s, ctx.style, (bw - s.extent * u) / 2.0, -rise);
                                out.items.extend(items);
                            } else {
                                out.items.push(Item::Glyph {
                                    id: aid,
                                    x: base_centre - acc_centre,
                                    y: -rise,
                                    size: self.size(ctx.style),
                                    ink: Ink::Normal,
                                });
                            }
                            out.h = bh.max(rise + m.height * u);
                        }
                    }
                }
                out.place(body, 0.0, 0.0);
                out.with_class(class)
            }

            Kind::Under => {
                let body = arg(0, ctx);
                let u = self.u(ctx.style);
                let mut out = Bx { w: body.w, h: body.h, d: body.d, ..Bx::default() };
                let (bw, bd) = (body.w, body.d);
                let mut class = Class::Ord;
                if name == "underline" {
                    let gap = c.underbar_vertical_gap().value as f32 * u;
                    let thick = c.underbar_rule_thickness().value as f32 * u;
                    out.items.push(Item::Rect { x: 0.0, y: bd + gap, w: bw, h: thick, ink: Ink::Normal });
                    out.d = bd + gap + thick + c.underbar_extra_descender().value as f32 * u;
                } else {
                    let ch = match name {
                        "underbrace" => '⏟',
                        "underleftarrow" => '←',
                        _ => '→',
                    };
                    if let Some(id) = self.font.glyph_id(ch) {
                        let s = self.font.stretch(id, bw / u, false);
                        let m = self.font.metrics(s.pieces[0].id);
                        let gap = em * 0.1;
                        let baseline = bd + gap + m.height * u;
                        let width = s.extent * u;
                        let (items, _) = self.horizontal(&s, ctx.style, (bw - width) / 2.0, baseline);
                        out.items.extend(items);
                        out.d = bd + gap + (m.height + m.depth) * u;
                    }
                    if name == "underbrace" {
                        class = Class::Op;
                        out.limits = true;
                    }
                }
                out.place(body, 0.0, 0.0);
                out.with_class(class)
            }

            Kind::Font => {
                let variant = Variant::from_command(name).unwrap_or(ctx.variant);
                let mut bx = arg(0, Ctx { variant, ..ctx });
                bx.limits = false;
                let class = if name.starts_with("operatorname") { Class::Op } else { Class::Ord };
                bx.with_class(class)
            }

            Kind::Overset | Kind::Underset => {
                let small = arg(0, Ctx { style: ctx.style.script(), ..ctx });
                let base = arg(1, ctx);
                let class = if name == "stackrel" { Class::Rel } else { base.class.unwrap_or(Class::Ord) };
                let gap = em * 0.12;
                let w = small.w.max(base.w);
                let mut out = Bx { w, h: base.h, d: base.d, ..Bx::default() };
                let (sw, sh, sd, bw, bh, bd) = (small.w, small.h, small.d, base.w, base.h, base.d);
                out.place(base, (w - bw) / 2.0, 0.0);
                if cmd.kind == Kind::Overset {
                    let y = -(bh + gap + sd);
                    out.h = -y + sh;
                    out.place(small, (w - sw) / 2.0, y);
                } else {
                    let y = bd + gap + sh;
                    out.d = y + sd;
                    out.place(small, (w - sw) / 2.0, y);
                }
                out.with_class(class)
            }

            Kind::XArrow => {
                let sctx = Ctx { style: ctx.style.script(), ..ctx };
                let above = arg(0, sctx);
                let below = opt.map(|r| self.row(r, &Self::child(path, i, 0), sctx, false));
                let u = self.u(ctx.style);
                let ch = if name == "xleftarrow" { '←' } else { '→' };
                let inner = above.w.max(below.as_ref().map_or(0.0, |b| b.w));
                let want = (inner + em * 0.9).max(em * 1.0);
                let mut out = Bx::empty();
                let _ = u;
                let (items, width, ah, ad) = self.arrow(ch, want, ctx.style, 0.0, 0.0);
                out.items.extend(items);
                out.w = width;
                out.h = ah;
                out.d = ad;
                let gap = em * 0.1;
                let (w, ah, ad) = (out.w, out.h, out.d);
                let (aw, abh, abd) = (above.w, above.h, above.d);
                let y = -(ah + gap + abd);
                out.h = -y + abh;
                out.place(above, (w - aw) / 2.0, y);
                if let Some(b) = below {
                    let y = ad + gap + b.h;
                    out.d = y + b.d;
                    let bw = b.w;
                    out.place(b, (w - bw) / 2.0, y);
                }
                out.with_class(Class::Rel)
            }

            Kind::Boxed => {
                let body = arg(0, ctx);
                let pad = em * 0.3;
                let thick = (em * 0.04).max(1.0);
                let mut out = Bx { w: body.w + 2.0 * pad, h: body.h + pad, d: body.d + pad, ..Bx::default() };
                out.items.push(Item::Frame { x: thick / 2.0, y: -out.h, w: out.w - thick, h: out.h + out.d, ink: Ink::Normal });
                out.place(body, pad, 0.0);
                out.with_class(Class::Ord)
            }

            Kind::Phantom => arg(0, ctx).dim().with_class(Class::Ord),

            Kind::Cancel => {
                let body = arg(0, ctx);
                let mut out = Bx { w: body.w, h: body.h, d: body.d, ..Bx::default() };
                let width = (em * 0.04).max(1.0);
                let (w, h, d) = (out.w, out.h, out.d);
                if name != "bcancel" {
                    out.items.push(Item::Line { x1: 0.0, y1: d, x2: w, y2: -h, width, ink: Ink::Normal });
                }
                if name != "cancel" {
                    out.items.push(Item::Line { x1: 0.0, y1: -h, x2: w, y2: d, width, ink: Ink::Normal });
                }
                out.place(body, 0.0, 0.0);
                out.with_class(Class::Ord)
            }

            Kind::Color => {
                // The colour name is shown small and dim so it stays editable.
                let label = arg(0, Ctx { style: Style::ScriptScript, variant: Variant::Roman, text: true }).dim();
                let body = arg(1, ctx);
                let mut out = Bx { h: body.h.max(label.h), d: body.d.max(label.d), ..Bx::default() };
                let lw = label.w + em * 0.1;
                let bw = body.w;
                out.place(label, 0.0, 0.0);
                out.place(body, lw, 0.0);
                out.w = lw + bw;
                out.with_class(Class::Ord)
            }

            Kind::Plain => {
                let class = match name {
                    "mathrel" => Class::Rel,
                    "mathbin" => Class::Bin,
                    "mathop" => Class::Op,
                    "mathopen" => Class::Open,
                    "mathclose" => Class::Close,
                    "mathpunct" => Class::Punct,
                    "mathinner" => Class::Inner,
                    _ => Class::Ord,
                };
                if name == "pmod" {
                    let mut out = self.kern(em * 0.5);
                    {
                        let part = "(mod ";
                        let t = self.text(part, ctx.style, Variant::Roman, Ink::Normal);
                        let (x, w) = (out.w, t.w);
                        out.h = out.h.max(t.h);
                        out.d = out.d.max(t.d);
                        out.place(t, x, 0.0);
                        out.w += w;
                    }
                    let body = arg(0, ctx);
                    let (x, w) = (out.w, body.w);
                    out.h = out.h.max(body.h);
                    out.d = out.d.max(body.d);
                    out.place(body, x, 0.0);
                    out.w += w;
                    let t = self.text(")", ctx.style, Variant::Roman, Ink::Normal);
                    let (x, w) = (out.w, t.w);
                    out.place(t, x, 0.0);
                    out.w += w;
                    return out.with_class(Class::Ord);
                }
                let mut bx = arg(0, ctx);
                bx.limits = name == "mathop" && ctx.style == Style::Display;
                bx.with_class(class)
            }
        }
    }

    // ---- grids ------------------------------------------------------------

    fn grid_spec(&self, name: &str, arg: Option<&str>, grid: &Grid, ctx: Ctx) -> GridSpec {
        let n = grid.ncols().max(1);
        let uniform = |a: Align, sep: f32| (vec![a; n], vec![sep; n]);
        let pairs = |gap: f32| {
            let aligns = (0..n).map(|c| if c % 2 == 0 { Align::Right } else { Align::Left }).collect();
            let seps = (0..n).map(|c| if c % 2 == 0 { gap } else { 0.0 }).collect();
            (aligns, seps)
        };
        let display = ctx.style == Style::Display;
        let (columns, style, left, right, row_gap, relation_columns) = match name {
            "pmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('('), Some(')'), 0.0, false),
            "bmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('['), Some(']'), 0.0, false),
            "Bmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('{'), Some('}'), 0.0, false),
            "vmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('|'), Some('|'), 0.0, false),
            "Vmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('‖'), Some('‖'), 0.0, false),
            "smallmatrix" => (uniform(Align::Center, 0.5), Style::Script, None, None, 0.0, false),
            "substack" | "subarray" => (uniform(Align::Center, 0.5), Style::Script, None, None, 0.0, false),
            "cases" => (uniform(Align::Left, 1.0), Style::Text, Some('{'), None, 0.0, false),
            "aligned" | "split" | "alignedat" | "align" | "alignat" | "flalign" | "eqnarray" => {
                (pairs(2.0), Style::Display, None, None, 0.3, true)
            }
            "gathered" | "gather" | "multline" => (uniform(Align::Center, 1.0), Style::Display, None, None, 0.3, false),
            "array" => {
                let spec: Vec<Align> = arg
                    .unwrap_or("")
                    .chars()
                    .filter_map(|c| match c {
                        'l' => Some(Align::Left),
                        'c' => Some(Align::Center),
                        'r' => Some(Align::Right),
                        _ => None,
                    })
                    .collect();
                let aligns = (0..n).map(|c| spec.get(c).copied().unwrap_or(Align::Center)).collect();
                ((aligns, vec![1.0; n]), if display { Style::Text } else { ctx.style }, None, None, 0.0, false)
            }
            _ => (uniform(Align::Center, 1.0), Style::Text, None, None, 0.0, false),
        };
        let (aligns, col_sep) = columns;
        GridSpec { aligns, col_sep, style, left, right, row_gap, relation_columns }
    }

    fn grid(&self, grid: &Grid, spec: &GridSpec, path: &Path, node: usize, ctx: Ctx) -> Bx {
        let cctx = Ctx { style: spec.style, ..ctx };
        let em = self.size(spec.style);
        let ncols = grid.ncols().max(1);
        let mut cells: Vec<Vec<Bx>> = Vec::new();
        for (r, row) in grid.rows.iter().enumerate() {
            let mut out = Vec::new();
            for (c, cell) in row.iter().enumerate() {
                let p = Self::child(path, node, r * ncols + c);
                let lead = spec.relation_columns && c % 2 == 1;
                out.push(self.row(cell, &p, cctx, lead));
            }
            cells.push(out);
        }

        let mut col_w = vec![0.0f32; ncols];
        for row in &cells {
            for (c, b) in row.iter().enumerate() {
                col_w[c] = col_w[c].max(b.w);
            }
        }
        // Every row is at least a strut high so rows keep an even rhythm.
        // `cases` stretches its rows by 1.2, as LaTeX does.
        let stretch = if spec.left == Some('{') && spec.right.is_none() { 1.2 } else { 1.0 };
        let (strut_h, strut_d) = (em * 0.84 * stretch, em * 0.36 * stretch);
        let rows_hd: Vec<(f32, f32)> = cells
            .iter()
            .map(|row| {
                row.iter().fold((strut_h, strut_d), |(h, d), b| (h.max(b.h), d.max(b.d)))
            })
            .collect();
        let total: f32 =
            rows_hd.iter().map(|(h, d)| h + d).sum::<f32>() + spec.row_gap * em * (rows_hd.len().saturating_sub(1)) as f32;

        let axis = self.axis(ctx.style);
        let mut inner = Bx { h: total / 2.0 + axis, d: total / 2.0 - axis, ..Bx::default() };
        let mut col_x = vec![0.0f32; ncols];
        let mut x = 0.0;
        for c in 0..ncols {
            if c > 0 {
                x += spec.col_sep[c] * em;
            }
            col_x[c] = x;
            x += col_w[c];
        }
        inner.w = x;

        let mut y = -inner.h;
        for (r, row) in cells.into_iter().enumerate() {
            let (h, d) = rows_hd[r];
            let baseline = y + h;
            for (c, b) in row.into_iter().enumerate() {
                let dx = match spec.aligns[c] {
                    Align::Left => 0.0,
                    Align::Center => (col_w[c] - b.w) / 2.0,
                    Align::Right => col_w[c] - b.w,
                };
                inner.place(b, col_x[c] + dx, baseline);
            }
            y = baseline + d + spec.row_gap * em;
        }

        if spec.left.is_some() || spec.right.is_some() {
            self.delimited(inner, spec.left, spec.right, ctx.style)
        } else {
            inner
        }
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
