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

    /// Adds an empty row below the cursor's row and goes to it, without
    /// moving anything (LyX's `append-row`). Outside any grid this is a
    /// line break.
    pub fn append_row(&mut self) {
        let depth = self.grid_depth();
        let single = depth == 0
            && !self.formula.hull.is_grid()
            && self.formula.grid.nrows() == 1
            && self.formula.grid.ncols() == 1;
        if single {
            return self.insert_row();
        }
        self.commit_command();
        self.checkpoint();
        self.anchor = None;
        let cell = self.cursor.path[depth].cell;
        let grid = self.grid_mut(depth);
        let cols = grid.ncols().max(1);
        let r = cell / cols;
        grid.rows.insert(r + 1, vec![Row::new(); cols]);
        grid.skips.insert(r + 1, None);
        self.cursor.path.truncate(depth + 1);
        self.cursor.path[depth].cell = (r + 1) * cols + cell % cols;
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

/// True for a node TeX treats as a relation, such as `=` or `\le`.
fn is_relation(node: &Node) -> bool {
    match node {
        Node::Char(c) => symbols::char_class(*c) == symbols::Class::Rel,
        Node::Sym(name) => symbols::lookup(name).is_some_and(|s| s.class == symbols::Class::Rel),
        _ => false,
    }
}

/// A change to the lines or alignment of a grid, as LyX's
/// `tabular-feature` offers inside math.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridFeature {
    /// Add (`true`) or remove a vertical line left of the cursor's column.
    VlineLeft(bool),
    /// The same, right of the column.
    VlineRight(bool),
    /// Add or remove a horizontal line above the cursor's row.
    HlineAbove(bool),
    /// The same, below the row.
    HlineBelow(bool),
    /// Align the cursor's column: `'l'`, `'c'` or `'r'`.
    Align(char),
    /// Which row sits on the line: `'t'`, `'c'` (the middle) or `'b'`.
    Valign(char),
}

/// The argument of an `array`: its position and column specification.
struct ArraySpec {
    valign: Option<char>,
    /// For each column: the lines before it and its alignment.
    columns: Vec<(u8, char)>,
    /// Lines after the last column.
    end: u8,
}

impl ArraySpec {
    /// Reads `[t]{c|cc}`. `None` if the specification uses more than
    /// `l`, `c`, `r` and `|`, which is not edited here.
    fn parse(arg: &str, ncols: usize) -> Option<ArraySpec> {
        let open = arg.rfind('{')?;
        let valign = arg[..open].trim().strip_prefix('[').and_then(|p| p.chars().next()).filter(|c| matches!(c, 't' | 'b'));
        let mut columns = Vec::new();
        let mut bars = 0u8;
        for c in arg[open + 1..].trim_end_matches('}').chars() {
            match c {
                '|' => bars = bars.saturating_add(1),
                'l' | 'c' | 'r' => {
                    columns.push((bars, c));
                    bars = 0;
                }
                c if c.is_whitespace() => {}
                _ => return None,
            }
        }
        // The grid decides how many columns there are.
        columns.resize(ncols.max(1), (0, 'c'));
        Some(ArraySpec { valign, columns, end: bars })
    }

    fn write(&self) -> String {
        let mut out = String::new();
        if let Some(v) = self.valign {
            out.push_str(&format!("[{v}]"));
        }
        out.push('{');
        for (bars, align) in &self.columns {
            out.push_str(&"|".repeat(*bars as usize));
            out.push(*align);
        }
        out.push_str(&"|".repeat(self.end as usize));
        out.push('}');
        out
    }
}

fn is_hline(node: &Node) -> bool {
    matches!(node, Node::Sym(name) if name == "hline")
}

impl Editor {
    /// The environment the cursor's grid belongs to, with the depth of
    /// the path step that indexes its cells.
    fn grid_env(&mut self) -> Option<(usize, &mut String, &mut Option<String>, &mut Grid)> {
        let depth = self.grid_depth();
        if depth == 0 {
            return None;
        }
        let step = self.cursor.path[depth];
        let path = self.cursor.path[..depth].to_vec();
        match self.formula.row_at_mut(&path).and_then(|r| r.get_mut(step.node)) {
            Some(Node::Env { name, arg, grid }) => Some((depth, name, arg, grid)),
            _ => None,
        }
    }

    /// Changes the lines or alignment of the grid the cursor is in. On
    /// failure nothing changes and the reason is returned.
    pub fn grid_feature(&mut self, feature: GridFeature) -> Result<(), &'static str> {
        self.commit_command();
        let cursor_depth = self.cursor.path.len() - 1;
        let Some((depth, name, cols)) = self.grid_env().map(|(depth, name, _, grid)| (depth, name.clone(), grid.ncols().max(1)))
        else {
            return Err("Lines and alignment belong to a matrix or array");
        };
        let cell = self.cursor.path[depth].cell;
        let (r, c) = (cell / cols, cell % cols);
        let before = self.formula.clone();

        // What the cursor's own position moves by, when a line is added
        // to or taken from the cell it is in.
        let mut shift = 0isize;
        let outcome = (|| {
            let (_, _, arg, grid) = self.grid_env().expect("found above");
            match feature {
                GridFeature::HlineAbove(add) | GridFeature::HlineBelow(add) => {
                    if matches!(name.as_str(), "cases" | "substack" | "subarray") {
                        return Err("This kind of grid takes no lines");
                    }
                    let below = matches!(feature, GridFeature::HlineBelow(_));
                    let row = r + usize::from(below);
                    if row == grid.rows.len() {
                        if !add {
                            return Err("There is no line there");
                        }
                        // A line under the last row is a row of its own
                        // that holds nothing else.
                        grid.rows.push(vec![Row::new(); cols]);
                        grid.skips.push(None);
                    }
                    let first = &mut grid.rows[row][0];
                    if add {
                        first.insert(0, Node::sym("hline"));
                    } else if first.first().is_some_and(is_hline) {
                        first.remove(0);
                        // A row that only carried the line goes with it.
                        if row + 1 == grid.rows.len() && row > r && grid.rows[row].iter().all(Vec::is_empty) {
                            grid.rows.pop();
                            grid.skips.pop();
                        }
                    } else {
                        return Err("There is no line there");
                    }
                    if row == r && c == 0 {
                        shift = if add { 1 } else { -1 };
                    }
                    Ok(())
                }
                _ => {
                    if name != "array" {
                        return Err("Only an array has vertical lines and column alignment");
                    }
                    let text = arg.clone().unwrap_or_default();
                    let mut spec = ArraySpec::parse(&text, cols).ok_or("This array's columns are too involved to edit here")?;
                    let bars = |n: &mut u8, add: bool| {
                        if add {
                            *n = (*n + 1).min(2);
                            Ok(())
                        } else if *n > 0 {
                            *n -= 1;
                            Ok(())
                        } else {
                            Err("There is no line there")
                        }
                    };
                    match feature {
                        GridFeature::VlineLeft(add) => bars(&mut spec.columns[c].0, add)?,
                        GridFeature::VlineRight(add) if c + 1 < cols => bars(&mut spec.columns[c + 1].0, add)?,
                        GridFeature::VlineRight(add) => bars(&mut spec.end, add)?,
                        GridFeature::Align(a) if matches!(a, 'l' | 'c' | 'r') => spec.columns[c].1 = a,
                        GridFeature::Valign(v) => spec.valign = matches!(v, 't' | 'b').then_some(v),
                        _ => return Err("Not an alignment"),
                    }
                    *arg = Some(spec.write());
                    Ok(())
                }
            }
        })();
        outcome?;
        if self.formula == before {
            return Ok(());
        }
        // Keep the change undoable: the snapshot is of the state before.
        let after = std::mem::replace(&mut self.formula, before);
        self.checkpoint();
        self.formula = after;
        if cursor_depth == depth {
            self.cursor.pos = self.cursor.pos.saturating_add_signed(shift).min(self.row().len());
        }
        self.anchor = None;
        Ok(())
    }

    /// Delete at the end of a cell of a grid, as in LyX. If the cells from
    /// this one to the same place in the next row are empty, the two rows
    /// become one. Otherwise the next cell is joined onto this one, or
    /// from the last column the whole next row. Returns false if the
    /// cursor is not at the end of a grid cell or nothing can be joined.
    pub(super) fn delete_at_cell_end(&mut self) -> bool {
        let depth = self.cursor.path.len() - 1;
        let in_grid = if depth == 0 {
            self.formula.hull.is_grid() || self.formula.grid.nrows() * self.formula.grid.ncols() > 1
        } else {
            matches!(self.formula.owner_at(&self.cursor.path), Some(Node::Env { .. }))
        };
        if !in_grid || self.cursor.pos != self.row().len() {
            return false;
        }
        let idx = self.cursor.path[depth].cell;
        let (rows, cols) = {
            let g = self.grid_mut(depth);
            (g.nrows(), g.ncols().max(1))
        };
        let (r, c) = (idx / cols, idx % cols);
        let empty_run = rows > 1 && idx + cols <= rows * cols && {
            let g = self.grid_mut(depth);
            (idx..idx + cols).all(|i| g.rows[i / cols][i % cols].is_empty())
        };
        if empty_run {
            self.checkpoint();
            let g = self.grid_mut(depth);
            if r + 1 < rows {
                // What stands left of the cursor in this row moves down.
                let (upper, lower) = g.rows.split_at_mut(r + 1);
                for k in 0..c {
                    std::mem::swap(&mut upper[r][k], &mut lower[0][k]);
                }
            }
            g.rows.remove(r);
            g.skips.remove(r);
            self.cursor.path[depth].cell = idx.min((rows - 1) * cols - 1);
            self.cursor.pos = self.cursor.pos.min(self.row().len());
            return true;
        }
        if c + 1 == cols && r + 1 == rows {
            return false;
        }
        self.checkpoint();
        let g = self.grid_mut(depth);
        if c + 1 == cols {
            // From the last column the whole next row is taken up.
            let next = g.rows.remove(r + 1);
            g.skips.remove(r + 1);
            g.rows[r][c].extend(next.into_iter().flatten());
        } else {
            let next = g.rows[r].remove(c + 1);
            g.rows[r][c].extend(next);
            g.rows[r].push(Row::new());
        }
        self.sanitize();
        true
    }

    /// How many columns the structure at `depth` of the cursor's path has
    /// (one, unless it is a grid) and how many cells in all.
    pub(super) fn cells_at(&self, depth: usize) -> (usize, usize) {
        if depth == 0 {
            let g = &self.formula.grid;
            return (g.ncols().max(1), g.nrows() * g.ncols().max(1));
        }
        match self.formula.owner_at(&self.cursor.path[..=depth]) {
            Some(Node::Env { grid, .. }) => (grid.ncols().max(1), grid.nrows() * grid.ncols().max(1)),
            Some(node) => (1, node.cell_count()),
            None => (1, 1),
        }
    }
}
