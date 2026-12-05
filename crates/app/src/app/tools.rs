//! The toolbar's contents, as data.

use crate::keys::Action;

/// Something a toolbar button or menu entry does. The icon is a formula
/// drawn by the editor's own layout engine.
pub(super) struct Tool {
    pub(super) icon: &'static str,
    pub(super) tip: &'static str,
    pub(super) keys: &'static str,
    pub(super) action: Action,
}

pub(super) const fn tool(icon: &'static str, tip: &'static str, keys: &'static str, action: Action) -> Tool {
    Tool { icon, tip, keys, action }
}

/// A place on the toolbar: one tool, or a dropdown of several.
pub(super) enum Slot {
    One(Tool),
    Many { icon: &'static str, tip: &'static str, items: &'static [Tool] },
}

pub(super) const DELIMITERS: &[Tool] = &[
    tool("|a|", "Bars", "Alt+M |", Action::Delims("|", "|")),
    tool("\\langle a\\rangle", "Angle brackets", "Alt+M <", Action::Delims("\\langle", "\\rangle")),
    tool("\\lfloor a\\rfloor", "Floor", "", Action::Delims("\\lfloor", "\\rfloor")),
    tool("\\lceil a\\rceil", "Ceiling", "", Action::Delims("\\lceil", "\\rceil")),
    tool("\\|a\\|", "Norm", "", Action::Delims("\\|", "\\|")),
    tool("\\bigl(a\\bigr]", "Any pair, any size…", "", Action::DelimiterDialog),
];

pub(super) const MATRICES: &[Tool] = &[
    tool("\\left(\\begin{smallmatrix}a&b\\\\c&d\\end{smallmatrix}\\right)", "Matrix in parentheses", "\\pmatrix", Action::Insert("pmatrix")),
    tool("\\left[\\begin{smallmatrix}a&b\\\\c&d\\end{smallmatrix}\\right]", "Matrix in brackets", "\\bmatrix", Action::Insert("bmatrix")),
    tool("\\left|\\begin{smallmatrix}a&b\\\\c&d\\end{smallmatrix}\\right|", "Determinant", "\\vmatrix", Action::Insert("vmatrix")),
    tool("\\begin{smallmatrix}a&b\\\\c&d\\end{smallmatrix}", "Plain matrix", "\\matrix", Action::Insert("matrix")),
    tool("\\begin{smallmatrix}a&=b\\\\c&=d\\end{smallmatrix}", "Aligned lines", "\\aligned", Action::Insert("aligned")),
    tool(
        "\\left[\\begin{smallmatrix}\\cdot&\\cdot&\\cdot\\\\\\cdot&\\cdot&\\cdot\\end{smallmatrix}\\right]",
        "Any size and kind…",
        "",
        Action::MatrixDialog,
    ),
];

pub(super) const ACCENTS: &[Tool] = &[
    tool("\\hat{a}", "Hat", "Alt+M H", Action::Insert("hat")),
    tool("\\vec{a}", "Vector", "Alt+M V", Action::Insert("vec")),
    tool("\\bar{a}", "Bar", "Alt+M -", Action::Insert("bar")),
    tool("\\dot{a}", "Dot", "Alt+M .", Action::Insert("dot")),
    tool("\\ddot{a}", "Double dot", "Alt+M \"", Action::Insert("ddot")),
    tool("\\tilde{a}", "Tilde", "Alt+M &", Action::Insert("tilde")),
    tool("\\overline{ab}", "Overline", "Alt+M B", Action::Insert("overline")),
    tool("\\underline{ab}", "Underline", "Alt+M _", Action::Insert("underline")),
    tool("\\overbrace{ab}", "Brace above", "\\overbrace", Action::Insert("overbrace")),
    tool("\\underbrace{ab}", "Brace below", "\\underbrace", Action::Insert("underbrace")),
];

pub(super) const MORE_DECORATIONS: &[Tool] = &[
    tool("\\widehat{ab}", "Wide hat", "\\widehat", Action::Insert("widehat")),
    tool("\\widetilde{ab}", "Wide tilde", "\\widetilde", Action::Insert("widetilde")),
    tool("\\acute{a}", "Acute", "Alt+M /", Action::Insert("acute")),
    tool("\\grave{a}", "Grave", "Alt+M \\", Action::Insert("grave")),
    tool("\\check{a}", "Check", "Alt+M Shift+V", Action::Insert("check")),
    tool("\\breve{a}", "Breve", "Alt+M Shift+U", Action::Insert("breve")),
    tool("\\mathring{a}", "Ring", "\\mathring", Action::Insert("mathring")),
    tool("\\overrightarrow{ab}", "Arrow above, to the right", "\\overrightarrow", Action::Insert("overrightarrow")),
    tool("\\overleftarrow{ab}", "Arrow above, to the left", "\\overleftarrow", Action::Insert("overleftarrow")),
    tool("\\cancel{a}", "Struck through", "\\cancel", Action::Insert("cancel")),
    tool("\\overset{a}{b}", "Something above", "\\overset", Action::Insert("overset")),
    tool("\\underset{a}{b}", "Something below", "\\underset", Action::Insert("underset")),
    tool("\\boxed{a}", "Boxed", "\\boxed", Action::Insert("boxed")),
];

pub(super) const FRACTIONS: &[Tool] = &[
    tool("\\dfrac{a}{b}", "Fraction, display size", "\\dfrac", Action::Insert("dfrac")),
    tool("\\tfrac{a}{b}", "Fraction, text size", "\\tfrac", Action::Insert("tfrac")),
    tool("\\cfrac{a}{b}", "Continued fraction", "\\cfrac", Action::Insert("cfrac")),
    tool("\\binom{a}{b}", "Binomial", "\\binom", Action::Insert("binom")),
    tool("\\dbinom{a}{b}", "Binomial, display size", "\\dbinom", Action::Insert("dbinom")),
    tool("\\tbinom{a}{b}", "Binomial, text size", "\\tbinom", Action::Insert("tbinom")),
];

pub(super) const SPACES: &[Tool] = &[
    tool("a\\,b", "Thin space", "Ctrl+Space", Action::Insert(",")),
    tool("a\\:b", "Medium space", "\\:", Action::Insert(":")),
    tool("a\\;b", "Thick space", "\\;", Action::Insert(";")),
    tool("a\\quad b", "Quad", "\\quad", Action::Insert("quad")),
    tool("a\\qquad b", "Double quad", "\\qquad", Action::Insert("qquad")),
    tool("a\\ b", "Normal space", "Ctrl+Alt+Space", Action::Insert(" ")),
    tool("a\\!b", "Negative thin space", "\\!", Action::Insert("!")),
    tool("a\\phantom{b}c", "Phantom: the room of something, unseen", "\\phantom", Action::Insert("phantom")),
    tool("a\\hphantom{b}c", "Phantom: its width only", "\\hphantom", Action::Insert("hphantom")),
    tool("\\vphantom{b}a", "Phantom: its height only", "\\vphantom", Action::Insert("vphantom")),
    tool("\\smash{b}", "Smash: seen, but taking no height", "\\smash", Action::Insert("smash")),
];

pub(super) const STYLES: &[Tool] = &[
    tool("\\displaystyle\\sum", "Display style from here on", "\\displaystyle", Action::Insert("displaystyle")),
    tool("\\textstyle\\sum", "Text style from here on", "\\textstyle", Action::Insert("textstyle")),
    tool("\\scriptstyle\\sum", "Script style from here on", "\\scriptstyle", Action::Insert("scriptstyle")),
    tool(
        "\\scriptscriptstyle\\sum",
        "Second-order script style from here on",
        "\\scriptscriptstyle",
        Action::Insert("scriptscriptstyle"),
    ),
    tool("a\\mathrel{R}b", "Treat as a relation", "\\mathrel", Action::Insert("mathrel")),
    tool("a\\mathbin{B}b", "Treat as a binary operator", "\\mathbin", Action::Insert("mathbin")),
    tool("\\mathop{O}a", "Treat as a large operator", "\\mathop", Action::Insert("mathop")),
    tool("a\\mathord{+}b", "Treat as an ordinary symbol", "\\mathord", Action::Insert("mathord")),
];

pub(super) const FONTS: &[Tool] = &[
    tool("\\boldsymbol{\\alpha}", "Bold symbol", "Ctrl+B", Action::Insert("boldsymbol")),
    tool("\\mathsf{S}", "Sans serif", "Alt+C S", Action::Insert("mathsf")),
    tool("\\mathit{I}", "Italic", "\\mathit", Action::Insert("mathit")),
    tool("\\mathtt{T}", "Typewriter", "Ctrl+Shift+P", Action::Insert("mathtt")),
    tool("\\mathscr{S}", "Script", "\\mathscr", Action::Insert("mathscr")),
    tool("\\mathbf{B}", "Bold", "Ctrl+Alt+B", Action::Insert("mathbf")),
    tool("\\mathbb{R}", "Blackboard bold", "\\mathbb", Action::Insert("mathbb")),
    tool("\\mathcal{L}", "Calligraphic", "\\mathcal", Action::Insert("mathcal")),
    tool("\\mathfrak{g}", "Fraktur", "\\mathfrak", Action::Insert("mathfrak")),
    tool("\\mathrm{R}", "Upright", "\\mathrm", Action::Insert("mathrm")),
    tool("\\mathrm{Tt}", "Text", "Ctrl+M", Action::Insert("text")),
];

pub(super) const BAR: &[&[Slot]] = &[
    &[
        Slot::One(tool("\\dfrac{a}{b}", "Fraction", "Alt+M F", Action::Insert("frac"))),
        Slot::One(tool("\\sqrt{a}", "Square root", "Alt+M S", Action::Insert("sqrt"))),
        Slot::One(tool("\\sqrt[n]{a}", "Root", "Alt+M R", Action::Root)),
        Slot::One(tool("a^{b}", "Superscript", "^", Action::Type('^'))),
        Slot::One(tool("a_{b}", "Subscript", "_", Action::Type('_'))),
    ],
    &[
        Slot::One(tool("\\textstyle\\sum", "Sum", "Alt+M U", Action::Insert("sum"))),
        Slot::One(tool("\\textstyle\\int", "Integral", "Alt+M I", Action::Insert("int"))),
        Slot::One(tool("\\textstyle\\prod", "Product", "\\prod", Action::Insert("prod"))),
    ],
    &[
        Slot::One(tool("(a)", "Parentheses that grow", "Alt+M (", Action::Delims("(", ")"))),
        Slot::One(tool("[a]", "Brackets that grow", "Alt+M [", Action::Delims("[", "]"))),
        Slot::One(tool("\\{a\\}", "Braces that grow", "Alt+M {", Action::Delims("\\{", "\\}"))),
        Slot::Many { icon: "\\langle a\\rangle", tip: "More delimiters", items: DELIMITERS },
    ],
    &[
        Slot::Many {
            icon: "\\left(\\begin{smallmatrix}a&b\\\\c&d\\end{smallmatrix}\\right)",
            tip: "Matrices",
            items: MATRICES,
        },
        Slot::One(tool(
            "\\left\\{\\begin{smallmatrix}a\\\\b\\end{smallmatrix}\\right.",
            "Cases",
            "\\cases",
            Action::Insert("cases"),
        )),
    ],
    &[
        Slot::Many { icon: "\\hat{a}", tip: "Accents", items: ACCENTS },
        Slot::Many { icon: "\\widehat{ab}", tip: "More decorations", items: MORE_DECORATIONS },
        Slot::Many { icon: "\\mathbf{B}", tip: "Fonts and text", items: FONTS },
    ],
    &[
        Slot::Many { icon: "\\tbinom{a}{b}", tip: "Fraction kinds and binomials", items: FRACTIONS },
        Slot::Many { icon: "a\\sqcup b", tip: "Spaces and phantoms", items: SPACES },
        Slot::Many { icon: "\\mathrm{A}{\\scriptstyle\\mathrm{A}}", tip: "Style and class", items: STYLES },
    ],
];

/// Sections of the symbol panel.
pub(super) const SECTIONS: &[&str] =
    &["Greek", "Operators", "Relations", "Arrows", "Big operators", "Other", "Functions", "wasysym", "stmaryrd"];
