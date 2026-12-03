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
const SPACES: &[&str] = &[",", ":", ";", "quad", "qquad", "!"];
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

    // ---- typing -----------------------------------------------------------

    /// Handles one typed character.
    pub fn type_char(&mut self, c: char) {
        if let Some(p) = &mut self.pending {
            if c.is_ascii_alphabetic() {
                p.name.push(c);
                return;
            }
            if p.name.is_empty() && !c.is_whitespace() {
                // Control symbols: `\{`, `\,`, `\|` ...
                p.name.push(c);
                self.commit_command();
                return;
            }
            let depth = self.cursor.path.len();
            self.commit_command();
            if c == ' ' {
                return;
            }
            if c == '{' {
                // A brace straight after a command name opens its argument.
                // If the command has one, the cursor is already in it;
                // otherwise this is a TeX group, as in LyX.
                if self.cursor.path.len() == depth {
                    self.insert_group(Row::new());
                }
                return;
            }
        }
        if c.is_control() {
            return;
        }
        if self.in_text() {
            self.checkpoint();
            self.delete_selection();
            self.insert_node(Node::Char(c));
            return;
        }
        match c {
            '\\' => {
                self.checkpoint();
                let selection = self.take_selection();
                self.pending = Some(Pending { name: String::new(), selection });
            }
            '^' | '_' => self.script(c == '^'),
            '\'' => self.prime(),
            ' ' => self.space(),
            '{' | '}' | '%' | '#' | '$' | '&' => self.replace_selection(Node::Sym(c.to_string())),
            '~' => self.replace_selection(Node::Raw("~".into())),
            _ => self.replace_selection(Node::Char(c)),
        }
    }

    /// Inserts a TeX group `{...}` holding `body` and puts the cursor at
    /// its end.
    fn insert_group(&mut self, body: Row) {
        let pos = self.cursor.pos;
        let n = body.len();
        self.row_mut().insert(pos, Node::Group(body));
        self.anchor = None;
        self.cursor.path.push(Step { node: pos, cell: 0 });
        self.cursor.pos = n;
    }

    fn replace_selection(&mut self, node: Node) {
        self.checkpoint();
        self.delete_selection();
        self.insert_node(node);
    }

    fn insert_node(&mut self, node: Node) {
        let pos = self.cursor.pos;
        self.row_mut().insert(pos, node);
        self.cursor.pos += 1;
        self.anchor = None;
    }

    fn delete_selection(&mut self) -> bool {
        !self.take_selection().is_empty()
    }

    fn take_selection(&mut self) -> Row {
        let Some((s, e)) = self.range() else {
            self.anchor = None;
            return Row::new();
        };
        let taken: Row = self.row_mut().drain(s..e).collect();
        self.cursor.pos = s;
        self.anchor = None;
        taken
    }

    fn script(&mut self, is_sup: bool) {
        self.checkpoint();
        let selection = self.take_selection();
        let pos = self.cursor.pos;
        let row = self.row_mut();
        let is_script = |n: Option<&Node>| matches!(n, Some(Node::Script { .. }));
        let idx = if pos > 0 && is_script(row.get(pos - 1)) {
            pos - 1
        } else if is_script(row.get(pos)) {
            pos
        } else {
            row.insert(pos, Node::Script { sub: None, sup: None });
            pos
        };
        let Node::Script { sub, sup } = &mut row[idx] else { unreachable!("checked above") };
        let slot = if is_sup { &mut *sup } else { &mut *sub };
        let cell_row = slot.get_or_insert_with(Row::new);
        cell_row.extend(selection);
        let end = cell_row.len();
        let cell = if is_sup { usize::from(sub.is_some()) } else { 0 };
        self.cursor.path.push(Step { node: idx, cell });
        self.cursor.pos = end;
    }

    fn prime(&mut self) {
        self.checkpoint();
        self.delete_selection();
        let pos = self.cursor.pos;
        let row = self.row_mut();
        if pos > 0 {
            if let Node::Script { sup, .. } = &mut row[pos - 1] {
                sup.get_or_insert_with(Row::new).push(Node::sym("prime"));
                return;
            }
        }
        row.insert(pos, Node::Script { sub: None, sup: Some(vec![Node::sym("prime")]) });
        self.cursor.pos += 1;
    }

    fn space(&mut self) {
        let pos = self.cursor.pos;
        let cycle = pos > 0
            && matches!(&self.row()[pos - 1], Node::Sym(n) if SPACES.contains(&n.as_str()));
        if cycle {
            // Pressing space again widens the space just inserted.
            self.checkpoint();
            if let Node::Sym(n) = &mut self.row_mut()[pos - 1] {
                let i = SPACES.iter().position(|s| *s == n.as_str()).unwrap_or(0);
                *n = SPACES[(i + 1) % SPACES.len()].to_string();
            }
        } else if self.range().is_some() {
            self.anchor = None;
        } else if self.cursor.path.len() > 1 {
            self.exit_right();
        } else {
            self.replace_selection(Node::sym(","));
        }
    }

    /// Leaves the current structure, putting the cursor just after it.
    fn exit_right(&mut self) {
        let old = self.cursor.path.clone();
        if let Some(step) = (self.cursor.path.len() > 1).then(|| self.cursor.path.pop()).flatten() {
            self.cursor.pos = step.node + 1;
        }
        self.anchor = None;
        self.left_row(old);
    }

    // ---- commands ---------------------------------------------------------

    /// Finishes the command being typed after a backslash.
    pub fn commit_command(&mut self) {
        let Some(p) = self.pending.take() else { return };
        if p.name.is_empty() {
            self.restore(p.selection);
            return;
        }
        self.insert_named(&p.name, p.selection);
    }

    /// Replaces the name being typed (used by completion).
    pub fn set_pending_command(&mut self, name: &str) {
        if let Some(p) = &mut self.pending {
            p.name = name.to_string();
        }
    }

    /// Abandons a command being typed, or clears the selection.
    pub fn escape(&mut self) {
        if let Some(p) = self.pending.take() {
            self.restore(p.selection);
            self.undo.pop();
        } else {
            self.anchor = None;
        }
    }

    fn restore(&mut self, selection: Row) {
        if selection.is_empty() {
            return;
        }
        let pos = self.cursor.pos;
        let n = selection.len();
        self.row_mut().splice(pos..pos, selection);
        self.anchor = Some(pos);
        self.cursor.pos = pos + n;
    }

    /// Inserts a command, symbol or environment by name (no backslash). A
    /// selection becomes the main argument.
    pub fn insert_command(&mut self, name: &str) {
        self.pending = None;
        self.checkpoint();
        let selection = if self.in_text() { Row::new() } else { self.take_selection() };
        self.insert_named(name, selection);
    }

    fn insert_named(&mut self, name: &str, selection: Row) {
        let pos = self.cursor.pos;
        // (node, cell to enter, position inside it)
        let user = self.macros.get(name).map(|m| (m.args, m.default.is_some()));
        let (node, enter): (Node, Option<(usize, usize)>) = if let Some((count, _)) = user.filter(|u| u.0 > 0) {
            // A macro of the user's: its first argument takes the selection.
            let mut args = vec![Row::new(); count];
            args[0] = selection;
            let enter = (0..count).find(|&i| args[i].is_empty()).map(|i| (i, 0));
            (Node::Cmd { name: name.into(), opt: None, args }, enter)
        } else if user.is_some_and(|u| u.1) {
            // Only an optional argument, which is left out.
            (Node::Cmd { name: name.into(), opt: None, args: Vec::new() }, None)
        } else if user.is_some() {
            let n = selection.len();
            self.row_mut().splice(pos..pos, selection);
            self.cursor.pos = pos + n;
            self.insert_node(Node::Sym(name.into()));
            return;
        } else if let Some(cmd) = commands::lookup(name) {
            let mut args = vec![Row::new(); cmd.args];
            let main = match cmd.kind {
                Kind::Overset | Kind::Underset | Kind::Color => 1,
                _ => 0,
            };
            args[main] = selection;
            let enter = (0..cmd.args).find(|&i| args[i].is_empty()).map(|i| (i, 0));
            (Node::Cmd { name: name.into(), opt: None, args }, enter)
        } else if commands::environment(name).is_some() || name == "substack" {
            let (rows, cols) = match name {
                "substack" | "gathered" => (2, 1),
                _ => (2, 2),
            };
            let mut grid = Grid::new(rows, cols);
            let filled = !selection.is_empty();
            grid.rows[0][0] = selection;
            let arg = match name {
                "array" => Some("{cc}".to_string()),
                "alignedat" => Some("{1}".to_string()),
                "subarray" => Some("{c}".to_string()),
                _ => None,
            };
            (Node::Env { name: name.into(), arg, grid }, Some((usize::from(filled), 0)))
        } else if commands::is_text_command(name) {
            let n = selection.len();
            (Node::Text { name: name.into(), body: selection }, Some((0, n)))
        } else if name == "left" {
            let n = selection.len();
            (Node::Delim { left: "(".into(), right: ")".into(), body: selection }, Some((0, n)))
        } else {
            // A symbol or an unknown command: the selection stays in place.
            let n = selection.len();
            self.row_mut().splice(pos..pos, selection);
            self.cursor.pos = pos + n;
            self.insert_node(Node::Sym(name.into()));
            return;
        };
        self.row_mut().insert(pos, node);
        self.anchor = None;
        match enter {
            Some((cell, p)) => {
                self.cursor.path.push(Step { node: pos, cell });
                self.cursor.pos = p;
            }
            None => self.cursor.pos = pos + 1,
        }
    }

    /// Wraps the selection (or nothing) in `\left` ... `\right` delimiters.
    pub fn insert_delimiters(&mut self, left: &str, right: &str) {
        self.pending = None;
        self.checkpoint();
        let body = self.take_selection();
        let pos = self.cursor.pos;
        let n = body.len();
        self.row_mut().insert(pos, Node::Delim { left: left.into(), right: right.into(), body });
        self.cursor.path.push(Step { node: pos, cell: 0 });
        self.cursor.pos = n;
    }

    /// Inserts a grid environment of the given size.
    pub fn insert_matrix(&mut self, name: &str, rows: usize, cols: usize) {
        self.pending = None;
        self.checkpoint();
        self.delete_selection();
        let pos = self.cursor.pos;
        let arg = (name == "array").then(|| format!("{{{}}}", "c".repeat(cols.max(1))));
        let grid = Grid::new(rows.max(1), cols.max(1));
        self.row_mut().insert(pos, Node::Env { name: name.into(), arg, grid });
        self.cursor.path.push(Step { node: pos, cell: 0 });
        self.cursor.pos = 0;
    }

    /// Like [`Editor::completions`], with the user's macros in front: what
    /// someone defined themselves is what they most likely mean.
    pub fn complete(&self, prefix: &str, limit: usize) -> Vec<String> {
        let mut out: Vec<String> = self.macros.iter().map(|m| m.name.clone()).filter(|n| n.starts_with(prefix)).collect();
        out.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
        for name in Editor::completions(prefix, usize::MAX) {
            if !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        }
        out.truncate(limit);
        out
    }

    /// Built-in command names starting with `prefix`, for completion.
    pub fn completions(prefix: &str, limit: usize) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        let names = commands::COMMANDS
            .iter()
            .map(|c| c.name)
            .chain(symbols::FUNCTIONS.iter().map(|f| f.0))
            .chain(symbols::SYMBOLS.iter().map(|s| s.name))
            .chain(commands::ENVIRONMENTS.iter().map(|e| e.0))
            .chain(commands::TEXT_COMMANDS.iter().copied());
        for n in names {
            if n.starts_with(prefix) && n.chars().all(|c| c.is_ascii_alphabetic()) && !out.contains(&n) {
                out.push(n);
            }
        }
        // Shorter names first: `\in` before `\infty` before `\int`.
        out.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
        out.truncate(limit);
        out
    }

    // ---- movement ---------------------------------------------------------

    /// Places the cursor (from a mouse click). With `extend`, selects from
    /// the previous position if it is in the same row.
    pub fn set_cursor(&mut self, path: Path, pos: usize, extend: bool) {
        self.commit_command();
        let Some(row) = self.formula.row_at(&path) else { return };
        let pos = pos.min(row.len());
        if extend {
            self.select_to(path, pos);
            return;
        }
        let old = std::mem::replace(&mut self.cursor.path, path);
        self.cursor.pos = pos;
        self.anchor = None;
        self.mark = None;
        self.left_row(old);
    }

    /// Extends the selection to a position anywhere in the formula. The
    /// selection is made in the innermost row that holds both ends, so a
    /// structure only partly covered is selected whole.
    pub fn select_to(&mut self, path: Path, pos: usize) {
        self.commit_command();
        let Some(row) = self.formula.row_at(&path) else { return };
        let pos = pos.min(row.len());
        if self.anchor.is_none() {
            self.mark = None;
        }
        let valid = |m: &Cursor| self.formula.row_at(&m.path).is_some_and(|r| m.pos <= r.len());
        let mark = match &self.mark {
            Some(m) if valid(m) => m.clone(),
            _ => Cursor { path: self.cursor.path.clone(), pos: self.anchor.unwrap_or(self.cursor.pos) },
        };
        self.mark = Some(mark.clone());

        let shared = mark.path.iter().zip(&path).take_while(|(a, b)| a == b).count();
        if shared == 0 {
            // Different outer cells cannot be selected together.
            return;
        }
        // Each end is either a position in the shared row or, if it lies
        // deeper, the whole node that contains it.
        let span = |p: &Path, at: usize| if p.len() == shared { (at, at) } else { (p[shared].node, p[shared].node + 1) };
        let (a0, a1) = span(&mark.path, mark.pos);
        let (b0, b1) = span(&path, pos);
        let (start, end) = (a0.min(b0), a1.max(b1));
        let forward = b1 > a1 || (b1 == a1 && b0 >= a0);
        self.cursor.path = mark.path[..shared].to_vec();
        if forward {
            self.anchor = Some(start);
            self.cursor.pos = end;
        } else {
            self.anchor = Some(end);
            self.cursor.pos = start;
        }
    }

    /// Selects the whole row the cursor is in.
    pub fn select_row(&mut self) {
        self.commit_command();
        self.mark = None;
        self.anchor = Some(0);
        self.cursor.pos = self.row().len();
    }

    pub fn move_right(&mut self, extend: bool) {
        self.commit_command();
        let len = self.row().len();
        if extend {
            self.anchor.get_or_insert(self.cursor.pos);
            if self.cursor.pos < len {
                self.cursor.pos += 1;
            } else if self.cursor.path.len() > 1 {
                // Past the end of a cell: select the whole structure.
                let step = self.cursor.path.pop().expect("len > 1");
                self.anchor = Some(step.node);
                self.cursor.pos = step.node + 1;
            }
            return;
        }
        if let Some((_, e)) = self.range() {
            self.anchor = None;
            self.cursor.pos = e;
            return;
        }
        self.anchor = None;
        let old = self.cursor.path.clone();
        let pos = self.cursor.pos;
        if pos < len {
            match entry_cell(&self.row()[pos], true) {
                Some(cell) => {
                    self.cursor.path.push(Step { node: pos, cell });
                    self.cursor.pos = 0;
                }
                None => self.cursor.pos += 1,
            }
        } else {
            let step = *self.cursor.path.last().expect("never empty");
            let next = match self.formula.owner_at(&self.cursor.path) {
                Some(owner) => sibling_cell(owner, step.cell, true),
                None => {
                    let total = self.formula.grid.nrows() * self.formula.grid.ncols();
                    (step.cell + 1 < total).then_some(step.cell + 1)
                }
            };
            match next {
                Some(c) => {
                    self.cursor.path.last_mut().expect("never empty").cell = c;
                    self.cursor.pos = 0;
                }
                None if self.cursor.path.len() > 1 => {
                    self.cursor.path.pop();
                    self.cursor.pos = step.node + 1;
                }
                None => {}
            }
        }
        self.left_row(old);
    }

    pub fn move_left(&mut self, extend: bool) {
        self.commit_command();
        if extend {
            self.anchor.get_or_insert(self.cursor.pos);
            if self.cursor.pos > 0 {
                self.cursor.pos -= 1;
            } else if self.cursor.path.len() > 1 {
                let step = self.cursor.path.pop().expect("len > 1");
                self.anchor = Some(step.node + 1);
                self.cursor.pos = step.node;
            }
            return;
        }
        if let Some((s, _)) = self.range() {
            self.anchor = None;
            self.cursor.pos = s;
            return;
        }
        self.anchor = None;
        let old = self.cursor.path.clone();
        let pos = self.cursor.pos;
        if pos > 0 {
            match entry_cell(&self.row()[pos - 1], false) {
                Some(cell) => {
                    self.cursor.path.push(Step { node: pos - 1, cell });
                    self.cursor.pos = self.row().len();
                }
                None => self.cursor.pos -= 1,
            }
        } else {
            let step = *self.cursor.path.last().expect("never empty");
            let prev = match self.formula.owner_at(&self.cursor.path) {
                Some(owner) => sibling_cell(owner, step.cell, false),
                None => step.cell.checked_sub(1),
            };
            match prev {
                Some(c) => {
                    self.cursor.path.last_mut().expect("never empty").cell = c;
                    self.cursor.pos = self.row().len();
                }
                None if self.cursor.path.len() > 1 => {
                    self.cursor.path.pop();
                    self.cursor.pos = step.node;
                }
                None => {}
            }
        }
        self.left_row(old);
    }

    /// Home: start of the cell; pressed again there, start of the line.
    pub fn move_home(&mut self, extend: bool) {
        self.commit_command();
        if extend {
            self.anchor.get_or_insert(self.cursor.pos);
        } else {
            self.anchor = None;
            if self.cursor.pos == 0 && self.cursor.path.len() > 1 {
                let old = self.cursor.path.clone();
                self.cursor.path.truncate(1);
                self.left_row(old);
            }
        }
        self.cursor.pos = 0;
    }

    /// End: end of the cell; pressed again there, end of the line.
    pub fn move_end(&mut self, extend: bool) {
        self.commit_command();
        if extend {
            self.anchor.get_or_insert(self.cursor.pos);
        } else {
            self.anchor = None;
            if self.cursor.pos == self.row().len() && self.cursor.path.len() > 1 {
                let old = self.cursor.path.clone();
                self.cursor.path.truncate(1);
                self.left_row(old);
            }
        }
        self.cursor.pos = self.row().len();
    }

    /// The row an Up or Down key press should move to, if any. The caller
    /// chooses the position inside it (usually by horizontal distance) and
    /// calls [`Editor::set_cursor`].
    pub fn vertical_target(&self, up: bool) -> Option<Path> {
        let row = self.row();
        let pos = self.cursor.pos;
        // A script next to the cursor is entered first.
        for idx in [pos.checked_sub(1), Some(pos)].into_iter().flatten() {
            if let Some(Node::Script { sub, sup }) = row.get(idx) {
                let cell = if up { sup.as_ref().map(|_| usize::from(sub.is_some())) } else { sub.as_ref().map(|_| 0) };
                if let Some(cell) = cell {
                    let mut p = self.cursor.path.clone();
                    p.push(Step { node: idx, cell });
                    return Some(p);
                }
            }
        }
        // Otherwise the nearest enclosing structure with a cell above/below.
        for depth in (1..self.cursor.path.len()).rev() {
            let step = self.cursor.path[depth];
            let owner = self.formula.row_at(&self.cursor.path[..depth])?.get(step.node)?;
            if let Some(cell) = vertical_cell(owner, step.cell, up) {
                let mut p = self.cursor.path[..depth].to_vec();
                p.push(Step { node: step.node, cell });
                return Some(p);
            }
        }
        let cols = self.formula.grid.ncols().max(1);
        let total = self.formula.grid.nrows() * cols;
        let cell = self.cursor.path[0].cell;
        let target = if up { cell.checked_sub(cols) } else { Some(cell + cols).filter(|c| *c < total) };
        target.map(|c| vec![Step { node: 0, cell: c }])
    }

    /// Moves up or down, keeping the position index where possible. The
    /// window uses [`Editor::vertical_target`] with real geometry instead.
    pub fn move_vertical(&mut self, up: bool) -> bool {
        self.commit_command();
        let Some(path) = self.vertical_target(up) else { return false };
        let pos = self.cursor.pos;
        self.set_cursor(path, pos, false);
        true
    }

    /// Tab: next cell of the enclosing structure, or out of it.
    pub fn next_cell(&mut self, back: bool) {
        self.commit_command();
        self.anchor = None;
        let old = self.cursor.path.clone();
        let step = *self.cursor.path.last().expect("never empty");
        let count = match self.formula.owner_at(&self.cursor.path) {
            Some(owner) => owner.cell_count(),
            None => self.formula.grid.nrows() * self.formula.grid.ncols(),
        };
        if count <= 1 {
            if self.cursor.path.len() > 1 {
                self.cursor.path.pop();
                self.cursor.pos = if back { step.node } else { step.node + 1 };
            }
        } else {
            let cell = if back { (step.cell + count - 1) % count } else { (step.cell + 1) % count };
            self.cursor.path.last_mut().expect("never empty").cell = cell;
            self.cursor.pos = if back { self.row().len() } else { 0 };
        }
        self.left_row(old);
    }

    pub fn select_all(&mut self) {
        self.commit_command();
        if self.formula.grid.nrows() * self.formula.grid.ncols() == 1 {
            let old = std::mem::replace(&mut self.cursor.path, Formula::root_path());
            self.left_row(old);
        }
        self.anchor = Some(0);
        self.cursor.pos = self.row().len();
    }

    /// Called after the cursor moved from the row at `old`: an empty script
    /// that the cursor has left is removed.
    fn left_row(&mut self, old: Path) {
        if old.len() < 2 || self.cursor.path.starts_with(&old) {
            return;
        }
        let Some(row) = self.formula.row_at(&old) else { return };
        if !row.is_empty() {
            return;
        }
        let parent = &old[..old.len() - 1];
        let step = old[old.len() - 1];
        let Some(Node::Script { sub, sup }) = self.formula.row_at_mut(parent).and_then(|r| r.get_mut(step.node)) else {
            return;
        };
        let was_sub = step.cell == 0 && sub.is_some();
        if was_sub {
            *sub = None;
        } else {
            *sup = None;
        }
        let gone = sub.is_none() && sup.is_none();
        if gone {
            self.formula.row_at_mut(parent).expect("checked").remove(step.node);
            if self.cursor.path == parent {
                if self.cursor.pos > step.node {
                    self.cursor.pos -= 1;
                }
                if let Some(a) = &mut self.anchor {
                    if *a > step.node {
                        *a -= 1;
                    }
                }
            } else if self.cursor.path.starts_with(parent) {
                let s = &mut self.cursor.path[parent.len()];
                if s.node > step.node {
                    s.node -= 1;
                }
            }
        } else if was_sub && self.cursor.path.starts_with(parent) && self.cursor.path.len() > parent.len() {
            // The superscript is now the script's first cell.
            let s = &mut self.cursor.path[parent.len()];
            if s.node == step.node && s.cell == 1 {
                s.cell = 0;
            }
        }
    }

    // ---- deleting ---------------------------------------------------------

    pub fn backspace(&mut self) {
        if let Some(p) = &mut self.pending {
            if p.name.pop().is_none() {
                self.escape();
            }
            return;
        }
        if self.range().is_some() {
            self.checkpoint();
            self.delete_selection();
            return;
        }
        self.anchor = None;
        let pos = self.cursor.pos;
        if pos > 0 {
            let simple = self.in_text() || self.row()[pos - 1].cell_count() == 0;
            if simple {
                self.checkpoint();
                self.row_mut().remove(pos - 1);
                self.cursor.pos -= 1;
            } else {
                // First press selects a structure, the second deletes it.
                self.anchor = Some(pos - 1);
            }
            return;
        }
        if self.cursor.path.len() == 1 {
            // Front of an outer cell: go to the end of the previous cell.
            if let Some(prev) = self.cursor.path[0].cell.checked_sub(1) {
                self.cursor.path[0].cell = prev;
                self.cursor.pos = self.row().len();
            }
            return;
        }
        self.dissolve_at_front();
    }

    /// Backspace at the front of a cell: remove the structure but keep what
    /// it contains.
    fn dissolve_at_front(&mut self) {
        let step = *self.cursor.path.last().expect("len > 1");
        let parent: Path = self.cursor.path[..self.cursor.path.len() - 1].to_vec();
        let empty_cell = self.row().is_empty();
        let owner = self.formula.owner_at(&self.cursor.path).expect("len > 1").clone();
        self.checkpoint();
        match owner {
            Node::Script { .. } => {
                // Step out to just before the script; `left_row` removes it
                // if it was empty.
                let old = std::mem::replace(&mut self.cursor.path, parent);
                self.cursor.pos = step.node;
                if empty_cell {
                    self.left_row(old);
                } else {
                    self.undo.pop();
                }
            }
            Node::Env { ref grid, .. } => {
                if step.cell > 0 {
                    self.undo.pop();
                    self.cursor.path.last_mut().expect("len > 1").cell = step.cell - 1;
                    self.cursor.pos = self.row().len();
                } else if grid.rows.iter().flatten().all(Vec::is_empty) {
                    self.cursor.path = parent;
                    self.row_mut().remove(step.node);
                    self.cursor.pos = step.node;
                } else {
                    self.undo.pop();
                    self.cursor.path = parent;
                    self.cursor.pos = step.node;
                }
            }
            other => {
                // Splice the contents of every cell in place of the node.
                let mut contents = Row::new();
                let mut offset = 0;
                let skip_first = matches!(&other, Node::Cmd { name, .. } if name == "textcolor");
                for c in 0..other.cell_count() {
                    if c == step.cell {
                        offset = contents.len();
                    }
                    if skip_first && c == 0 {
                        continue;
                    }
                    let mut cell = other.cell(c).cloned().unwrap_or_default();
                    if matches!(other, Node::Text { .. }) {
                        cell.retain(|n| *n != Node::Char(' '));
                    }
                    contents.extend(cell);
                }
                self.cursor.path = parent;
                self.row_mut().splice(step.node..=step.node, contents);
                self.cursor.pos = step.node + offset;
            }
        }
    }

    pub fn delete(&mut self) {
        if self.pending.is_some() {
            return;
        }
        if self.range().is_some() {
            self.checkpoint();
            self.delete_selection();
            return;
        }
        self.anchor = None;
        let pos = self.cursor.pos;
        if pos >= self.row().len() {
            return;
        }
        let simple = self.in_text() || self.row()[pos].cell_count() == 0;
        if simple {
            self.checkpoint();
            self.row_mut().remove(pos);
        } else {
            self.anchor = Some(pos);
            self.cursor.pos = pos + 1;
        }
    }

    // ---- clipboard --------------------------------------------------------

    /// LaTeX for the selection.
    pub fn copy(&self) -> Option<String> {
        let (_, s, e) = self.selection()?;
        let slice: Row = self.row()[s..e].to_vec();
        if self.in_text() {
            return Some(slice.iter().filter_map(|n| if let Node::Char(c) = n { Some(*c) } else { None }).collect());
        }
        Some(writer::write_row(&slice))
    }

    pub fn cut(&mut self) -> Option<String> {
        let text = self.copy()?;
        self.checkpoint();
        self.delete_selection();
        Some(text)
    }

    /// Inserts LaTeX (or plain characters, inside text) at the cursor.
    pub fn paste(&mut self, text: &str) {
        self.commit_command();
        if text.is_empty() {
            return;
        }
        self.checkpoint();
        self.delete_selection();
        let nodes: Row = if self.in_text() {
            text.chars().filter(|c| !c.is_control()).map(Node::Char).collect()
        } else {
            let mut f = parser::parse_formula_with(text, &self.macros).value;
            if f.grid.nrows() * f.grid.ncols() == 1 {
                std::mem::take(f.body_mut())
            } else {
                let name = if f.grid.ncols() > 1 { "aligned" } else { "gathered" };
                vec![Node::Env { name: name.into(), arg: None, grid: f.grid }]
            }
        };
        let pos = self.cursor.pos;
        let n = nodes.len();
        self.row_mut().splice(pos..pos, nodes);
        self.cursor.pos = pos + n;
        self.sanitize();
    }

    // ---- grids ------------------------------------------------------------

    /// Finds the nearest enclosing grid: the depth of the path step that
    /// indexes into it (0 for the formula's own grid).
    fn grid_depth(&self) -> usize {
        for depth in (1..self.cursor.path.len()).rev() {
            let step = self.cursor.path[depth];
            let row = self.formula.row_at(&self.cursor.path[..depth]);
            if matches!(row.and_then(|r| r.get(step.node)), Some(Node::Env { .. })) {
                return depth;
            }
        }
        0
    }

    fn grid_mut(&mut self, depth: usize) -> &mut Grid {
        if depth == 0 {
            return &mut self.formula.grid;
        }
        let step = self.cursor.path[depth];
        let path = self.cursor.path[..depth].to_vec();
        match self.formula.row_at_mut(&path).and_then(|r| r.get_mut(step.node)) {
            Some(Node::Env { grid, .. }) => grid,
            _ => unreachable!("grid_depth found an environment here"),
        }
    }

    /// Adds a row below the current one in the enclosing grid. A plain
    /// display formula becomes a two-row `aligned`-style grid.
    pub fn insert_row(&mut self) {
        self.commit_command();
        self.checkpoint();
        self.anchor = None;
        let depth = self.grid_depth();
        if depth == 0 && !self.formula.hull.is_grid() && self.formula.grid.nrows() == 1 && self.formula.grid.ncols() == 1 {
            // Not in any grid: stack the lines in a `gathered` environment.
            let body = std::mem::take(self.formula.body_mut());
            let mut grid = Grid::new(2, 1);
            grid.rows[0][0] = body;
            *self.formula.body_mut() = vec![Node::Env { name: "gathered".into(), arg: None, grid }];
            self.cursor.path = vec![Step { node: 0, cell: 0 }, Step { node: 0, cell: 1 }];
            self.cursor.pos = 0;
            return;
        }
        let cell = self.cursor.path[depth].cell;
        let grid = self.grid_mut(depth);
        let cols = grid.ncols().max(1);
        let r = cell / cols;
        grid.rows.insert(r + 1, vec![Row::new(); cols]);
        grid.skips.insert(r + 1, None);
        self.cursor.path.truncate(depth + 1);
        self.cursor.path[depth].cell = (r + 1) * cols;
        self.cursor.pos = 0;
    }

    pub fn insert_column(&mut self) {
        self.commit_command();
        self.checkpoint();
        self.anchor = None;
        let depth = self.grid_depth();
        let cell = self.cursor.path[depth].cell;
        let grid = self.grid_mut(depth);
        let cols = grid.ncols().max(1);
        let (r, c) = (cell / cols, cell % cols);
        for row in &mut grid.rows {
            row.insert(c + 1, Row::new());
        }
        self.cursor.path.truncate(depth + 1);
        self.cursor.path[depth].cell = r * (cols + 1) + c + 1;
        self.cursor.pos = 0;
    }

    pub fn delete_row(&mut self) {
        self.commit_command();
        let depth = self.grid_depth();
        let cell = self.cursor.path[depth].cell;
        let (rows, cols) = {
            let g = self.grid_mut(depth);
            (g.nrows(), g.ncols().max(1))
        };
        if rows <= 1 {
            return;
        }
        self.checkpoint();
        self.anchor = None;
        let (r, c) = (cell / cols, cell % cols);
        let grid = self.grid_mut(depth);
        grid.rows.remove(r);
        grid.skips.remove(r);
        self.cursor.path.truncate(depth + 1);
        self.cursor.path[depth].cell = r.min(rows - 2) * cols + c;
        self.cursor.pos = 0;
    }

    pub fn delete_column(&mut self) {
        self.commit_command();
        let depth = self.grid_depth();
        let cell = self.cursor.path[depth].cell;
        let cols = self.grid_mut(depth).ncols().max(1);
        if cols <= 1 {
            return;
        }
        self.checkpoint();
        self.anchor = None;
        let (r, c) = (cell / cols, cell % cols);
        for row in &mut self.grid_mut(depth).rows {
            row.remove(c);
        }
        self.cursor.path.truncate(depth + 1);
        self.cursor.path[depth].cell = r * (cols - 1) + c.min(cols - 2);
        self.cursor.pos = 0;
    }
}

/// The cell entered when the cursor moves horizontally onto a node, or
/// `None` if it steps over the node. Scripts are entered with Up/Down only.
fn entry_cell(node: &Node, from_left: bool) -> Option<usize> {
    match node {
        Node::Char(_) | Node::Sym(_) | Node::Raw(_) | Node::Script { .. } => None,
        Node::Group(_) | Node::Delim { .. } | Node::Text { .. } => Some(0),
        Node::Env { .. } => Some(if from_left { 0 } else { node.cell_count() - 1 }),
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
        Node::Env { .. } => true,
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

impl Editor {
    /// Applies a keystroke script, for automation and tests. Plain
    /// characters are typed; `<NAME>` markers stand for keys: `<L> <R> <U>
    /// <D>` arrows, `<SL> <SR>` shift+arrows, `<BS> <DEL> <TAB> <STAB> <ESC>
    /// <HOME> <END> <ENTER>`, and the commands `<ALL> <UNDO> <REDO> <ROW>
    /// <COL>`. An unknown marker is typed literally.
    pub fn apply_keys(&mut self, script: &str) {
        let mut rest = script;
        while !rest.is_empty() {
            if let Some(stripped) = rest.strip_prefix('<') {
                if let Some(end) = stripped.find('>') {
                    let known = match &stripped[..end] {
                        "L" => {
                            self.move_left(false);
                            Some(())
                        },
                        "R" => {
                            self.move_right(false);
                            Some(())
                        },
                        "U" => {
                            self.move_vertical(true);
                            Some(())
                        },
                        "D" => {
                            self.move_vertical(false);
                            Some(())
                        },
                        "SL" => {
                            self.move_left(true);
                            Some(())
                        },
                        "SR" => {
                            self.move_right(true);
                            Some(())
                        },
                        "BS" => {
                            self.backspace();
                            Some(())
                        },
                        "DEL" => {
                            self.delete();
                            Some(())
                        },
                        "TAB" => {
                            self.next_cell(false);
                            Some(())
                        },
                        "STAB" => {
                            self.next_cell(true);
                            Some(())
                        },
                        "ESC" => {
                            self.escape();
                            Some(())
                        },
                        "HOME" => {
                            self.move_home(false);
                            Some(())
                        },
                        "END" => {
                            self.move_end(false);
                            Some(())
                        },
                        "ENTER" => {
                            self.commit_command();
                            Some(())
                        },
                        "ALL" => {
                            self.select_all();
                            Some(())
                        },
                        "UNDO" => {
                            self.undo();
                            Some(())
                        },
                        "REDO" => {
                            self.redo();
                            Some(())
                        },
                        "ROW" => {
                            self.insert_row();
                            Some(())
                        },
                        "COL" => {
                            self.insert_column();
                            Some(())
                        },
                        _ => None,
                    };
                    if known.is_some() {
                        rest = &stripped[end + 1..];
                        continue;
                    }
                }
            }
            let c = rest.chars().next().expect("non-empty");
            self.type_char(c);
            rest = &rest[c.len_utf8()..];
        }
    }
}

/// Operations behind the LyX-style keyboard shortcuts.
impl Editor {
    /// `\sqrt[]{}` with the cursor in the index.
    pub fn insert_root(&mut self) {
        self.pending = None;
        self.checkpoint();
        let body = self.take_selection();
        let pos = self.cursor.pos;
        self.row_mut().insert(pos, Node::Cmd { name: "sqrt".into(), opt: Some(Row::new()), args: vec![body] });
        self.cursor.path.push(Step { node: pos, cell: 0 });
        self.cursor.pos = 0;
    }

    /// Cycles the operator left of the cursor through default, `\limits`
    /// and `\nolimits`. Returns false if there is no operator there.
    pub fn toggle_limits(&mut self) -> bool {
        self.commit_command();
        let pos = self.cursor.pos;
        let row = self.row();
        let modifier = |n: Option<&Node>| match n {
            Some(Node::Sym(s)) if s == "limits" => Some(true),
            Some(Node::Sym(s)) if s == "nolimits" => Some(false),
            _ => None,
        };
        // The operator may be followed by its scripts and a modifier.
        let mut i = pos;
        while i > 0 && (matches!(row[i - 1], Node::Script { .. }) || modifier(row.get(i - 1)).is_some()) {
            i -= 1;
        }
        let is_operator = i > 0
            && match &row[i - 1] {
                Node::Sym(name) => {
                    symbols::lookup(name).is_some_and(|s| s.class == symbols::Class::Op) || symbols::function(name).is_some()
                }
                Node::Cmd { name, .. } => matches!(name.as_str(), "mathop" | "operatorname" | "overbrace" | "underbrace"),
                _ => false,
            };
        if !is_operator {
            return false;
        }
        let current = modifier(row.get(i));
        self.checkpoint();
        self.anchor = None;
        let row = self.row_mut();
        match current {
            None => {
                row.insert(i, Node::sym("limits"));
                if pos >= i {
                    self.cursor.pos += 1;
                }
            }
            Some(true) => row[i] = Node::sym("nolimits"),
            Some(false) => {
                row.remove(i);
                if pos > i {
                    self.cursor.pos -= 1;
                }
            }
        }
        true
    }

    /// Moves over the next or previous node without entering it.
    pub fn step_over(&mut self, forward: bool, extend: bool) {
        self.commit_command();
        if extend {
            self.anchor.get_or_insert(self.cursor.pos);
        } else {
            self.anchor = None;
        }
        let len = self.row().len();
        if forward && self.cursor.pos < len {
            self.cursor.pos += 1;
        } else if !forward && self.cursor.pos > 0 {
            self.cursor.pos -= 1;
        } else if !extend {
            // At the edge of a cell: carry on outside it.
            if forward {
                self.move_right(false);
            } else {
                self.move_left(false);
            }
        }
    }

    /// Deletes the whole node before or after the cursor in one go.
    pub fn delete_node(&mut self, forward: bool) {
        if self.pending.is_some() {
            self.escape();
            return;
        }
        if self.range().is_none() {
            let (pos, len) = (self.cursor.pos, self.row().len());
            if forward && pos < len {
                self.anchor = Some(pos + 1);
            } else if !forward && pos > 0 {
                self.anchor = Some(pos - 1);
            } else {
                return;
            }
        }
        self.checkpoint();
        self.delete_selection();
    }

    /// Deletes from the cursor to the end of the current cell.
    pub fn delete_to_end(&mut self) {
        self.commit_command();
        let (pos, len) = (self.cursor.pos, self.row().len());
        if pos < len {
            self.checkpoint();
            self.row_mut().truncate(pos);
            self.anchor = None;
        }
    }

    /// Duplicates the current row of the enclosing grid below itself.
    pub fn copy_row(&mut self) {
        self.commit_command();
        let depth = self.grid_depth();
        let cell = self.cursor.path[depth].cell;
        self.checkpoint();
        self.anchor = None;
        let grid = self.grid_mut(depth);
        let cols = grid.ncols().max(1);
        let r = cell / cols;
        let copy = grid.rows[r].clone();
        grid.rows.insert(r + 1, copy);
        grid.skips.insert(r + 1, None);
        self.cursor.path.truncate(depth + 1);
        self.cursor.path[depth].cell = (r + 1) * cols + cell % cols;
        self.cursor.pos = 0;
    }

    /// Duplicates the current column of the enclosing grid to its right.
    pub fn copy_column(&mut self) {
        self.commit_command();
        let depth = self.grid_depth();
        let cell = self.cursor.path[depth].cell;
        self.checkpoint();
        self.anchor = None;
        let grid = self.grid_mut(depth);
        let cols = grid.ncols().max(1);
        let (r, c) = (cell / cols, cell % cols);
        for row in &mut grid.rows {
            let copy = row[c].clone();
            row.insert(c + 1, copy);
        }
        self.cursor.path.truncate(depth + 1);
        self.cursor.path[depth].cell = r * (cols + 1) + c + 1;
        self.cursor.pos = 0;
    }

    /// The row the cursor is in and the node that owns it, for drawing
    /// markers around the current cell.
    pub fn depth(&self) -> usize {
        self.cursor.path.len()
    }
}

impl Editor {
    /// True when the cursor is inside a matrix-like grid, or the formula
    /// itself has several rows or columns.
    pub fn in_grid(&self) -> bool {
        self.grid_depth() > 0 || self.formula.grid.nrows() * self.formula.grid.ncols() > 1
    }
}
