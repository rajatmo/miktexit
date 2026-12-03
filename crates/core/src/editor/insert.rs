//! Inserting commands, symbols, delimiters and matrices by name, and completing names.

use super::*;

impl Editor {
    /// Finishes the command being typed after a backslash.
    pub fn commit_command(&mut self) {
        let Some(p) = self.pending.take() else { return };
        if p.name.is_empty() {
            self.restore(p.selection);
            return;
        }
        // A command typed inside text is math: it goes into an
        // `ensuremath`, and unless it has cells to fill in the cursor
        // comes back out to the text.
        let math_in_text = self.in_text() && !commands::TEXT_SYMBOLS.contains(&p.name.as_str());
        if math_in_text {
            let pos = self.cursor.pos;
            self.row_mut().insert(pos, Node::cmd("ensuremath", vec![Row::new()]));
            self.cursor.path.push(Step { node: pos, cell: 0 });
            self.cursor.pos = 0;
        }
        let depth = self.cursor.path.len();
        self.commit_named(p);
        if math_in_text && self.cursor.path.len() == depth {
            self.exit_right();
        }
    }

    fn commit_named(&mut self, p: Pending) {
        match p.name.as_str() {
            // `\{` is a TeX group around the selection; a brace typed on
            // its own is the visible brace.
            "{" => self.insert_group(p.selection),
            // `\\` typed is a backslash to be seen, not a line break
            // (that is Ctrl+Enter), and `\^` is a circumflex.
            "\\" => self.insert_named("backslash", p.selection),
            "^" => self.insert_named("mathcircumflex", p.selection),
            name => self.insert_named(name, p.selection),
        }
        self.fuse_big();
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

    pub(super) fn restore(&mut self, selection: Row) {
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
        // Asking for text inside text asks for the opposite: math.
        let name = if self.in_text() && commands::is_text_command(name) { "ensuremath" } else { name };
        let selection = if self.in_text() { Row::new() } else { self.take_selection() };
        self.insert_named(name, selection);
        self.fuse_big();
    }

    pub(super) fn insert_named(&mut self, name: &str, selection: Row) {
        let pos = self.cursor.pos;
        // (node, cell to enter, position inside it)
        if let Some((seps, count)) = self.macros.get(name).and_then(|m| Some((m.seps.clone()?, m.args))) {
            // A macro written with text between its arguments.
            let mut args = vec![Row::new(); count];
            if let Some(first) = args.first_mut() {
                *first = selection;
            } else {
                let n = selection.len();
                self.row_mut().splice(pos..pos, selection);
                self.cursor.pos = pos + n;
            }
            let pos = self.cursor.pos;
            let enter = (0..count).find(|&i| args[i].is_empty());
            self.row_mut().insert(pos, Node::Macro { name: name.into(), seps, args });
            self.anchor = None;
            match enter {
                Some(cell) => {
                    self.cursor.path.push(Step { node: pos, cell });
                    self.cursor.pos = 0;
                }
                None => self.cursor.pos = pos + 1,
            }
            return;
        }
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

    /// Puts delimiters of a fixed size around the selection: `size` is
    /// `big`, `Big`, `bigg` or `Bigg`, and a side given as `.` is left out.
    pub fn insert_big_delimiters(&mut self, size: &str, left: &str, right: &str) {
        self.pending = None;
        self.checkpoint();
        let body = self.take_selection();
        let pos = self.cursor.pos;
        let mut nodes = Row::new();
        if left != "." {
            nodes.push(Node::Sym(format!("{size}l{left}")));
        }
        let inside = pos + nodes.len() + body.len();
        nodes.extend(body);
        if right != "." {
            nodes.push(Node::Sym(format!("{size}r{right}")));
        }
        self.row_mut().splice(pos..pos, nodes);
        self.cursor.pos = inside;
        self.anchor = None;
    }

    /// Inserts an `array` of the given size. `columns` is its column
    /// specification (`l`, `c`, `r` and `|`), completed with centred
    /// columns if it names too few; `valign` is `t` or `b` to align the
    /// array's top or bottom row with the line.
    pub fn insert_array(&mut self, rows: usize, cols: usize, valign: Option<char>, columns: &str) {
        let cols = cols.max(1);
        let mut spec: String = columns.chars().filter(|c| matches!(c, 'l' | 'c' | 'r' | '|')).collect();
        let named = spec.chars().filter(|c| *c != '|').count();
        spec.extend(std::iter::repeat_n('c', cols.saturating_sub(named)));
        self.insert_matrix("array", rows, cols);
        // `insert_matrix` put the cursor in the first cell of the new array.
        let depth = self.cursor.path.len() - 1;
        let step = self.cursor.path[depth];
        let parent = self.cursor.path[..depth].to_vec();
        if let Some(Node::Env { arg, .. }) = self.formula.row_at_mut(&parent).and_then(|r| r.get_mut(step.node)) {
            let position = valign.filter(|v| matches!(v, 't' | 'b')).map(|v| format!("[{v}]")).unwrap_or_default();
            *arg = Some(format!("{position}{{{spec}}}"));
        }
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
}
