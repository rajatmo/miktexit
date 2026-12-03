//! LaTeX math parser.
//!
//! The parser never fails: anything it cannot represent structurally is kept
//! as [`Node::Raw`] or as a plain [`Node::Sym`], so the source survives a
//! round trip through the editor. Problems are collected as warnings.

use crate::commands;
use crate::macros::{param_number, Macros};
use crate::model::{Formula, Grid, Hull, Node, Row};

/// Result of parsing: the tree plus anything worth telling the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed<T> {
    pub value: T,
    pub warnings: Vec<String>,
}

/// Parses a complete formula, with or without its outer delimiters.
///
/// Accepts `$...$`, `$$...$$`, `\(...\)`, `\[...\]` and the display
/// environments (`equation`, `align`, ...). Bare math is treated as display.
pub fn parse_formula(src: &str) -> Parsed<Formula> {
    parse_formula_with(src, &NO_MACROS)
}

static NO_MACROS: Macros = Macros::none();

/// Like [`parse_formula`], knowing the user's macros: one that takes
/// arguments becomes a structure with a cell for each.
pub fn parse_formula_with(src: &str, macros: &Macros) -> Parsed<Formula> {
    let s = src.trim();
    let mut p = Parser::new("", macros);
    let (hull, arg, inner): (Hull, Option<String>, &str) = if let Some(i) = strip(s, "$$", "$$") {
        (Hull::Display, None, i)
    } else if let Some(i) = strip(s, "\\[", "\\]") {
        (Hull::Display, None, i)
    } else if let Some(i) = strip(s, "\\(", "\\)") {
        (Hull::Inline, None, i)
    } else if let Some(i) = strip(s, "$", "$") {
        (Hull::Inline, None, i)
    } else if let Some((name, arg, i)) = strip_env(s) {
        match name.as_str() {
            "math" => (Hull::Inline, None, i),
            "displaymath" => (Hull::Display, None, i),
            _ => (Hull::Env(name), arg, i),
        }
    } else {
        (Hull::Display, None, s)
    };

    p.src = inner.chars().collect();
    let grid = if hull.is_grid() {
        p.parse_grid(Stop::Eof)
    } else {
        Grid::single(p.parse_row(Stop::Eof))
    };
    p.drain_leftover();
    Parsed { value: Formula { hull, arg, grid }, warnings: p.warnings }
}

/// Parses a fragment of math (no outer delimiters) into a row.
pub fn parse_row(src: &str) -> Parsed<Row> {
    parse_row_with(src, &NO_MACROS)
}

/// Like [`parse_row`], knowing the user's macros.
pub fn parse_row_with(src: &str, macros: &Macros) -> Parsed<Row> {
    parse_fragment(Parser::new(src, macros))
}

/// Parses what a macro expands to. A parameter `#n` becomes a
/// [`Node::Raw`] of its own.
pub(crate) fn parse_macro_body(src: &str, macros: &Macros) -> Row {
    let mut p = Parser::new(src, macros);
    p.params = true;
    parse_fragment(p).value
}

fn parse_fragment(mut p: Parser) -> Parsed<Row> {
    let mut row = p.parse_row(Stop::Eof);
    // A stray closing brace or `\right` stops the row early; keep the rest.
    while !p.eof() {
        let rest = p.take_raw_token();
        p.warn(format!("unexpected `{rest}`"));
        row.push(Node::Raw(rest));
        row.extend(p.parse_row(Stop::Eof));
    }
    Parsed { value: row, warnings: p.warnings }
}

fn strip<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    if s.len() >= open.len() + close.len() && s.starts_with(open) && s.ends_with(close) {
        let inner = &s[open.len()..s.len() - close.len()];
        // `$a$ + $b$` is not one formula wrapped in dollars.
        if open == "$" && inner.contains('$') {
            return None;
        }
        Some(inner)
    } else {
        None
    }
}

/// Recognises `\begin{name}[{arg}] ... \end{name}` around the whole input.
fn strip_env(s: &str) -> Option<(String, Option<String>, &str)> {
    let rest = s.strip_prefix("\\begin{")?;
    let close = rest.find('}')?;
    let name = &rest[..close];
    let takes_arg = commands::hull(name)?;
    let end = format!("\\end{{{name}}}");
    let body = rest[close + 1..].strip_suffix(end.as_str())?;
    if takes_arg {
        let b = body.trim_start();
        if let Some(r) = b.strip_prefix('{') {
            let c = r.find('}')?;
            return Some((name.to_string(), Some(r[..c].to_string()), &r[c + 1..]));
        }
    }
    Some((name.to_string(), None, body))
}

/// What ends the row currently being parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Eof,
    /// `}`
    Brace,
    /// `]` (optional argument)
    Bracket,
    /// `\right`
    Right,
    /// `&`, `\\` or `\end` (a grid cell)
    Cell,
}

struct Parser<'m> {
    src: Vec<char>,
    pos: usize,
    warnings: Vec<String>,
    macros: &'m Macros,
    /// Reading a macro's body, where `#1` is a parameter.
    params: bool,
}

impl<'m> Parser<'m> {
    fn new(src: &str, macros: &'m Macros) -> Self {
        Parser { src: src.chars().collect(), pos: 0, warnings: Vec::new(), macros, params: false }
    }

    fn warn(&mut self, msg: String) {
        self.warnings.push(msg);
    }

    fn eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn peek(&self) -> Option<char> {
        self.src.get(self.pos).copied()
    }

    fn skip_space(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.pos += 1;
            } else if c == '%' {
                // A comment runs to the end of the line.
                while let Some(c) = self.peek() {
                    self.pos += 1;
                    if c == '\n' {
                        break;
                    }
                }
            } else {
                break;
            }
        }
    }

    /// Reads a control sequence name; `self.pos` must be at the backslash.
    fn read_control(&mut self) -> String {
        self.pos += 1;
        let mut name = String::new();
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() => {
                while let Some(c) = self.peek() {
                    if c.is_ascii_alphabetic() {
                        name.push(c);
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                // `\operatorname*` and friends.
                if self.peek() == Some('*') && matches!(name.as_str(), "operatorname" | "tag") {
                    name.push('*');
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

    /// Looks at the next control sequence without consuming it.
    fn peek_control(&self) -> Option<String> {
        if self.peek() != Some('\\') {
            return None;
        }
        let mut name = String::new();
        let mut i = self.pos + 1;
        match self.src.get(i) {
            Some(c) if c.is_ascii_alphabetic() => {
                while let Some(c) = self.src.get(i) {
                    if c.is_ascii_alphabetic() {
                        name.push(*c);
                        i += 1;
                    } else {
                        break;
                    }
                }
            }
            Some(c) => name.push(*c),
            None => {}
        }
        Some(name)
    }

    /// Consumes one token and returns its source text.
    fn take_raw_token(&mut self) -> String {
        match self.peek() {
            Some('\\') => format!("\\{}", self.read_control()),
            Some(c) => {
                self.pos += 1;
                c.to_string()
            }
            None => String::new(),
        }
    }

    /// Reads `{...}` as source text, honouring nested braces. The cursor
    /// must be at the opening brace; returns the contents without braces.
    fn read_balanced(&mut self) -> String {
        debug_assert_eq!(self.peek(), Some('{'));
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
                        return out;
                    }
                }
                _ => {}
            }
            out.push(c);
        }
        self.warn("missing `}`".into());
        out
    }

    fn drain_leftover(&mut self) {
        if !self.eof() {
            let rest: String = self.src[self.pos..].iter().collect();
            self.warn(format!("unparsed input: `{}`", rest.trim()));
            self.pos = self.src.len();
        }
    }

    /// True if the upcoming token ends a row parsed with `stop`. Does not
    /// consume it.
    fn at_stop(&self, stop: Stop) -> bool {
        match self.peek() {
            None => true,
            Some('}') => true,
            Some(']') => stop == Stop::Bracket,
            Some('&') => stop == Stop::Cell,
            Some('\\') => match self.peek_control().as_deref() {
                Some("right") => true,
                Some("end") => true,
                Some("\\") | Some("cr") | Some("tabularnewline") => stop == Stop::Cell,
                _ => false,
            },
            _ => false,
        }
    }

    fn parse_row(&mut self, stop: Stop) -> Row {
        let mut row = Row::new();
        loop {
            self.skip_space();
            if self.at_stop(stop) {
                // Tokens that would end an enclosing construct but have no
                // such construct here are kept verbatim.
                let stray = match (self.peek(), stop) {
                    (None, _) => false,
                    (Some('}'), s) => s == Stop::Eof,
                    (Some('\\'), Stop::Eof) => true,
                    (Some('\\'), Stop::Cell) => false,
                    (Some('\\'), Stop::Right) => self.peek_control().as_deref() != Some("right"),
                    (Some('\\'), _) => false,
                    _ => false,
                };
                if !stray {
                    return row;
                }
                let tok = self.take_raw_token();
                self.warn(format!("unexpected `{tok}`"));
                if tok == "\\end" || tok == "\\right" {
                    row.push(Node::Sym(tok[1..].to_string()));
                } else {
                    row.push(Node::Raw(tok));
                }
                continue;
            }
            let c = self.peek().expect("not at eof");
            match c {
                '{' => {
                    self.pos += 1;
                    let inner = self.parse_row(Stop::Brace);
                    self.expect('}');
                    row.push(Node::Group(inner));
                }
                '^' | '_' => {
                    self.pos += 1;
                    let arg = self.parse_arg();
                    attach_script(&mut row, c == '^', arg, &mut self.warnings);
                }
                '\'' => {
                    // Primes are a superscript of \prime symbols.
                    let mut primes = Row::new();
                    while self.peek() == Some('\'') {
                        self.pos += 1;
                        primes.push(Node::sym("prime"));
                    }
                    attach_script(&mut row, true, primes, &mut self.warnings);
                }
                '&' => {
                    // Outside a grid an alignment tab cannot be represented.
                    self.pos += 1;
                    row.push(Node::Raw("&".into()));
                }
                '~' => {
                    self.pos += 1;
                    row.push(Node::Raw("~".into()));
                }
                '#' if self.params && self.param_ahead().is_some() => {
                    let text = self.param_ahead().expect("checked");
                    self.pos += 2;
                    row.push(Node::Raw(text));
                }
                '$' | '#' => {
                    self.pos += 1;
                    self.warn(format!("unexpected `{c}`"));
                    row.push(Node::Raw(c.to_string()));
                }
                '\\' => self.parse_control(&mut row, stop),
                _ => {
                    self.pos += 1;
                    row.push(Node::Char(c));
                }
            }
        }
    }

    /// The arguments of a macro defined with text between its parameters.
    /// `seps` is that text: before the first argument, between each two,
    /// and after the last. `None`, with nothing consumed, if the source
    /// does not follow the pattern.
    fn parse_delimited(&mut self, seps: &[String]) -> Option<Vec<Row>> {
        let start = self.pos;
        let count = seps.len().saturating_sub(1);
        let mut args = Vec::with_capacity(count);
        for (i, sep) in seps.iter().enumerate() {
            if !sep.is_empty() {
                self.skip_space();
                if !self.eat(sep) {
                    self.pos = start;
                    return None;
                }
            }
            if i == count {
                break;
            }
            let next = &seps[i + 1];
            if next.is_empty() {
                // Nothing marks its end: one token or one group, as usual.
                args.push(self.parse_arg());
                continue;
            }
            let Some(end) = self.find_at_depth_zero(next) else {
                self.pos = start;
                return None;
            };
            let text: String = self.src[self.pos..end].iter().collect();
            let mut sub = Parser::new(text.trim(), self.macros);
            sub.params = self.params;
            let mut arg = parse_fragment(sub);
            self.warnings.append(&mut arg.warnings);
            // TeX takes one pair of braces off an argument that is wholly
            // inside them.
            if let [Node::Group(inner)] = &arg.value[..] {
                arg.value = inner.clone();
            }
            args.push(arg.value);
            self.pos = end;
        }
        Some(args)
    }

    /// Consumes `text` if it is next.
    fn eat(&mut self, text: &str) -> bool {
        let want: Vec<char> = text.chars().collect();
        if self.src[self.pos..].starts_with(&want) {
            self.pos += want.len();
            true
        } else {
            false
        }
    }

    /// Where `text` next appears outside any braces, from the current
    /// position.
    fn find_at_depth_zero(&self, text: &str) -> Option<usize> {
        let want: Vec<char> = text.chars().collect();
        let mut depth = 0usize;
        let mut i = self.pos;
        while i < self.src.len() {
            if depth == 0 && self.src[i..].starts_with(&want) {
                return Some(i);
            }
            match self.src[i] {
                // An escaped character is never a brace or part of the
                // text looked for, unless that text starts with it.
                c if c == char::from(92) => i += 1,
                '{' => depth += 1,
                '}' => depth = depth.checked_sub(1)?,
                _ => {}
            }
            i += 1;
        }
        None
    }

    /// The contents of a text command, from its opening brace. Characters
    /// are kept one by one; math inside the text, written as `$...$` or
    /// `\ensuremath{...}`, becomes an `ensuremath` structure that is
    /// edited as math.
    fn parse_text(&mut self) -> Row {
        let backslash = char::from(92);
        self.pos += 1;
        let mut out = Row::new();
        let mut depth = 1usize;
        while let Some(c) = self.peek() {
            if c == backslash {
                let name = self.peek_control().unwrap_or_default();
                if name == "ensuremath" {
                    let save = self.pos;
                    self.read_control();
                    self.skip_space();
                    if self.peek() == Some('{') {
                        self.pos += 1;
                        let math = self.parse_row(Stop::Brace);
                        self.expect('}');
                        out.push(Node::cmd("ensuremath", vec![math]));
                        continue;
                    }
                    self.pos = save;
                }
                if commands::TEXT_SYMBOLS.contains(&name.as_str()) {
                    self.read_control();
                    // The empty group that keeps the next letter apart.
                    if self.src[self.pos..].starts_with(&['{', '}']) {
                        self.pos += 2;
                    }
                    out.push(Node::Sym(name));
                    continue;
                }
                // Anything else stays as it is written, the character
                // after the backslash included.
                out.push(Node::Char(c));
                self.pos += 1;
                if let Some(next) = self.peek() {
                    out.push(Node::Char(next));
                    self.pos += 1;
                }
                continue;
            }
            self.pos += 1;
            match c {
                '$' => {
                    // Math up to the next dollar sign outside braces.
                    match self.find_at_depth_zero("$") {
                        Some(end) => {
                            let text: String = self.src[self.pos..end].iter().collect();
                            let mut sub = Parser::new(&text, self.macros);
                            sub.params = self.params;
                            let mut math = parse_fragment(sub);
                            self.warnings.append(&mut math.warnings);
                            out.push(Node::cmd("ensuremath", vec![math.value]));
                            self.pos = end + 1;
                        }
                        None => out.push(Node::Char(c)),
                    }
                    continue;
                }
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return out;
                    }
                }
                _ => {}
            }
            out.push(Node::Char(c));
        }
        self.warn("missing `}`".into());
        out
    }

    /// `#n` at the current position.
    fn param_ahead(&self) -> Option<String> {
        let text: String = self.src.get(self.pos..self.pos + 2)?.iter().collect();
        param_number(&text).map(|_| text)
    }

    fn expect(&mut self, c: char) {
        if self.peek() == Some(c) {
            self.pos += 1;
        } else {
            self.warn(format!("missing `{c}`"));
        }
    }

    /// One argument: a brace group's contents, or a single token.
    fn parse_arg(&mut self) -> Row {
        self.skip_space();
        match self.peek() {
            Some('{') => {
                self.pos += 1;
                let r = self.parse_row(Stop::Brace);
                self.expect('}');
                r
            }
            Some('\\') => {
                let mut r = Row::new();
                // A command as a bare argument takes its own arguments with it.
                self.parse_control(&mut r, Stop::Brace);
                r
            }
            Some(c) if c != '}' && c != '&' => {
                self.pos += 1;
                vec![Node::Char(c)]
            }
            _ => {
                self.warn("missing argument".into());
                Row::new()
            }
        }
    }

    fn parse_optional(&mut self) -> Option<Row> {
        // An optional argument must follow directly (spaces allowed).
        let save = self.pos;
        self.skip_space();
        if self.peek() == Some('[') {
            self.pos += 1;
            let r = self.parse_row(Stop::Bracket);
            self.expect(']');
            Some(r)
        } else {
            self.pos = save;
            None
        }
    }

    /// Reads a delimiter after `\left`, `\right` or `\middle`.
    fn parse_delimiter(&mut self) -> String {
        self.skip_space();
        match self.peek() {
            Some('\\') => format!("\\{}", self.read_control()),
            Some(c) => {
                self.pos += 1;
                c.to_string()
            }
            None => {
                self.warn("missing delimiter".into());
                ".".into()
            }
        }
    }

    fn parse_control(&mut self, row: &mut Row, stop: Stop) {
        let name = self.read_control();
        match name.as_str() {
            "left" => {
                let left = self.parse_delimiter();
                let body = self.parse_row(Stop::Right);
                let right = if self.peek_control().as_deref() == Some("right") {
                    self.read_control();
                    self.parse_delimiter()
                } else {
                    self.warn("`\\left` without `\\right`".into());
                    ".".into()
                };
                row.push(Node::Delim { left, right, body });
            }
            "middle" => {
                let d = self.parse_delimiter();
                row.push(Node::Raw(format!("\\middle{d}")));
            }
            "begin" => self.parse_begin(row),
            "over" | "atop" | "choose" | "brace" | "brack" => {
                // Infix form: everything so far is the numerator, the rest
                // of the group is the denominator.
                let num = std::mem::take(row);
                let den = self.parse_row(stop);
                match name.as_str() {
                    "over" => row.push(Node::cmd("frac", vec![num, den])),
                    "choose" => row.push(Node::cmd("binom", vec![num, den])),
                    other => {
                        // No prefix equivalent in plain LaTeX: keep infix.
                        let mut g = num;
                        g.push(Node::sym(other));
                        g.extend(den);
                        *row = g;
                    }
                }
            }
            "substack" => {
                // A one-column grid written as a command.
                self.skip_space();
                if self.peek() == Some('{') {
                    self.pos += 1;
                    let grid = self.parse_grid(Stop::Brace);
                    self.expect('}');
                    row.push(Node::Env { name, arg: None, grid });
                } else {
                    row.push(Node::Sym(name));
                }
            }
            "limits" | "nolimits" => row.push(Node::Sym(name)),
            _ if commands::is_text_command(&name) => {
                self.skip_space();
                if self.peek() == Some('{') {
                    let body = self.parse_text();
                    row.push(Node::Text { name, body });
                } else {
                    row.push(Node::Sym(name));
                }
            }
            _ if commands::big(&name).is_some() && self.macros.get(&name).is_none() => {
                // A sized delimiter is one symbol: the command and the
                // delimiter that follows it.
                let save = self.pos;
                self.skip_space();
                let delimiter = match self.peek() {
                    Some(c) if c == char::from(92) => format!("{}{}", char::from(92), self.read_control()),
                    Some(c) => {
                        self.pos += 1;
                        c.to_string()
                    }
                    None => String::new(),
                };
                if commands::is_delimiter(&delimiter) {
                    row.push(Node::Sym(format!("{name}{delimiter}")));
                } else {
                    self.pos = save;
                    row.push(Node::Sym(name));
                }
            }
            _ => {
                if let Some(m) = self.macros.get(&name) {
                    // The user's definition wins over a built-in one.
                    if let Some(seps) = m.seps.clone() {
                        match self.parse_delimited(&seps) {
                            Some(args) => row.push(Node::Macro { name, seps, args }),
                            // Not written the way it was defined: TeX will
                            // say so; here the name is kept as it is.
                            None => row.push(Node::Sym(name)),
                        }
                    } else if m.takes_arguments() {
                        let (wants_opt, count) = (m.default.is_some(), m.args);
                        let opt = if wants_opt { self.parse_optional() } else { None };
                        let args = (0..count).map(|_| self.parse_arg()).collect();
                        row.push(Node::Cmd { name, opt, args });
                    } else {
                        row.push(Node::Sym(name));
                    }
                } else if let Some(cmd) = commands::lookup(&name) {
                    let opt = if cmd.opt { self.parse_optional() } else { None };
                    let args = (0..cmd.args).map(|_| self.parse_arg()).collect();
                    row.push(Node::Cmd { name, opt, args });
                } else {
                    // Symbols, functions, spacing and unknown commands. An
                    // unknown command's arguments follow as ordinary groups.
                    row.push(Node::Sym(name));
                }
            }
        }
    }

    fn parse_begin(&mut self, row: &mut Row) {
        self.skip_space();
        if self.peek() != Some('{') {
            self.warn("`\\begin` without environment name".into());
            row.push(Node::sym("begin"));
            return;
        }
        let name = self.read_balanced();
        match commands::environment(&name) {
            Some(takes_arg) => {
                let arg = if takes_arg {
                    self.skip_space();
                    // array also accepts a leading [pos] argument.
                    let mut a = String::new();
                    if self.peek() == Some('[') {
                        while let Some(c) = self.peek() {
                            self.pos += 1;
                            a.push(c);
                            if c == ']' {
                                break;
                            }
                        }
                        self.skip_space();
                    }
                    if self.peek() == Some('{') {
                        a.push('{');
                        a.push_str(&self.read_balanced());
                        a.push('}');
                    }
                    Some(a)
                } else {
                    None
                };
                let grid = self.parse_grid(Stop::Cell);
                self.expect_end(&name);
                row.push(Node::Env { name, arg, grid });
            }
            None => {
                // Unknown environment: keep its source untouched.
                let end: Vec<char> = format!("\\end{{{name}}}").chars().collect();
                let start = self.pos;
                let mut found = None;
                let mut i = self.pos;
                while i + end.len() <= self.src.len() {
                    if self.src[i..i + end.len()] == end[..] {
                        found = Some(i);
                        break;
                    }
                    i += 1;
                }
                let body_end = found.unwrap_or(self.src.len());
                let body: String = self.src[start..body_end].iter().collect();
                self.pos = found.map_or(self.src.len(), |i| i + end.len());
                if found.is_none() {
                    self.warn(format!("`\\begin{{{name}}}` without `\\end`"));
                }
                row.push(Node::Raw(format!("\\begin{{{name}}}{body}\\end{{{name}}}")));
            }
        }
    }

    fn expect_end(&mut self, name: &str) {
        self.skip_space();
        if self.peek_control().as_deref() == Some("end") {
            let save = self.pos;
            self.read_control();
            self.skip_space();
            if self.peek() == Some('{') {
                let got = self.read_balanced();
                if got == name {
                    return;
                }
                self.warn(format!("`\\begin{{{name}}}` closed by `\\end{{{got}}}`"));
                return;
            }
            self.pos = save;
        }
        self.warn(format!("`\\begin{{{name}}}` without `\\end`"));
    }

    /// Parses `a & b \\ c & d` up to (not including) `\end` or end of input.
    fn parse_grid(&mut self, stop: Stop) -> Grid {
        let mut grid = Grid { rows: vec![Vec::new()], skips: vec![None] };
        loop {
            let cell = self.parse_row(Stop::Cell);
            grid.rows.last_mut().expect("has a row").push(cell);
            match self.peek() {
                Some('&') => {
                    self.pos += 1;
                }
                Some('\\') => match self.peek_control().as_deref() {
                    Some("\\") | Some("cr") | Some("tabularnewline") => {
                        self.read_control();
                        if self.peek() == Some('*') {
                            self.pos += 1;
                        }
                        // `\\[2pt]` only when the bracket follows directly.
                        if self.peek() == Some('[') {
                            let mut skip = String::new();
                            self.pos += 1;
                            while let Some(c) = self.peek() {
                                self.pos += 1;
                                if c == ']' {
                                    break;
                                }
                                skip.push(c);
                            }
                            *grid.skips.last_mut().expect("has a row") = Some(skip);
                        }
                        grid.rows.push(Vec::new());
                        grid.skips.push(None);
                    }
                    _ => break,
                },
                Some('}') if stop == Stop::Brace => break,
                Some('}') => {
                    // Unbalanced brace inside a grid: keep it and go on.
                    self.pos += 1;
                    self.warn("unexpected `}`".into());
                    grid.rows.last_mut().expect("has a row").push(vec![Node::Raw("}".into())]);
                    continue;
                }
                _ => break,
            }
        }
        // A trailing `\\` does not start a row.
        if grid.rows.len() > 1 {
            let last = grid.rows.last().expect("has a row");
            if last.iter().all(Vec::is_empty) {
                grid.rows.pop();
                grid.skips.pop();
            }
        }
        grid.normalize();
        grid
    }
}

/// Adds a script to the row, merging with a script already at the end so
/// `x_i^2` becomes one node.
fn attach_script(row: &mut Row, is_sup: bool, arg: Row, warnings: &mut Vec<String>) {
    if let Some(Node::Script { sub, sup }) = row.last_mut() {
        let slot = if is_sup { sup } else { sub };
        match slot {
            None => {
                *slot = Some(arg);
                return;
            }
            Some(existing) if is_sup => {
                // `x'^2` and `x^2'`: primes and a superscript combine.
                let prime = |r: &Row| !r.is_empty() && r.iter().all(|n| *n == Node::sym("prime"));
                if prime(existing) || prime(&arg) {
                    existing.extend(arg);
                    return;
                }
                warnings.push("double superscript".into());
            }
            Some(_) => warnings.push("double subscript".into()),
        }
        // A second script of the same kind needs its own (empty) base.
        row.push(Node::Group(Row::new()));
    }
    row.push(if is_sup {
        Node::Script { sub: None, sup: Some(arg) }
    } else {
        Node::Script { sub: Some(arg), sup: None }
    });
}
