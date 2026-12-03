//! Editing: the cursor, typing, selection, structural commands and undo.
//!
//! The editor owns a [`Formula`] and a cursor. A cursor position is a row
//! (addressed by a [`Path`]) and a gap between two of its nodes. A selection
//! is always a range inside one row; extending it past the end of a row
//! selects the enclosing structure as a whole.

use crate::commands::{self, Kind};
use crate::macros::Macros;
use crate::model::{Formula, Grid, Hull, Node, Path, Row, Step};
use crate::{parser, symbols, writer};
use std::sync::Arc;

mod clipboard;
mod deleting;
mod grids;
mod insert;
mod keys;
mod lyx;
mod movement;
mod typing;

pub use grids::GridFeature;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub path: Path,
    pub pos: usize,
}

#[derive(Clone)]
struct Snapshot {
    formula: Formula,
    cursor: Cursor,
    anchor: Option<usize>,
}

/// A command being typed after a backslash.
struct Pending {
    name: String,
    /// What was selected when the backslash was typed; it becomes the
    /// command's argument, or is put back if the command is cancelled.
    selection: Row,
}

pub struct Editor {
    formula: Formula,
    cursor: Cursor,
    /// Other end of the selection, in the cursor's row.
    anchor: Option<usize>,
    /// Where a selection was started, which may be deeper in the tree than
    /// the row the selection ends up in.
    mark: Option<Cursor>,
    pending: Option<Pending>,
    /// The user's macros, from the preamble.
    macros: Arc<Macros>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

/// The explicit spaces the space key cycles through.
const SPACES: &[&str] = &[",", ":", ";", "quad", "qquad", " ", "!", "negmedspace", "negthickspace"];
const UNDO_LIMIT: usize = 500;

impl Default for Editor {
    fn default() -> Self {
        Editor::new(Formula::display(Row::new()))
    }
}

impl Editor {
    pub fn new(formula: Formula) -> Self {
        let mut e = Editor {
            formula,
            cursor: Cursor { path: Formula::root_path(), pos: 0 },
            anchor: None,
            mark: None,
            pending: None,
            macros: Arc::new(Macros::none()),
            undo: Vec::new(),
            redo: Vec::new(),
        };
        e.sanitize();
        e.cursor.pos = e.row().len();
        e
    }

    pub fn from_latex(src: &str) -> (Self, Vec<String>) {
        let parsed = parser::parse_formula(src);
        (Editor::new(parsed.value), parsed.warnings)
    }

    // ---- reading ----------------------------------------------------------

    pub fn formula(&self) -> &Formula {
        &self.formula
    }

    pub fn cursor(&self) -> &Cursor {
        &self.cursor
    }

    /// LaTeX for the whole formula, with its outer delimiters.
    pub fn latex(&self) -> String {
        writer::write_formula(&self.formula)
    }

    /// LaTeX for the contents only.
    pub fn body_latex(&self) -> String {
        writer::write_body(&self.formula)
    }

    /// The selected range in the cursor's row, as `(path, start, end)`.
    pub fn selection(&self) -> Option<(&Path, usize, usize)> {
        let a = self.anchor?;
        let p = self.cursor.pos;
        (a != p).then(|| (&self.cursor.path, a.min(p), a.max(p)))
    }

    /// The command name typed so far after a backslash, if any.
    pub fn pending_command(&self) -> Option<&str> {
        self.pending.as_ref().map(|p| p.name.as_str())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn row(&self) -> &Row {
        self.formula.row_at(&self.cursor.path).expect("cursor path is valid")
    }

    fn row_mut(&mut self) -> &mut Row {
        self.formula.row_at_mut(&self.cursor.path).expect("cursor path is valid")
    }

    fn in_text(&self) -> bool {
        matches!(self.formula.owner_at(&self.cursor.path), Some(Node::Text { .. }))
    }

    fn range(&self) -> Option<(usize, usize)> {
        self.selection().map(|(_, s, e)| (s, e))
    }

    // ---- undo -------------------------------------------------------------

    fn checkpoint(&mut self) {
        self.undo.push(Snapshot { formula: self.formula.clone(), cursor: self.cursor.clone(), anchor: self.anchor });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self) -> bool {
        self.pending = None;
        let Some(s) = self.undo.pop() else { return false };
        self.redo.push(Snapshot { formula: self.formula.clone(), cursor: self.cursor.clone(), anchor: self.anchor });
        self.formula = s.formula;
        self.cursor = s.cursor;
        self.anchor = s.anchor;
        true
    }

    pub fn redo(&mut self) -> bool {
        self.pending = None;
        let Some(s) = self.redo.pop() else { return false };
        self.undo.push(Snapshot { formula: self.formula.clone(), cursor: self.cursor.clone(), anchor: self.anchor });
        self.formula = s.formula;
        self.cursor = s.cursor;
        self.anchor = s.anchor;
        true
    }

    // ---- whole-formula operations -----------------------------------------

    /// The user's macros the editor knows.
    pub fn macros(&self) -> &Arc<Macros> {
        &self.macros
    }

    /// Tells the editor which macros the preamble defines. The formula is
    /// read again, so `\norm{x}` turns into a structure when `\norm`
    /// becomes known, and back into a name and a group when it goes.
    pub fn set_macros(&mut self, macros: Arc<Macros>) {
        if *macros == *self.macros {
            return;
        }
        let latex = self.latex();
        self.macros = macros;
        self.pending = None;
        self.formula = parser::parse_formula_with(&latex, &self.macros).value;
        self.sanitize();
        self.anchor = None;
        self.mark = None;
        self.cursor = Cursor { path: Formula::root_path(), pos: 0 };
        self.cursor.pos = self.row().len();
    }

    /// Replaces the formula with parsed LaTeX. Returns parser warnings.
    pub fn set_latex(&mut self, src: &str) -> Vec<String> {
        let parsed = parser::parse_formula_with(src, &self.macros);
        if parsed.value == self.formula {
            return parsed.warnings;
        }
        self.checkpoint();
        self.pending = None;
        self.formula = parsed.value;
        self.sanitize();
        self.anchor = None;
        self.cursor = Cursor { path: Formula::root_path(), pos: 0 };
        self.cursor.pos = self.row().len();
        parsed.warnings
    }

    pub fn set_hull(&mut self, hull: Hull) {
        if self.formula.hull == hull {
            return;
        }
        self.checkpoint();
        if !hull.is_grid() && (self.formula.grid.nrows() > 1 || self.formula.grid.ncols() > 1) {
            // Keep the rows by moving them into an inner environment.
            let grid = std::mem::take(&mut self.formula.grid);
            let name = if grid.ncols() > 1 { "aligned" } else { "gathered" };
            self.formula.grid = Grid::single(vec![Node::Env { name: name.into(), arg: None, grid }]);
            self.cursor = Cursor { path: Formula::root_path(), pos: 1 };
            self.anchor = None;
        }
        self.formula.hull = hull;
        self.formula.arg = None;
    }

    /// Makes the tree safe to edit: every grid is rectangular and non-empty.
    fn sanitize(&mut self) {
        fn fix_row(row: &mut Row) {
            for n in row {
                if let Node::Env { grid, .. } = n {
                    if grid.rows.is_empty() {
                        grid.rows.push(vec![Row::new()]);
                    }
                    grid.normalize();
                }
                for c in 0..n.cell_count() {
                    if let Some(r) = n.cell_mut(c) {
                        fix_row(r);
                    }
                }
            }
        }
        if self.formula.grid.rows.is_empty() {
            self.formula.grid.rows.push(vec![Row::new()]);
        }
        self.formula.grid.normalize();
        for row in self.formula.grid.rows.iter_mut().flatten() {
            fix_row(row);
        }
    }
}


/// The cell entered when the cursor moves horizontally onto a node, or
/// `None` if it steps over the node. Scripts are entered with Up/Down only.
fn entry_cell(node: &Node, from_left: bool) -> Option<usize> {
    match node {
        Node::Char(_) | Node::Sym(_) | Node::Raw(_) | Node::Script { .. } => None,
        Node::Group(_) | Node::Delim { .. } | Node::Text { .. } => Some(0),
        Node::Env { .. } => Some(if from_left { 0 } else { node.cell_count() - 1 }),
        Node::Macro { args, .. } => (!args.is_empty()).then(|| if from_left { 0 } else { args.len() - 1 }),
        Node::Cmd { name, opt, args } => {
            if args.is_empty() {
                return None;
            }
            let first = usize::from(opt.is_some());
            let kind = commands::lookup(name).map(|c| c.kind);
            Some(match kind {
                Some(Kind::Overset | Kind::Underset) => first + 1,
                Some(Kind::Sqrt | Kind::Color) => {
                    if from_left {
                        0
                    } else {
                        node.cell_count() - 1
                    }
                }
                _ => first,
            })
        }
    }
}

/// The cell Left/Right moves to from the edge of `cell`, or `None` to leave
/// the node. Vertically stacked cells (fractions) are not linked this way.
fn sibling_cell(owner: &Node, cell: usize, forward: bool) -> Option<usize> {
    let linear = match owner {
        Node::Env { .. } | Node::Macro { .. } => true,
        Node::Cmd { name, .. } => matches!(commands::lookup(name).map(|c| c.kind), Some(Kind::Sqrt | Kind::Color)),
        _ => false,
    };
    if !linear {
        return None;
    }
    if forward {
        (cell + 1 < owner.cell_count()).then_some(cell + 1)
    } else {
        cell.checked_sub(1)
    }
}

/// The cell above or below `cell` inside `owner`.
fn vertical_cell(owner: &Node, cell: usize, up: bool) -> Option<usize> {
    match owner {
        Node::Script { sub, sup } => {
            let both = sub.is_some() && sup.is_some();
            match (cell, up) {
                (0, true) if both => Some(1),
                (1, false) if both => Some(0),
                _ => None,
            }
        }
        Node::Env { grid, .. } => {
            let cols = grid.ncols().max(1);
            if up {
                cell.checked_sub(cols)
            } else {
                Some(cell + cols).filter(|c| *c < grid.nrows() * cols)
            }
        }
        Node::Cmd { name, opt, .. } => {
            let has_opt = opt.is_some();
            // (cell on top, cell at the bottom)
            let (top, bottom) = match commands::lookup(name)?.kind {
                Kind::Frac | Kind::Binom => (0, 1),
                Kind::Overset => (0, 1),
                Kind::Underset => (1, 0),
                Kind::Sqrt if has_opt => (0, 1),
                Kind::XArrow if has_opt => (1, 0),
                _ => return None,
            };
            match (up, cell) {
                (true, c) if c == bottom => Some(top),
                (false, c) if c == top => Some(bottom),
                _ => None,
            }
        }
        _ => None,
    }
}
