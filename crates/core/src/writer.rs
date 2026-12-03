//! LaTeX writer.
//!
//! Output is normalised rather than byte-identical to the input: arguments
//! and scripts are always braced, and a space follows a control word only
//! when the next character is a letter. Writing a parsed formula and parsing
//! it again yields the same tree.

use crate::model::{Formula, Grid, Hull, Node, Row};

/// Writes a complete formula including its outer delimiters.
pub fn write_formula(f: &Formula) -> String {
    let mut w = Writer::default();
    match &f.hull {
        Hull::Inline => {
            w.raw("$");
            w.grid(&f.grid, false);
            w.raw("$");
        }
        Hull::Display => {
            w.raw("\\[\n");
            w.grid(&f.grid, true);
            w.raw("\n\\]");
        }
        Hull::Env(name) => {
            w.raw(&format!("\\begin{{{name}}}"));
            if let Some(a) = &f.arg {
                w.raw(&format!("{{{a}}}"));
            }
            w.raw("\n");
            w.grid(&f.grid, true);
            w.raw(&format!("\n\\end{{{name}}}"));
        }
    }
    w.out
}

/// Writes the contents of a formula without outer delimiters.
pub fn write_body(f: &Formula) -> String {
    let mut w = Writer::default();
    w.grid(&f.grid, true);
    w.out
}

/// Writes a row of math.
pub fn write_row(row: &Row) -> String {
    let mut w = Writer::default();
    w.row(row);
    w.out
}

#[derive(Default)]
struct Writer {
    out: String,
    /// The last thing written was a control word, so a letter must not
    /// follow it directly.
    pending_space: bool,
}

impl Writer {
    /// Writes text that never needs a separating space before it.
    fn raw(&mut self, s: &str) {
        if let Some(c) = s.chars().next() {
            if self.pending_space && c.is_ascii_alphabetic() {
                self.out.push(' ');
            }
        }
        self.out.push_str(s);
        self.pending_space = false;
    }

    fn control(&mut self, name: &str) {
        self.pending_space = false;
        self.out.push('\\');
        self.out.push_str(name);
        // Only control words (letters) swallow following spaces/letters.
        self.pending_space = name.chars().next_back().is_some_and(|c| c.is_ascii_alphabetic());
    }

    fn braced(&mut self, row: &Row) {
        self.raw("{");
        self.row(row);
        self.raw("}");
    }

    fn row(&mut self, row: &Row) {
        for (i, node) in row.iter().enumerate() {
            self.node(node, row.get(i + 1));
        }
    }

    fn node(&mut self, node: &Node, next: Option<&Node>) {
        match node {
            Node::Char(c) => {
                let mut buf = [0u8; 4];
                self.raw(c.encode_utf8(&mut buf));
            }
            Node::Sym(name) => {
                self.control(name);
                // `\\` followed by `[` would be read as a row skip, and an
                // unknown command must not swallow a bracket as an option.
                if name == "\\" && matches!(next, Some(Node::Char('['))) {
                    self.raw("{}");
                }
            }
            Node::Group(r) => self.braced(r),
            Node::Cmd { name, opt, args } => {
                self.control(name);
                if let Some(o) = opt {
                    self.raw("[");
                    self.row(o);
                    self.raw("]");
                }
                for a in args {
                    self.braced(a);
                }
            }
            Node::Macro { name, seps, args } => {
                self.control(name);
                for i in 0..=args.len() {
                    let sep = seps.get(i).map_or("", String::as_str);
                    if !sep.is_empty() {
                        self.raw(sep);
                        self.pending_space = ends_with_control_word(sep);
                    }
                    let Some(arg) = args.get(i) else { break };
                    // An argument ends at the text that follows it. Braces
                    // are needed when nothing follows, and when the argument
                    // itself holds that text: TeX takes them off again.
                    let next = seps.get(i + 1).map_or("", String::as_str);
                    let inner = write_row(arg);
                    if next.is_empty() || inner.contains(next) {
                        self.braced(arg);
                    } else {
                        self.row(arg);
                    }
                }
            }
            Node::Script { sub, sup } => {
                if let Some(s) = sub {
                    self.raw("_");
                    self.braced(s);
                }
                if let Some(s) = sup {
                    self.raw("^");
                    self.braced(s);
                }
            }
            Node::Delim { left, right, body } => {
                self.control("left");
                self.delimiter(left);
                self.row(body);
                self.control("right");
                self.delimiter(right);
            }
            Node::Text { name, body } => {
                self.control(name);
                self.raw("{");
                // Text is written verbatim: no math spacing rules apply.
                for n in body {
                    match n {
                        Node::Char(c) => self.out.push(*c),
                        // A command that stands for a character: the
                        // empty group keeps the next letter apart from it.
                        Node::Sym(name) => {
                            self.control(name);
                            self.pending_space = false;
                            self.out.push_str("{}");
                        }
                        other => {
                            self.node(other, None);
                            self.pending_space = false;
                        }
                    }
                }
                self.pending_space = false;
                self.raw("}");
            }
            Node::Env { name, grid, .. } if name == "substack" => {
                self.control("substack");
                self.raw("{");
                self.grid(grid, false);
                self.raw("}");
            }
            Node::Env { name, arg, grid } => {
                self.control("begin");
                self.raw(&format!("{{{name}}}"));
                if let Some(a) = arg {
                    self.out.push_str(a);
                }
                self.grid(grid, false);
                self.control("end");
                self.raw(&format!("{{{name}}}"));
            }
            Node::Raw(s) => {
                self.raw(s);
                // Raw source may end in a control word.
                self.pending_space = ends_with_control_word(s);
            }
        }
    }

    fn delimiter(&mut self, d: &str) {
        match d.strip_prefix('\\') {
            Some(name) => self.control(name),
            None => {
                // `\left(`: no space needed, the delimiter is not a letter.
                self.pending_space = false;
                self.out.push_str(d);
            }
        }
    }

    fn grid(&mut self, grid: &Grid, multiline: bool) {
        let last_row = grid.rows.len().saturating_sub(1);
        for (r, cells) in grid.rows.iter().enumerate() {
            for (c, cell) in cells.iter().enumerate() {
                if c > 0 {
                    self.raw(" & ");
                }
                // A cell starting with `[` right after `\\` needs a guard.
                if r > 0 && c == 0 && matches!(cell.first(), Some(Node::Char('['))) {
                    self.raw("{}");
                }
                self.row(cell);
            }
            if r < last_row {
                self.pending_space = false;
                self.out.push_str("\\\\");
                if let Some(Some(skip)) = grid.skips.get(r) {
                    self.out.push_str(&format!("[{skip}]"));
                }
                self.out.push_str(if multiline { "\n" } else { " " });
            }
        }
    }
}

fn ends_with_control_word(s: &str) -> bool {
    let trimmed = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    trimmed.len() < s.len() && trimmed.ends_with('\\')
}
