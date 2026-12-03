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

pub(super) const FONTS: &[Tool] = &[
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
        Slot::Many { icon: "\\mathbf{B}", tip: "Fonts and text", items: FONTS },
    ],
];

/// Sections of the symbol panel.
pub(super) const SECTIONS: &[&str] = &["Greek", "Operators", "Relations", "Arrows", "Big operators", "Other", "Functions"];
