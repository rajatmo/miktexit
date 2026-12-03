//! Moving the cursor and selecting.

use super::*;

impl Editor {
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
            if self.cursor.pos == 0 {
                // Already at the start of the cell: as in LyX, on to the
                // first cell of the row, then the first cell of all, then
                // out in front of the structure.
                let depth = self.cursor.path.len() - 1;
                let idx = self.cursor.path[depth].cell;
                let (cols, _) = self.cells_at(depth);
                let old = self.cursor.path.clone();
                if !idx.is_multiple_of(cols) {
                    self.cursor.path[depth].cell = idx - idx % cols;
                } else if idx != 0 {
                    self.cursor.path[depth].cell = 0;
                } else if let Some(step) = (depth > 0).then(|| self.cursor.path.pop()).flatten() {
                    self.cursor.pos = step.node;
                    self.left_row(old);
                    return;
                }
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
            if self.cursor.pos == self.row().len() {
                // The mirror image of Home.
                let depth = self.cursor.path.len() - 1;
                let idx = self.cursor.path[depth].cell;
                let (cols, cells) = self.cells_at(depth);
                let old = self.cursor.path.clone();
                if !(idx + 1).is_multiple_of(cols) {
                    self.cursor.path[depth].cell = idx + cols - 1 - idx % cols;
                } else if idx + 1 < cells {
                    self.cursor.path[depth].cell = cells - 1;
                } else if let Some(step) = (depth > 0).then(|| self.cursor.path.pop()).flatten() {
                    self.cursor.pos = step.node + 1;
                    self.left_row(old);
                    return;
                }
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
    pub(super) fn left_row(&mut self, old: Path) {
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
}
