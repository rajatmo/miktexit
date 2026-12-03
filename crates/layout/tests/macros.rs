//! The user's macros are drawn as what they expand to.

use miktexit_core::model::{Formula, Path, Row, Step};
use miktexit_core::{parse_formula_with, Macros};
use miktexit_layout::{Engine, Ink, Item, Layout, MathFont};

const PREAMBLE: &str = r"\newcommand{\R}{\mathbb{R}}
\newcommand{\norm}[1]{\left\lVert #1\right\rVert}
\newcommand{\pair}[2]{(#1,#2)}
\newcommand{\pow}[2][2]{#2^{#1}}
\newcommand{\twice}[1]{#1+#1}
\newcommand{\drop}[2]{#1}
\newcommand{\dnorm}[1]{\norm{\norm{#1}}}
\newcommand{\loop}{x\loop}
\DeclareMathOperator*{\argmax}{arg\,max}
\def\ip(#1,#2){\langle #1,#2\rangle}
\let\half\frac";

fn all_rows(f: &Formula) -> Vec<(Path, usize)> {
    fn walk(row: &Row, path: &Path, out: &mut Vec<(Path, usize)>) {
        out.push((path.clone(), row.len()));
        for (i, node) in row.iter().enumerate() {
            for c in 0..node.cell_count() {
                let mut p = path.clone();
                p.push(Step { node: i, cell: c });
                walk(node.cell(c).expect("cell exists"), &p, out);
            }
        }
    }
    let mut out = Vec::new();
    for (k, row) in f.grid.rows.iter().flatten().enumerate() {
        walk(row, &vec![Step { node: 0, cell: k }], &mut out);
    }
    out
}

fn unknown_ink(layout: &Layout) -> bool {
    layout.items.iter().any(|it| {
        matches!(
            it,
            Item::Glyph { ink: Ink::Unknown, .. }
                | Item::Rect { ink: Ink::Unknown, .. }
                | Item::Line { ink: Ink::Unknown, .. }
                | Item::Frame { ink: Ink::Unknown, .. }
        )
    })
}

struct Fixture {
    font: MathFont,
    macros: Macros,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture { font: MathFont::from_tex().expect("math font from MiKTeX"), macros: Macros::parse(PREAMBLE) }
    }

    fn with(&self, src: &str) -> (Formula, Layout) {
        let f = parse_formula_with(src, &self.macros).value;
        let layout = Engine::new(&self.font, 20.0).with_macros(&self.macros).layout(&f);
        (f, layout)
    }

    fn width(&self, src: &str) -> f32 {
        self.with(src).1.w
    }
}

#[test]
fn a_macro_is_drawn_as_its_expansion() {
    let fx = Fixture::new();
    for (used, written_out) in [
        (r"x\in\R", r"x\in\mathbb{R}"),
        (r"\norm{x}+1", r"\left\lVert x\right\rVert+1"),
        (r"\pair{a}{b}", r"{(a,b)}"),
        (r"\pow{x}", r"{x^{2}}"),
        (r"\pow[n]{x}", r"{x^{n}}"),
        (r"\dnorm{y}", r"\left\lVert \left\lVert y\right\rVert\right\rVert"),
        (r"\ip(a,b)", r"{\langle a,b\rangle}"),
        (r"\half{1}{2}", r"\frac{1}{2}"),
    ] {
        let (_, layout) = fx.with(used);
        assert!(!unknown_ink(&layout), "{used} is drawn as an unknown command");
        let (a, b) = (layout.w, fx.width(written_out));
        assert!((a - b).abs() < 0.01, "{used} is {a} wide, {written_out} is {b}");
    }
    // Without the macros the same source is an unknown command.
    let plain = Engine::new(&fx.font, 20.0).layout(&parse_formula_with(r"\norm{x}", &Macros::none()).value);
    assert!(unknown_ink(&plain));
}

#[test]
fn the_cursor_can_go_into_every_argument() {
    let fx = Fixture::new();
    for src in [
        r"\norm{x}",
        r"\norm{}",
        r"\pair{a}{\frac{b}{c}}",
        r"\pow[n]{x}",
        r"\pow{x}",
        r"\twice{ab}",
        r"\drop{a}{b}",
        r"\dnorm{\norm{y}_2}",
        r"\sum_{i}\pair{x_i}{\norm{y}}",
        r"\ip(x,\norm{y})",
        r"\ip(,)",
        r"\half{\ip(a,b)}{2}",
    ] {
        let (f, layout) = fx.with(src);
        let rows = all_rows(&f);
        // Rows drawn only as part of an expansion are not offered to the cursor.
        assert_eq!(layout.rows.len(), rows.len(), "rows of {src}");
        for (path, len) in rows {
            let row = layout.row(&path).unwrap_or_else(|| panic!("no geometry for row {path:?} in {src}"));
            assert_eq!(row.gaps.len(), len + 1, "gaps in {src}");
            for pos in 0..=len {
                let (x, top, bottom) = layout.caret(&path, pos).expect("caret");
                assert!(bottom > top && x >= -1.0 && x <= layout.w + 1.0, "caret outside {src}");
            }
        }
    }
}

#[test]
fn a_macro_defined_by_itself_does_not_hang() {
    let fx = Fixture::new();
    let (_, layout) = fx.with(r"a\loop b");
    assert!(layout.w > 0.0 && unknown_ink(&layout));
}

#[test]
fn an_operator_takes_limits_in_a_display() {
    let fx = Fixture::new();
    let (_, under) = fx.with(r"\argmax_{x}");
    let (_, beside) = fx.with(r"$\argmax_{x}$");
    assert!(under.d > beside.d, "the subscript should go below in a display");
}
