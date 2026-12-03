//! Backspace and Delete.

use super::*;

impl Editor {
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
    pub(super) fn dissolve_at_front(&mut self) {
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
            // At the end of a cell, as in LyX: in a grid the next cell or
            // row is joined on; an empty structure of one cell goes.
            if self.delete_at_cell_end() || self.cursor.path.len() < 2 || !self.row().is_empty() {
                return;
            }
            if self.formula.owner_at(&self.cursor.path).is_some_and(|n| n.cell_count() == 1) {
                self.checkpoint();
                let step = self.cursor.path.pop().expect("nested");
                self.row_mut().remove(step.node);
                self.cursor.pos = step.node;
                self.sanitize();
            }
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
}
