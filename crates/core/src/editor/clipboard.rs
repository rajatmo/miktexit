//! Copy, cut and paste.

use super::*;

impl Editor {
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
}
