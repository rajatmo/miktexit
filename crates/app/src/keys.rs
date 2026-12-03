//! LyX's math key bindings.
//!
//! LyX uses prefix keys: Alt+M starts a sequence, and the next key (or two)
//! picks the command, e.g. Alt+M F for a fraction or Alt+M G A for alpha.

use miktexit_core::editor::GridFeature;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Insert a command, symbol or environment by name.
    Insert(&'static str),
    /// Wrap in stretchy delimiters.
    Delims(&'static str, &'static str),
    /// Type a character (`^`, `_`, `'`).
    Type(char),
    Root,
    Limits,
    /// Limits above and below (`Some(true)`), to the side
    /// (`Some(false)`), or the operator's default.
    LimitsSet(Option<bool>),
    /// Equation numbers on or off.
    Number,
    /// Open the dialog for any pair of delimiters, at any size.
    DelimiterDialog,
    /// Open the dialog for a matrix of any size.
    MatrixDialog,
    ToggleDisplay,
    /// Change the outer environment: `""` inline, `"display"`, or a name.
    Hull(&'static str),
    RowAdd,
    RowDelete,
    RowCopy,
    RowSwap,
    /// Lines and alignment of an array or matrix.
    Grid(GridFeature),
    ColumnAdd,
    ColumnDelete,
    ColumnCopy,
    ColumnSwap,
}

/// A key sequence in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Prefix {
    #[default]
    None,
    /// Alt+M
    Math,
    /// Alt+M G
    Greek,
    /// Alt+M T
    Mutate,
    /// Alt+M C
    Column,
    /// Alt+M W
    Row,
    /// Alt+M Shift+L
    Limits,
    /// Alt+C
    Font,
}

pub enum Outcome {
    Action(Action),
    Prefix(Prefix),
    /// The key means nothing here; the sequence is abandoned.
    Unknown,
}

const GREEK: &[(char, &str)] = &[
    ('a', "alpha"), ('b', "beta"), ('c', "chi"), ('d', "delta"), ('e', "epsilon"), ('f', "phi"),
    ('g', "gamma"), ('h', "eta"), ('i', "iota"), ('j', "varphi"), ('k', "kappa"), ('l', "lambda"),
    ('m', "mu"), ('n', "nu"), ('o', "omega"), ('p', "pi"), ('q', "vartheta"), ('r', "rho"),
    ('s', "sigma"), ('t', "tau"), ('u', "upsilon"), ('v', "theta"), ('w', "omega"), ('x', "xi"),
    ('y', "psi"), ('z', "zeta"),
    ('I', "iota"), ('J', "epsilon"), ('Q', "vartheta"),
    ('D', "Delta"), ('E', "varepsilon"), ('F', "Phi"), ('G', "Gamma"), ('L', "Lambda"),
    ('O', "Omega"), ('W', "Omega"), ('P', "Pi"), ('R', "varrho"), ('S', "Sigma"),
    ('T', "varsigma"), ('U', "Upsilon"), ('V', "Theta"), ('X', "Xi"), ('Y', "Psi"),
];

/// What a key does after `prefix`.
pub fn resolve(prefix: Prefix, key: char) -> Outcome {
    use Action::*;
    let action = match prefix {
        Prefix::None => return Outcome::Unknown,
        Prefix::Math => match key {
            'g' => return Outcome::Prefix(Prefix::Greek),
            't' => return Outcome::Prefix(Prefix::Mutate),
            'c' => return Outcome::Prefix(Prefix::Column),
            'w' => return Outcome::Prefix(Prefix::Row),
            'f' => Insert("frac"),
            's' => Insert("sqrt"),
            'r' => Root,
            'x' => Type('_'),
            'e' => Type('^'),
            'u' => Insert("sum"),
            'i' => Insert("int"),
            'y' => Insert("oint"),
            'p' => Insert("partial"),
            '8' => Insert("infty"),
            '+' => Insert("pm"),
            '=' => Insert("neq"),
            'm' => Insert("text"),
            'd' => ToggleDisplay,
            'l' => Limits,
            'L' => return Outcome::Prefix(Prefix::Limits),
            'n' | 'N' => Number,
            ' ' => Insert(","),
            '"' => Insert("ddot"),
            'h' => Insert("hat"),
            '`' | '\\' => Insert("grave"),
            '/' => Insert("acute"),
            '&' => Insert("tilde"),
            '-' => Insert("bar"),
            '.' => Insert("dot"),
            'V' => Insert("check"),
            'U' => Insert("breve"),
            'v' => Insert("vec"),
            '_' => Insert("underbar"),
            'b' => Insert("overline"),
            '\'' => Insert("prime"),
            '(' => Delims("(", ")"),
            '[' => Delims("[", "]"),
            '{' => Delims("\\{", "\\}"),
            '<' => Delims("\\langle", "\\rangle"),
            '>' => Delims("\\rangle", "\\langle"),
            '|' => Delims("|", "|"),
            _ => return Outcome::Unknown,
        },
        Prefix::Greek => match GREEK.iter().find(|(k, _)| *k == key) {
            Some((_, name)) => Insert(name),
            None => return Outcome::Unknown,
        },
        Prefix::Mutate => match key {
            'i' => Hull(""),
            'n' | 'd' => Hull("display"),
            'e' => Hull("eqnarray*"),
            'a' => Hull("align*"),
            'm' => Hull("multline*"),
            'g' => Hull("gather*"),
            _ => return Outcome::Unknown,
        },
        Prefix::Column => match key {
            'i' => ColumnAdd,
            'd' => ColumnDelete,
            'c' => ColumnCopy,
            's' => ColumnSwap,
            'a' => Grid(GridFeature::VlineLeft(true)),
            'e' => Grid(GridFeature::VlineLeft(false)),
            'z' => Grid(GridFeature::VlineRight(true)),
            'x' => Grid(GridFeature::VlineRight(false)),
            'l' => Grid(GridFeature::Align('l')),
            'm' => Grid(GridFeature::Align('c')),
            'r' => Grid(GridFeature::Align('r')),
            _ => return Outcome::Unknown,
        },
        Prefix::Row => match key {
            'i' => RowAdd,
            'd' => RowDelete,
            'c' => RowCopy,
            's' => RowSwap,
            'a' => Grid(GridFeature::HlineAbove(true)),
            'e' => Grid(GridFeature::HlineAbove(false)),
            'z' => Grid(GridFeature::HlineBelow(true)),
            'x' => Grid(GridFeature::HlineBelow(false)),
            't' => Grid(GridFeature::Valign('t')),
            'm' => Grid(GridFeature::Valign('c')),
            'b' => Grid(GridFeature::Valign('b')),
            _ => return Outcome::Unknown,
        },
        Prefix::Limits => match key {
            'l' => LimitsSet(Some(true)),
            'n' => LimitsSet(Some(false)),
            ' ' => LimitsSet(None),
            _ => return Outcome::Unknown,
        },
        Prefix::Font => match key {
            'b' => Insert("boldsymbol"),
            'c' => Insert("mathbb"),
            'e' => Insert("mathcal"),
            'r' => Insert("mathrm"),
            's' => Insert("mathsf"),
            'u' => Insert("underline"),
            'm' => Insert("text"),
            ' ' => Insert("textnormal"),
            _ => return Outcome::Unknown,
        },
    };
    Outcome::Action(action)
}

/// Title and key list shown while a sequence is in progress.
pub fn hints(prefix: Prefix) -> (&'static str, &'static [(&'static str, &'static str)]) {
    match prefix {
        Prefix::None => ("", &[]),
        Prefix::Math => (
            "Alt+M",
            &[
                ("F", "fraction"), ("S", "square root"), ("R", "root"), ("E", "superscript"),
                ("X", "subscript"), ("U", "sum"), ("I", "integral"), ("Y", "contour integral"),
                ("P", "∂"), ("8", "∞"), ("+", "±"), ("=", "≠"),
                ("( [ { < |", "delimiters"), ("M", "text"), ("D", "inline / display"),
                ("L", "limits"), ("Shift+L …", "set limits"), ("N", "number"), ("Space", "thin space"), ("H", "hat"), ("V", "vector"),
                ("-", "bar"), (".", "dot"), ("\"", "double dot"), ("&", "tilde"),
                ("B", "overline"), ("G …", "Greek letter"), ("T …", "formula type"),
                ("W …", "row"), ("C …", "column"),
            ],
        ),
        Prefix::Greek => (
            "Alt+M G",
            &[
                ("a", "α"), ("b", "β"), ("g", "γ"), ("d", "δ"), ("e", "ϵ"), ("z", "ζ"), ("h", "η"),
                ("v", "θ"), ("i", "ι"), ("k", "κ"), ("l", "λ"), ("m", "μ"), ("n", "ν"), ("x", "ξ"),
                ("p", "π"), ("r", "ρ"), ("s", "σ"), ("t", "τ"), ("u", "υ"), ("f", "ϕ"), ("c", "χ"),
                ("y", "ψ"), ("o", "ω"), ("Shift", "capital or variant"),
            ],
        ),
        Prefix::Mutate => (
            "Alt+M T",
            &[("I", "inline"), ("D", "display"), ("A", "align"), ("G", "gather"), ("M", "multline"), ("E", "eqnarray")],
        ),
        Prefix::Column => {
            (
                "Alt+M C",
                &[
                    ("I", "add column"), ("D", "delete column"), ("C", "copy column"), ("S", "swap with next"),
                    ("A  E", "line on the left: add, remove"), ("Z  X", "line on the right: add, remove"),
                    ("L  M  R", "align left, centre, right"),
                ],
            )
        }
        Prefix::Row => (
            "Alt+M W",
            &[
                ("I", "add row"), ("D", "delete row"), ("C", "copy row"), ("S", "swap with next"),
                ("A  E", "line above: add, remove"), ("Z  X", "line below: add, remove"),
                ("T  M  B", "top, middle or bottom row on the line"),
            ],
        ),
        Prefix::Limits => ("Alt+M Shift+L", &[("L", "above and below"), ("N", "to the side"), ("Space", "default")]),
        Prefix::Font => (
            "Alt+C",
            &[
                ("B", "bold symbol"), ("C", "blackboard"), ("E", "calligraphic"), ("R", "roman"),
                ("S", "sans serif"), ("U", "underline"), ("M", "text"), ("Space", "normal text"),
            ],
        ),
    }
}

/// Every shortcut, for the help window: `(keys, what it does)`.
pub const REFERENCE: &[(&str, &[(&str, &str)])] = &[
    (
        "Typing",
        &[
            ("\\name", "Command or symbol; Tab completes, Space inserts"),
            ("^   _", "Superscript, subscript"),
            ("'", "Prime"),
            ("Space", "Leave the current structure; after a space, widen that space"),
            ("\\{", "A TeX group around the selection; { alone is the visible brace"),
            ("Ctrl+Enter", "Break the line here; a one-line formula becomes an align"),
            ("Ctrl+Space", "Thin space"),
            ("Ctrl+M", "Text inside the formula"),
        ],
    ),
    (
        "Moving and selecting",
        &[
            ("← →", "Move, entering structures"),
            ("Ctrl+← →", "Move by a word: a run of symbols and the operator next to it"),
            ("Ctrl+Alt+Home, Ctrl+Alt+End", "First or last cell of the structure"),
            ("↑ ↓", "Numerator/denominator, scripts, matrix rows"),
            ("Tab, Shift+Tab", "Next or previous cell"),
            ("Home, End", "Start or end of the cell; again: of the row, of the grid, then out of the structure"),
            ("Shift+arrows", "Select"),
            ("Ctrl+A", "Select all"),
        ],
    ),
    (
        "Deleting",
        &[
            ("Backspace, Delete", "Delete; a structure is selected first, then deleted"),
            ("Ctrl+Backspace, Ctrl+Delete", "Delete a whole structure at once"),
            ("Ctrl+K", "Delete the row of a matrix; elsewhere, to the end of the cell"),
            ("Backspace at the front of a cell", "Remove the structure, keep its contents"),
        ],
    ),
    (
        "Structures (Alt+M, then)",
        &[
            ("F   S   R", "Fraction, square root, root with index"),
            ("E   X", "Superscript, subscript"),
            ("U   I   Y", "Sum, integral, contour integral"),
            ("(  [  {  <  |", "Stretchy delimiters around the selection"),
            ("H  V  -  .  \"  &  B", "Hat, vector, bar, dot, double dot, tilde, overline"),
            ("P   8   +   =", "∂, ∞, ±, ≠"),
            ("G then a letter", "Greek letter (Shift for capitals and variants)"),
            ("L", "Cycle limits on the operator to the left"),
            ("M   D", "Text; inline or display"),
            ("T then I D A G M", "Formula type: inline, display, align, gather, multline"),
            ("W then I D C", "Row: add, delete, copy"),
            ("C then I D C", "Column: add, delete, copy"),
        ],
    ),
    (
        "Other",
        &[
            ("Ctrl+Enter", "Break the line at the cursor"),
            ("Delete at the end of a cell", "Join the next cell or row onto this one"),
            ("Alt+M W …,  Alt+M C …", "Rows and columns: add, delete, copy, swap, lines, alignment"),
            ("Ctrl+Shift+M", "Inline or display"),
            ("Ctrl+B, Ctrl+Alt+B, Ctrl+E", "Bold symbol, bold, italic"),
            ("Ctrl+Z, Ctrl+Y", "Undo, redo"),
            ("Ctrl+C, Ctrl+X, Ctrl+V", "Copy, cut and paste LaTeX"),
            ("Ctrl+Shift+C", "Copy the typeset image"),
            ("Ctrl+Shift+L", "Copy the LaTeX of the whole equation"),
            ("Ctrl+S", "Save as PDF"),
            ("Ctrl+O", "Open the equation in a picture"),
            ("Ctrl+ +, Ctrl+ -, Ctrl+0", "Zoom in, out, reset"),
        ],
    ),
];
