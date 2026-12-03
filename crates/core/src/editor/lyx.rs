//! Operations bound to LyX shortcuts: roots, limits, stepping over and deleting whole structures.

use super::*;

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

    /// Cycles an operator's limits through default, above and below, and
    /// to the side. Returns false if there is no operator to act on.
    pub fn toggle_limits(&mut self) -> bool {
        self.set_limits(None)
    }

    /// Sets how the scripts of an operator are placed: `Some(Some(true))`
    /// above and below, `Some(Some(false))` to the side, `Some(None)` the
    /// operator's default, and `None` the next of those three. As in LyX
    /// the operator is the one after the cursor, else the one before it,
    /// else the last in the cell.
    pub fn set_limits(&mut self, want: Option<Option<bool>>) -> bool {
        self.commit_command();
        let pos = self.cursor.pos;
        let row = self.row();
        let modifier = |n: Option<&Node>| match n {
            Some(Node::Sym(s)) if s == "limits" => Some(true),
            Some(Node::Sym(s)) if s == "nolimits" => Some(false),
            _ => None,
        };
        let is_operator = |n: Option<&Node>| match n {
            Some(Node::Sym(name)) => {
                symbols::lookup(name).is_some_and(|s| s.class == symbols::Class::Op) || symbols::function(name).is_some()
            }
            Some(Node::Cmd { name, .. }) => matches!(name.as_str(), "mathop" | "operatorname" | "overbrace" | "underbrace"),
            _ => false,
        };
        // The place just after an operator, given a place at or after its
        // scripts and modifier.
        let after_operator = |mut i: usize| {
            while i > 0 && (matches!(row[i - 1], Node::Script { .. }) || modifier(row.get(i - 1)).is_some()) {
                i -= 1;
            }
            (i > 0 && is_operator(row.get(i - 1))).then_some(i)
        };
        let found = (is_operator(row.get(pos)).then_some(pos + 1))
            .or_else(|| after_operator(pos))
            .or_else(|| after_operator(row.len()));
        let Some(i) = found else { return false };
        let current = modifier(row.get(i));
        let target = match want {
            Some(t) => t,
            None => match current {
                None => Some(true),
                Some(true) => Some(false),
                Some(false) => None,
            },
        };
        if target == current {
            return true;
        }
        self.checkpoint();
        self.anchor = None;
        let name = |above: bool| Node::sym(if above { "limits" } else { "nolimits" });
        let row = self.row_mut();
        match (current, target) {
            (None, Some(above)) => {
                row.insert(i, name(above));
                if pos > i {
                    self.cursor.pos += 1;
                }
            }
            (Some(_), Some(above)) => row[i] = name(above),
            (Some(_), None) => {
                row.remove(i);
                if pos > i {
                    self.cursor.pos -= 1;
                }
            }
            (None, None) => {}
        }
        true
    }

    /// Switches equation numbers on or off: `\[...\]` becomes `equation`
    /// and back, and `align*` becomes `align` and back. An inline formula
    /// has no number. Returns false if nothing changed.
    pub fn toggle_numbering(&mut self) -> bool {
        self.commit_command();
        let hull = match &self.formula.hull {
            Hull::Inline => return false,
            Hull::Display => Hull::Env("equation".into()),
            Hull::Env(name) if name == "equation" => Hull::Display,
            Hull::Env(name) => match name.strip_suffix('*') {
                Some(numbered) => Hull::Env(numbered.into()),
                None => Hull::Env(format!("{name}*")),
            },
        };
        self.checkpoint();
        self.formula.hull = hull;
        true
    }

    /// True if the formula's lines are numbered.
    pub fn is_numbered(&self) -> bool {
        matches!(&self.formula.hull, Hull::Env(name) if !name.ends_with('*'))
    }

    /// Swaps the row the cursor is in with the one below it.
    pub fn swap_row(&mut self) {
        self.commit_command();
        let depth = self.grid_depth();
        let cell = self.cursor.path[depth].cell;
        let cols = self.grid_mut(depth).ncols().max(1);
        let r = cell / cols;
        if r + 1 >= self.grid_mut(depth).nrows() {
            return;
        }
        self.checkpoint();
        self.grid_mut(depth).rows.swap(r, r + 1);
        self.cursor.path.truncate(depth + 1);
        self.cursor.path[depth].cell = cell + cols;
        self.cursor.pos = 0;
        self.anchor = None;
    }

    /// Swaps the column the cursor is in with the one to its right.
    pub fn swap_column(&mut self) {
        self.commit_command();
        let depth = self.grid_depth();
        let cell = self.cursor.path[depth].cell;
        let cols = self.grid_mut(depth).ncols().max(1);
        let c = cell % cols;
        if c + 1 >= cols {
            return;
        }
        self.checkpoint();
        for row in &mut self.grid_mut(depth).rows {
            row.swap(c, c + 1);
        }
        self.cursor.path.truncate(depth + 1);
        self.cursor.path[depth].cell = cell + 1;
        self.cursor.pos = 0;
        self.anchor = None;
    }

    /// Moves by a word, as LyX's Ctrl+Left and Ctrl+Right do in math: over
    /// a run of things of one kind (letters and digits, say) together with
    /// the run of operators, relations or punctuation next to it. Nothing
    /// is entered. At the edge of a cell the cursor leaves it.
    pub fn step_over(&mut self, forward: bool, extend: bool) {
        self.commit_command();
        if extend {
            self.anchor.get_or_insert(self.cursor.pos);
        } else {
            self.anchor = None;
        }
        let class = |node: &Node| match node {
            Node::Char(c) => symbols::char_class(*c),
            Node::Sym(name) => symbols::lookup(name).map_or(symbols::Class::Ord, |s| s.class),
            Node::Delim { .. } => symbols::Class::Inner,
            _ => symbols::Class::Ord,
        };
        let joining = |c: symbols::Class| matches!(c, symbols::Class::Bin | symbols::Class::Rel | symbols::Class::Punct);
        let row = self.row();
        let len = row.len();
        let mut pos = self.cursor.pos;
        if forward && pos < len {
            let run = |mut pos: usize| {
                let kind = class(&row[pos]);
                while pos < len && class(&row[pos]) == kind {
                    pos += 1;
                }
                pos
            };
            pos = run(pos);
            if pos < len && joining(class(&row[pos])) {
                pos = run(pos);
            }
            self.cursor.pos = pos;
        } else if !forward && pos > 0 {
            let run = |mut pos: usize| {
                let kind = class(&row[pos - 1]);
                while pos > 0 && class(&row[pos - 1]) == kind {
                    pos -= 1;
                }
                pos
            };
            if joining(class(&row[pos - 1])) {
                pos = run(pos);
            }
            if pos > 0 {
                pos = run(pos);
            }
            self.cursor.pos = pos;
        } else if !extend {
            // At the edge of a cell: carry on outside it.
            if forward {
                self.move_right(false);
            } else {
                self.move_left(false);
            }
        }
    }

    /// Goes to the start (`false`) or end of the structure the cursor is
    /// in: its first cell or its last (LyX's `inset-begin`, `inset-end`).
    pub fn move_to_structure_edge(&mut self, end: bool, extend: bool) {
        self.commit_command();
        let depth = self.cursor.path.len() - 1;
        let (_, cells) = self.cells_at(depth);
        let target = if end { cells.saturating_sub(1) } else { 0 };
        if self.cursor.path[depth].cell != target {
            // A selection cannot span cells.
            self.anchor = None;
            let old = self.cursor.path.clone();
            self.cursor.path[depth].cell = target;
            self.left_row(old);
        } else if extend {
            self.anchor.get_or_insert(self.cursor.pos);
        } else {
            self.anchor = None;
        }
        self.cursor.pos = if end { self.row().len() } else { 0 };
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
