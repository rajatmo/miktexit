//! User-defined macros, read from a LaTeX preamble.
//!
//! The editor needs to know two things about a macro: how many arguments
//! it takes, so `\norm{x}` becomes one structure with a cell to type in,
//! and what it expands to, so it can be drawn. Both come from the
//! definitions in the preamble:
//!
//! | Definition | Read as |
//! | --- | --- |
//! | `\newcommand{\R}{\mathbb{R}}`, `\renewcommand`, `\providecommand`, `\DeclareRobustCommand`, starred or not | a macro with `[n]` arguments and an optional `[default]` for the first |
//! | `\def\half{\frac12}`, `\def\pair#1#2{(#1,#2)}` | a macro; delimited parameters are not understood |
//! | `\DeclareMathOperator{\tr}{tr}`, starred or not | an operator name |
//! | `\DeclarePairedDelimiter{\abs}{\lvert}{\rvert}` | one argument between the delimiters |
//!
//! Everything else in the preamble (`\usepackage`, lengths, colours) is
//! left to LaTeX and ignored here.

use crate::model::Row;
use crate::parser;

/// One user macro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Macro {
    /// Without the backslash.
    pub name: String,
    /// Number of mandatory arguments.
    pub args: usize,
    /// Present when the first parameter is optional: what it stands for
    /// when it is left out.
    pub default: Option<Row>,
    /// What the macro expands to. A parameter `#n` is a
    /// [`Node::Raw`](crate::model::Node::Raw) holding `#n`.
    pub body: Row,
}

/// What a parameter of a macro refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Param {
    /// The optional argument.
    Optional,
    /// The mandatory argument with this index (from 0).
    Arg(usize),
}

impl Macro {
    /// What `#number` (from 1) refers to.
    pub fn param(&self, number: usize) -> Option<Param> {
        let first = usize::from(self.default.is_some());
        match number {
            0 => None,
            1 if first == 1 => Some(Param::Optional),
            n if n - 1 - first < self.args => Some(Param::Arg(n - 1 - first)),
            _ => None,
        }
    }

    /// True if the macro is written with arguments after its name.
    pub fn takes_arguments(&self) -> bool {
        self.args > 0 || self.default.is_some()
    }
}

/// The parameter number of a `#n` node's text.
pub fn param_number(raw: &str) -> Option<usize> {
    let digit = raw.strip_prefix('#')?;
    (digit.len() == 1).then(|| digit.parse().ok()).flatten().filter(|n| *n >= 1)
}

/// The macros of one preamble.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Macros {
    list: Vec<Macro>,
}

impl Macros {
    /// No macros at all.
    pub const fn none() -> Macros {
        Macros { list: Vec::new() }
    }

    /// Reads the definitions in a preamble. Never fails: what cannot be
    /// understood is skipped.
    pub fn parse(preamble: &str) -> Macros {
        let found = Scanner::new(preamble).definitions();
        // First the names and argument counts, so that bodies can use
        // macros defined further down, as LaTeX allows.
        let mut signatures = Macros::none();
        for d in &found {
            signatures.set(Macro { name: d.name.clone(), args: d.args, default: d.default.as_ref().map(|_| Row::new()), body: Row::new() });
        }
        let mut macros = Macros::none();
        for d in found {
            macros.set(Macro {
                default: d.default.map(|text| parser::parse_macro_body(&text, &signatures)),
                body: parser::parse_macro_body(&d.body, &signatures),
                name: d.name,
                args: d.args,
            });
        }
        macros
    }

    /// Adds a macro; a later definition replaces an earlier one.
    fn set(&mut self, m: Macro) {
        match self.list.iter_mut().find(|old| old.name == m.name) {
            Some(old) => *old = m,
            None => self.list.push(m),
        }
    }

    pub fn get(&self, name: &str) -> Option<&Macro> {
        self.list.iter().find(|m| m.name == name)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Macro> {
        self.list.iter()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

/// A definition as found in the preamble, before its body is parsed.
struct Definition {
    name: String,
    args: usize,
    default: Option<String>,
    body: String,
}

struct Scanner {
    src: Vec<char>,
    pos: usize,
}

impl Scanner {
    fn new(src: &str) -> Scanner {
        Scanner { src: src.chars().collect(), pos: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.src.get(self.pos).copied()
    }

    fn definitions(&mut self) -> Vec<Definition> {
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            match c {
                '%' => self.skip_comment(),
                '\\' => {
                    let start = self.pos;
                    let name = self.control();
                    let found = match name.as_str() {
                        "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand" => self.newcommand(),
                        "def" | "gdef" => self.def(),
                        "DeclareMathOperator" => self.operator(),
                        "DeclarePairedDelimiter" => self.paired(),
                        _ => None,
                    };
                    match found {
                        Some(d) => out.push(d),
                        // Not a definition we understand: carry on after
                        // the command name, not after whatever was tried.
                        None => self.pos = self.pos.max(start + 1 + name.chars().count()),
                    }
                }
                _ => self.pos += 1,
            }
        }
        out
    }

    fn skip_comment(&mut self) {
        while let Some(c) = self.peek() {
            self.pos += 1;
            if c == '\n' {
                break;
            }
        }
    }

    fn skip_space(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.pos += 1;
            } else if c == '%' {
                self.skip_comment();
            } else {
                break;
            }
        }
    }

    /// Reads a control sequence name; the position must be at a backslash.
    fn control(&mut self) -> String {
        self.pos += 1;
        let mut name = String::new();
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() => {
                while let Some(c) = self.peek().filter(|c| c.is_ascii_alphabetic() || *c == '@') {
                    name.push(c);
                    self.pos += 1;
                }
            }
            Some(c) => {
                name.push(c);
                self.pos += 1;
            }
            None => {}
        }
        name
    }

    fn star(&mut self) -> bool {
        if self.peek() == Some('*') {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    /// `{\name}` or `\name`: the macro being defined. Only names made of
    /// letters can be typed in the editor, so others are refused.
    fn defined_name(&mut self) -> Option<String> {
        self.skip_space();
        let braced = self.peek() == Some('{');
        if braced {
            self.pos += 1;
            self.skip_space();
        }
        if self.peek() != Some('\\') {
            return None;
        }
        let name = self.control();
        if braced {
            self.skip_space();
            if self.peek() != Some('}') {
                return None;
            }
            self.pos += 1;
        }
        (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic())).then_some(name)
    }

    /// `{...}` with nested braces; returns the contents.
    fn group(&mut self) -> Option<String> {
        self.skip_space();
        if self.peek() != Some('{') {
            return None;
        }
        self.pos += 1;
        let mut depth = 1usize;
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.pos += 1;
            match c {
                '\\' => {
                    out.push(c);
                    if let Some(n) = self.peek() {
                        out.push(n);
                        self.pos += 1;
                    }
                    continue;
                }
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(out);
                    }
                }
                _ => {}
            }
            out.push(c);
        }
        None
    }

    /// `[...]` directly ahead, with nested braces and brackets.
    fn bracket(&mut self) -> Option<String> {
        let save = self.pos;
        self.skip_space();
        if self.peek() != Some('[') {
            self.pos = save;
            return None;
        }
        self.pos += 1;
        let (mut braces, mut brackets) = (0usize, 0usize);
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.pos += 1;
            match c {
                '{' => braces += 1,
                '}' => braces = braces.saturating_sub(1),
                '[' if braces == 0 => brackets += 1,
                ']' if braces == 0 && brackets == 0 => return Some(out),
                ']' if braces == 0 => brackets -= 1,
                _ => {}
            }
            out.push(c);
        }
        self.pos = save;
        None
    }

    fn newcommand(&mut self) -> Option<Definition> {
        self.star();
        let name = self.defined_name()?;
        let count: usize = match self.bracket() {
            Some(n) => n.trim().parse().ok().filter(|n| *n <= 9)?,
            None => 0,
        };
        let default = if count > 0 { self.bracket() } else { None };
        let body = self.group()?;
        let args = count - usize::from(default.is_some());
        Some(Definition { name, args, default, body })
    }

    fn def(&mut self) -> Option<Definition> {
        self.skip_space();
        if self.peek() != Some('\\') {
            return None;
        }
        let name = self.control();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        // Parameters must be `#1#2...` with nothing between them.
        let mut args = 0;
        loop {
            match self.peek()? {
                '{' => break,
                '#' => {
                    let digit = self.src.get(self.pos + 1)?.to_digit(10)? as usize;
                    if digit != args + 1 {
                        return None;
                    }
                    args = digit;
                    self.pos += 2;
                }
                c if c.is_whitespace() => self.pos += 1,
                _ => return None,
            }
        }
        let body = self.group()?;
        Some(Definition { name, args, default: None, body })
    }

    fn operator(&mut self) -> Option<Definition> {
        let limits = self.star();
        let name = self.defined_name()?;
        let text = self.group()?;
        // With a star the scripts go above and below in displays.
        let body = if limits { format!("\\mathop{{\\mathrm{{{text}}}}}") } else { format!("\\operatorname{{{text}}}") };
        Some(Definition { name, args: 0, default: None, body })
    }

    fn paired(&mut self) -> Option<Definition> {
        let name = self.defined_name()?;
        let left = self.group()?;
        let right = self.group()?;
        Some(Definition { name, args: 1, default: None, body: format!("{left} #1{right}") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Node;
    use crate::writer::write_row;

    fn body(m: &Macros, name: &str) -> String {
        write_row(&m.get(name).unwrap_or_else(|| panic!("no \\{name}")).body)
    }

    #[test]
    fn reads_the_usual_definitions() {
        let m = Macros::parse(
            "\\usepackage{siunitx} % \\newcommand{\\no}{x}\n\
             \\newcommand{\\R}{\\mathbb{R}}\n\
             \\newcommand*\\half{\\frac{1}{2}}\n\
             \\renewcommand{\\vec}[1]{\\mathbf{#1}}\n\
             \\providecommand{\\norm}[2][2]{\\left\\lVert #2\\right\\rVert_{#1}}\n\
             \\def\\pair#1#2{(#1,#2)}\n\
             \\DeclareMathOperator{\\tr}{tr}\n\
             \\DeclareMathOperator*{\\argmax}{arg\\,max}\n\
             \\DeclarePairedDelimiter{\\abs}{\\lvert}{\\rvert}\n",
        );
        let names: Vec<&str> = m.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["R", "half", "vec", "norm", "pair", "tr", "argmax", "abs"]);
        assert_eq!(body(&m, "R"), "\\mathbb{R}");
        assert_eq!(body(&m, "half"), "\\frac{1}{2}");
        assert_eq!((m.get("vec").unwrap().args, body(&m, "vec")), (1, "\\mathbf{#1}".to_string()));
        let norm = m.get("norm").unwrap();
        assert_eq!((norm.args, norm.default.clone()), (1, Some(vec![Node::Char('2')])));
        assert_eq!((norm.param(1), norm.param(2), norm.param(3)), (Some(Param::Optional), Some(Param::Arg(0)), None));
        assert_eq!((m.get("pair").unwrap().args, body(&m, "pair")), (2, "(#1,#2)".to_string()));
        assert_eq!(body(&m, "tr"), "\\operatorname{tr}");
        assert_eq!(body(&m, "argmax"), "\\mathop{\\mathrm{arg\\,max}}");
        assert_eq!(body(&m, "abs"), "\\lvert#1\\rvert");
    }

    #[test]
    fn a_body_may_use_other_macros() {
        let m = Macros::parse("\\newcommand{\\dd}[1]{\\wrap{d#1}}\n\\newcommand{\\wrap}[1]{(#1)}");
        // `\wrap` is known to take an argument although it is defined later.
        assert!(matches!(&m.get("dd").unwrap().body[..], [Node::Cmd { name, args, .. }] if name == "wrap" && args.len() == 1));
    }

    #[test]
    fn what_is_not_understood_is_skipped() {
        let m = Macros::parse(
            "\\newcommand{\\a}\n\\def\\b(#1){x}\n\\newcommand{\\c@d}{x}\n\\newcommand{\\ok}{y}\n\\newcommand{\\open}{",
        );
        let names: Vec<&str> = m.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["ok"]);
        assert!(Macros::parse("").is_empty());
    }

    #[test]
    fn the_last_definition_wins() {
        let m = Macros::parse("\\newcommand{\\x}{a}\\renewcommand{\\x}[1]{b#1}");
        assert_eq!((m.len(), m.get("x").unwrap().args), (1, 1));
    }
}
