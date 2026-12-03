//! Round-trip tests over the equation corpus.

use miktexit_core::model::{Hull, Node};
use miktexit_core::{parse_formula, parse_row, write_formula, write_row};

fn corpus() -> Vec<&'static str> {
    include_str!("corpus.tex")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('%'))
        .collect()
}

/// Writing a parsed formula and parsing it again gives the same tree, and
/// writing that again gives the same text.
#[test]
fn corpus_is_stable_under_round_trip() {
    let mut failures = Vec::new();
    for src in corpus() {
        let first = parse_formula(src);
        let written = write_formula(&first.value);
        let second = parse_formula(&written);
        if first.value != second.value {
            failures.push(format!("tree changed: {src}\n   wrote: {written}"));
            continue;
        }
        let rewritten = write_formula(&second.value);
        if written != rewritten {
            failures.push(format!("text unstable: {src}\n   1: {written}\n   2: {rewritten}"));
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

/// Valid LaTeX in the corpus parses without warnings.
#[test]
fn corpus_parses_without_warnings() {
    let mut failures = Vec::new();
    for src in corpus() {
        let parsed = parse_formula(src);
        if !parsed.warnings.is_empty() {
            failures.push(format!("{src}\n   {:?}", parsed.warnings));
        }
    }
    assert!(failures.is_empty(), "{} with warnings:\n{}", failures.len(), failures.join("\n"));
}

fn rt(src: &str) -> String {
    write_row(&parse_row(src).value)
}

#[test]
fn writer_normal_forms() {
    assert_eq!(rt("x^2"), "x^{2}");
    assert_eq!(rt("x_i^2"), "x_{i}^{2}");
    assert_eq!(rt("x^2_i"), "x_{i}^{2}");
    assert_eq!(rt("\\frac ab"), "\\frac{a}{b}");
    assert_eq!(rt("\\alpha x"), "\\alpha x");
    assert_eq!(rt("\\alpha+x"), "\\alpha+x");
    assert_eq!(rt("\\alpha  \\beta"), "\\alpha\\beta");
    assert_eq!(rt("\\sqrt[3]x"), "\\sqrt[3]{x}");
    assert_eq!(rt("a \\, b"), "a\\,b");
    assert_eq!(rt("{a \\over b}"), "{\\frac{a}{b}}");
    assert_eq!(rt("\\left( x \\right)"), "\\left(x\\right)");
    assert_eq!(rt("\\left\\{ x \\right."), "\\left\\{x\\right.");
    assert_eq!(rt("\\text{a  b}"), "\\text{a  b}");
    assert_eq!(rt("f'"), "f^{\\prime}");
    assert_eq!(rt("f''^2"), "f^{\\prime\\prime2}");
    assert_eq!(rt("\\sin x"), "\\sin x");
    assert_eq!(rt("\\frac{\\pi}2"), "\\frac{\\pi}{2}");
    assert_eq!(rt("x^\\alpha"), "x^{\\alpha}");
    assert_eq!(rt("x^\\frac12"), "x^{\\frac{1}{2}}");
}

#[test]
fn unknown_material_survives() {
    assert_eq!(rt("\\foo{a}{b}"), "\\foo{a}{b}");
    assert_eq!(rt("\\foo x"), "\\foo x");
    assert_eq!(
        rt("\\begin{tikzcd} A \\arrow[r] & B \\end{tikzcd}"),
        "\\begin{tikzcd} A \\arrow[r] & B \\end{tikzcd}"
    );
    assert_eq!(rt("a & b"), "a&b");
}

#[test]
fn broken_input_does_not_lose_text() {
    for src in ["\\frac{a}{", "a}b", "\\left( x", "x^", "\\begin{pmatrix} a & b", "\\right) x", "a \\end{foo} b"] {
        let parsed = parse_row(src);
        assert!(!parsed.warnings.is_empty(), "expected a warning for {src}");
        let out = write_row(&parsed.value);
        for ch in src.chars().filter(|c| c.is_ascii_alphanumeric()) {
            assert!(out.contains(ch), "lost `{ch}` from `{src}` -> `{out}`");
        }
    }
}

#[test]
fn hulls_are_detected() {
    assert_eq!(parse_formula("$x$").value.hull, Hull::Inline);
    assert_eq!(parse_formula("\\(x\\)").value.hull, Hull::Inline);
    assert_eq!(parse_formula("\\[x\\]").value.hull, Hull::Display);
    assert_eq!(parse_formula("$$x$$").value.hull, Hull::Display);
    assert_eq!(parse_formula("x").value.hull, Hull::Display);
    let align = parse_formula("\\begin{align*}a&=b\\\\c&=d\\end{align*}").value;
    assert_eq!(align.hull, Hull::Env("align*".into()));
    assert_eq!((align.grid.nrows(), align.grid.ncols()), (2, 2));
    let alignat = parse_formula("\\begin{alignat}{2}a&=b\\end{alignat}").value;
    assert_eq!(alignat.arg.as_deref(), Some("2"));
}

#[test]
fn grids_have_the_right_shape() {
    let row = parse_row("\\begin{pmatrix}a&b&c\\\\d&e\\end{pmatrix}").value;
    match &row[0] {
        Node::Env { name, grid, .. } => {
            assert_eq!(name, "pmatrix");
            assert_eq!((grid.nrows(), grid.ncols()), (2, 3));
            assert!(grid.rows[1][2].is_empty());
        }
        other => panic!("expected an environment, got {other:?}"),
    }
    // A trailing row separator does not add a row.
    let row = parse_row("\\begin{matrix}a\\\\b\\\\\\end{matrix}").value;
    match &row[0] {
        Node::Env { grid, .. } => assert_eq!(grid.nrows(), 2),
        other => panic!("expected an environment, got {other:?}"),
    }
    assert_eq!(rt("\\begin{matrix}a\\\\[2pt]b\\end{matrix}"), "\\begin{matrix}a\\\\[2pt] b\\end{matrix}");
}
