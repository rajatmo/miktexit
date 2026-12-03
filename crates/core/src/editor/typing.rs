//! Typing characters: scripts, primes, spaces and the start of a command.

use super::*;

impl Editor {
    /// Handles one typed character.
    pub fn type_char(&mut self, c: char) {
        if let Some(p) = &mut self.pending {
            if c.is_ascii_alphabetic() {
                p.name.push(c);
                return;
            }
            if p.name.is_empty() && (!c.is_whitespace() || c == ' ') {
                // Control symbols: `\,`, `\|`, and `\ `, the space that
                // TeX never drops. Some stand for something else, as in
                // LyX: see `commit_command`.
                p.name.push(c);
                self.commit_command();
                return;
            }
            let depth = self.cursor.path.len();
            // After a size command a brace is the delimiter it applies to.
            let sizing = commands::big(&p.name).is_some();
            self.commit_command();
            if c == ' ' {
                return;
            }
            if c == '{' && !sizing {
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
            // In text, as in LyX: a backslash still starts a command, a
            // second space in a row is dropped, and the two characters
            // TeX would read as math become their text forms.
            let pos = self.cursor.pos;
            let node = match c {
                c if c == char::from(92) => {
                    self.checkpoint();
                    self.delete_selection();
                    self.pending = Some(Pending { name: String::new(), selection: Row::new() });
                    return;
                }
                ' ' if pos > 0 && self.row().get(pos - 1) == Some(&Node::Char(' ')) && self.range().is_none() => return,
                '^' => Node::sym("textasciicircum"),
                '~' => Node::sym("textasciitilde"),
                // TeX's text font has other signs in the places of these.
                '<' => Node::sym("textless"),
                '>' => Node::sym("textgreater"),
                '|' => Node::sym("textbar"),
                c => Node::Char(c),
            };
            self.checkpoint();
            self.delete_selection();
            self.insert_node(node);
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
            '~' => self.replace_selection(Node::sym("sim")),
            _ => self.replace_selection(Node::Char(c)),
        }
        self.fuse_big();
    }

    /// Joins a size command and the delimiter typed after it into the one
    /// symbol they are stored as, so `\bigl` then `(` is a single
    /// delimiter, as in LyX.
    pub(super) fn fuse_big(&mut self) {
        let pos = self.cursor.pos;
        if pos < 2 {
            return;
        }
        let row = self.row();
        let Node::Sym(command) = &row[pos - 2] else { return };
        if commands::big(command).is_none() {
            return;
        }
        let delimiter = match &row[pos - 1] {
            Node::Char(c) => c.to_string(),
            Node::Sym(name) => format!("{}{name}", char::from(92)),
            _ => return,
        };
        if !commands::is_delimiter(&delimiter) {
            return;
        }
        let fused = format!("{command}{delimiter}");
        let row = self.row_mut();
        row.remove(pos - 1);
        row[pos - 2] = Node::Sym(fused);
        self.cursor.pos -= 1;
    }

    /// Inserts a TeX group `{...}` holding `body` and puts the cursor at
    /// its end.
    pub(super) fn insert_group(&mut self, body: Row) {
        let pos = self.cursor.pos;
        let n = body.len();
        self.row_mut().insert(pos, Node::Group(body));
        self.anchor = None;
        self.cursor.path.push(Step { node: pos, cell: 0 });
        self.cursor.pos = n;
    }

    pub(super) fn replace_selection(&mut self, node: Node) {
        self.checkpoint();
        self.delete_selection();
        self.insert_node(node);
    }

    pub(super) fn insert_node(&mut self, node: Node) {
        let pos = self.cursor.pos;
        self.row_mut().insert(pos, node);
        self.cursor.pos += 1;
        self.anchor = None;
    }

    pub(super) fn delete_selection(&mut self) -> bool {
        !self.take_selection().is_empty()
    }

    pub(super) fn take_selection(&mut self) -> Row {
        let Some((s, e)) = self.range() else {
            self.anchor = None;
            return Row::new();
        };
        let taken: Row = self.row_mut().drain(s..e).collect();
        self.cursor.pos = s;
        self.anchor = None;
        taken
    }

    pub(super) fn script(&mut self, is_sup: bool) {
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

    pub(super) fn prime(&mut self) {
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

    pub(super) fn space(&mut self) {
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
        }
        // At the top level a space does nothing, as in LyX: spaces are
        // inserted with Ctrl+Space and widened by pressing Space after one.
    }

    /// Leaves the current structure, putting the cursor just after it.
    pub(super) fn exit_right(&mut self) {
        let old = self.cursor.path.clone();
        if let Some(step) = (self.cursor.path.len() > 1).then(|| self.cursor.path.pop()).flatten() {
            self.cursor.pos = step.node + 1;
        }
        self.anchor = None;
        self.left_row(old);
    }
}
