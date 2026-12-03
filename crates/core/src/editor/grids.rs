//! Rows and columns of matrices and alignments.

use super::*;

impl Editor {
    /// Finds the nearest enclosing grid: the depth of the path step that
    /// indexes into it (0 for the formula's own grid).
    pub(super) fn grid_depth(&self) -> usize {
        for depth in (1..self.cursor.path.len()).rev() {
            let step = self.cursor.path[depth];
            let row = self.formula.row_at(&self.cursor.path[..depth]);
            if matches!(row.and_then(|r| r.get(step.node)), Some(Node::Env { .. })) {
                return depth;
            }
        }
        0
    }

    pub(super) fn grid_mut(&mut self, depth: usize) -> &mut Grid {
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

    /// Breaks the line at the cursor, as LyX does. In a grid a row is
    /// added below; what stands right of the cursor in its cell, and the
    /// cells to the right of it, move down to the new row. A formula of
    /// one line first becomes an `align`, split at its first relation.
    pub fn insert_row(&mut self) {
        self.commit_command();
        self.checkpoint();
        self.anchor = None;
        let depth = self.grid_depth();
        let single = depth == 0
            && !self.formula.hull.is_grid()
            && self.formula.grid.nrows() == 1
            && self.formula.grid.ncols() == 1;
        // A cursor inside a structure breaks the line before that structure.
        if self.cursor.path.len() > depth + 1 {
            self.cursor.pos = self.cursor.path[depth + 1].node;
            self.cursor.path.truncate(depth + 1);
        }
        if single {
            let numbered = self.is_numbered();
            let body = std::mem::take(self.formula.body_mut());
            let split = body.iter().position(is_relation).unwrap_or(body.len());
            let right = body[split..].to_vec();
            let left = body[..split].to_vec();
            self.formula.hull = Hull::Env(if numbered { "align" } else { "align*" }.into());
            self.formula.arg = None;
            self.formula.grid = Grid { rows: vec![vec![left, right]], skips: vec![None] };
            if self.cursor.pos > split {
                self.cursor.path[0].cell = 1;
                self.cursor.pos -= split;
            }
        }
        let cell = self.cursor.path[depth].cell;
        let pos = self.cursor.pos;
        let grid = self.grid_mut(depth);
        let cols = grid.ncols().max(1);
        let (r, c) = (cell / cols, cell % cols);
        let mut below = vec![Row::new(); cols];
        for (k, slot) in below.iter_mut().enumerate().skip(c + 1) {
            *slot = std::mem::take(&mut grid.rows[r][k]);
        }
        let here = &mut grid.rows[r][c];
        below[c] = here.split_off(pos.min(here.len()));
        grid.rows.insert(r + 1, below);
        grid.skips.insert(r + 1, None);
        self.cursor.path[depth].cell = (r + 1) * cols + c;
        self.cursor.pos = 0;
        self.sanitize();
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

/// True for a node TeX treats as a relation, such as `=` or `\le`.
fn is_relation(node: &Node) -> bool {
    match node {
        Node::Char(c) => symbols::char_class(*c) == symbols::Class::Rel,
        Node::Sym(name) => symbols::lookup(name).is_some_and(|s| s.class == symbols::Class::Rel),
        _ => false,
    }
}
