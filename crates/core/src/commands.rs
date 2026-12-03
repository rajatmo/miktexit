//! Commands that take arguments, and the grid environments.

/// How a command is laid out on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Numerator over denominator with a rule.
    Frac,
    /// Like a fraction without a rule, in parentheses.
    Binom,
    /// `\sqrt[opt]{arg}`
    Sqrt,
    /// A mark above the argument (`\hat`, `\overline`, `\vec`...).
    Over,
    /// A mark below the argument (`\underline`, `\underbrace`).
    Under,
    /// A font change applied to the argument.
    Font,
    /// First argument set small above the second (`\overset`, `\stackrel`).
    Overset,
    /// First argument set small below the second.
    Underset,
    /// An arrow that stretches over its argument (`\xrightarrow`).
    XArrow,
    /// Drawn as its argument, with a box around it.
    Boxed,
    /// Takes space but draws nothing.
    Phantom,
    /// Argument drawn with a strike through it.
    Cancel,
    /// First argument is a colour name, second is the content.
    Color,
    /// Drawn as plain arguments in a row.
    Plain,
}

#[derive(Debug, Clone, Copy)]
pub struct Command {
    pub name: &'static str,
    pub args: usize,
    /// Accepts a leading `[optional]` argument.
    pub opt: bool,
    pub kind: Kind,
    pub package: Option<&'static str>,
}

const fn c(name: &'static str, args: usize, kind: Kind) -> Command {
    Command { name, args, opt: false, kind, package: None }
}
const fn pkg(mut cmd: Command, package: &'static str) -> Command {
    cmd.package = Some(package);
    cmd
}
const fn opt(mut cmd: Command) -> Command {
    cmd.opt = true;
    cmd
}

pub static COMMANDS: &[Command] = &[
    c("frac", 2, Kind::Frac),
    pkg(c("dfrac", 2, Kind::Frac), "amsmath"),
    pkg(c("tfrac", 2, Kind::Frac), "amsmath"),
    pkg(c("cfrac", 2, Kind::Frac), "amsmath"),
    pkg(c("binom", 2, Kind::Binom), "amsmath"),
    pkg(c("dbinom", 2, Kind::Binom), "amsmath"),
    pkg(c("tbinom", 2, Kind::Binom), "amsmath"),
    opt(c("sqrt", 1, Kind::Sqrt)),
    // Accents and decorations above.
    c("hat", 1, Kind::Over), c("widehat", 1, Kind::Over), c("tilde", 1, Kind::Over),
    c("widetilde", 1, Kind::Over), c("bar", 1, Kind::Over), c("overline", 1, Kind::Over),
    c("vec", 1, Kind::Over), c("dot", 1, Kind::Over), c("ddot", 1, Kind::Over),
    pkg(c("dddot", 1, Kind::Over), "amsmath"), c("acute", 1, Kind::Over),
    c("grave", 1, Kind::Over), c("check", 1, Kind::Over), c("breve", 1, Kind::Over),
    c("mathring", 1, Kind::Over), c("overbrace", 1, Kind::Over),
    c("overrightarrow", 1, Kind::Over), c("overleftarrow", 1, Kind::Over),
    pkg(c("overleftrightarrow", 1, Kind::Over), "amsmath"),
    // Decorations below.
    c("underline", 1, Kind::Under), c("underbar", 1, Kind::Under), c("underbrace", 1, Kind::Under),
    pkg(c("underrightarrow", 1, Kind::Under), "amsmath"),
    pkg(c("underleftarrow", 1, Kind::Under), "amsmath"),
    // Fonts.
    c("mathrm", 1, Kind::Font), c("mathbf", 1, Kind::Font), c("mathit", 1, Kind::Font),
    c("mathsf", 1, Kind::Font), c("mathtt", 1, Kind::Font), c("mathcal", 1, Kind::Font),
    c("mathnormal", 1, Kind::Font),
    pkg(c("mathbb", 1, Kind::Font), "amssymb"),
    pkg(c("mathfrak", 1, Kind::Font), "amssymb"),
    pkg(c("mathscr", 1, Kind::Font), "mathrsfs"),
    pkg(c("boldsymbol", 1, Kind::Font), "amsmath"),
    pkg(c("operatorname", 1, Kind::Font), "amsmath"),
    pkg(c("bm", 1, Kind::Font), "bm"),
    // Stacking.
    pkg(c("overset", 2, Kind::Overset), "amsmath"),
    pkg(c("underset", 2, Kind::Underset), "amsmath"),
    c("stackrel", 2, Kind::Overset),
    pkg(opt(c("xrightarrow", 1, Kind::XArrow)), "amsmath"),
    pkg(opt(c("xleftarrow", 1, Kind::XArrow)), "amsmath"),
    // Boxes and phantoms.
    pkg(c("boxed", 1, Kind::Boxed), "amsmath"),
    c("phantom", 1, Kind::Phantom), c("hphantom", 1, Kind::Phantom),
    c("vphantom", 1, Kind::Phantom),
    pkg(c("cancel", 1, Kind::Cancel), "cancel"),
    pkg(c("bcancel", 1, Kind::Cancel), "cancel"),
    pkg(c("xcancel", 1, Kind::Cancel), "cancel"),
    pkg(c("textcolor", 2, Kind::Color), "xcolor"),
    // Class changers and size wrappers: drawn as their argument.
    c("mathrel", 1, Kind::Plain), c("mathbin", 1, Kind::Plain), c("mathop", 1, Kind::Plain),
    c("mathord", 1, Kind::Plain), c("mathopen", 1, Kind::Plain),
    c("mathclose", 1, Kind::Plain), c("mathpunct", 1, Kind::Plain),
    c("mathinner", 1, Kind::Plain), c("smash", 1, Kind::Plain),
    // Math inside text, as in \text{if \ensuremath{x>0}}.
    c("ensuremath", 1, Kind::Plain),
    pkg(c("pmod", 1, Kind::Plain), "amsmath"),
];

/// Commands whose single argument is text, not math.
pub static TEXT_COMMANDS: &[&str] = &[
    "text", "textrm", "textbf", "textit", "textsf", "texttt", "textnormal", "textup",
    "textsl", "textsc", "mbox", "hbox", "intertext", "label", "tag",
];

/// Grid environments that may appear inside a formula. The bool says the
/// environment takes a mandatory `{argument}` (column spec or count).
pub static ENVIRONMENTS: &[(&str, bool)] = &[
    ("matrix", false), ("pmatrix", false), ("bmatrix", false), ("Bmatrix", false),
    ("vmatrix", false), ("Vmatrix", false), ("smallmatrix", false), ("cases", false),
    ("aligned", false), ("gathered", false), ("split", false), ("array", true),
    ("alignedat", true), ("subarray", true),
];

/// Environments that form the outside of a formula. The bool is as above.
pub static HULLS: &[(&str, bool)] = &[
    ("equation", false), ("align", false), ("gather", false), ("multline", false),
    ("flalign", false), ("eqnarray", false), ("alignat", true), ("displaymath", false),
    ("math", false),
];

pub fn lookup(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name)
}

pub fn is_text_command(name: &str) -> bool {
    TEXT_COMMANDS.contains(&name)
}

/// `Some(takes_argument)` for a known inner grid environment.
pub fn environment(name: &str) -> Option<bool> {
    ENVIRONMENTS.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
}

/// `Some(takes_argument)` for a known outer environment (star ignored).
pub fn hull(name: &str) -> Option<bool> {
    let base = name.trim_end_matches('*');
    HULLS.iter().find(|(n, _)| *n == base).map(|(_, a)| *a)
}

/// The commands that give a delimiter a fixed size: `\big`, `\Big`,
/// `\bigg`, `\Bigg`, each plain or with `l`, `r` or `m` for an opening,
/// closing or middle delimiter. Returns the size step (1 to 4) and the
/// side (`'l'`, `'r'`, `'m'`, or `' '` for plain).
pub fn big(name: &str) -> Option<(usize, char)> {
    let (base, side) = match name.chars().last() {
        Some(side @ ('l' | 'r' | 'm')) => (&name[..name.len() - 1], side),
        _ => (name, ' '),
    };
    let step = ["big", "Big", "bigg", "Bigg"].iter().position(|b| *b == base)? + 1;
    Some((step, side))
}

/// Splits the name of a sized delimiter, which is stored as one symbol,
/// into its command and its delimiter: `bigl(` gives `("bigl", "(")`.
pub fn split_big(name: &str) -> Option<(&str, &str)> {
    // The command is the longest run of letters that names one; the
    // delimiter is the rest and never starts with a letter.
    let letters = name.find(|c: char| !c.is_ascii_alphabetic())?;
    let (command, delimiter) = name.split_at(letters);
    (big(command).is_some() && is_delimiter(delimiter)).then_some((command, delimiter))
}

/// Delimiters given by a control word, without the backslash.
const DELIMITER_WORDS: &[&str] = &[
    "langle", "rangle", "lfloor", "rfloor", "lceil", "rceil", "vert", "Vert", "lvert", "rvert", "lVert", "rVert",
    "uparrow", "downarrow", "updownarrow", "Uparrow", "Downarrow", "Updownarrow", "backslash", "lbrace", "rbrace",
    "lbrack", "rbrack", "lgroup", "rgroup",
];

/// True if `src` is something TeX accepts after `\left` or `\big`: a
/// character such as `(`, or a control sequence such as `\langle`, given
/// as LaTeX source.
pub fn is_delimiter(src: &str) -> bool {
    match src.strip_prefix(char::from(92)) {
        Some(word) => matches!(word, "{" | "}" | "|") || DELIMITER_WORDS.contains(&word),
        None => matches!(src, "(" | ")" | "[" | "]" | "|" | "/" | "<" | ">" | "."),
    }
}

/// Commands that stand for one character inside text.
pub static TEXT_SYMBOLS: &[&str] =
    &["textasciicircum", "textasciitilde", "textbackslash", "textless", "textgreater", "textbar"];
