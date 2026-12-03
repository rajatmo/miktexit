//! Typesets every corpus equation twice with MiKTeX, once from the original
//! source and once from the editor's parse-and-write output, and checks that
//! the two renderings are identical.
//!
//! Needs MiKTeX, so it is ignored by default:
//! `cargo test -p miktexit-render -- --ignored --nocapture`

use miktexit_core::{parse_formula, write_formula};
use miktexit_render::{miktex_version, render_many, Options};

fn has_own_delimiters(src: &str) -> bool {
    const HULLS: &[&str] = &["equation", "align", "align*", "gather", "multline"];
    src.starts_with('$')
        || src.starts_with("\\[")
        || HULLS.iter().any(|h| src.starts_with(&format!("\\begin{{{h}}}")))
}

/// The drawing part of an SVG, without ids that may differ between runs.
fn drawing(svg: &str) -> String {
    svg.lines().filter(|l| !l.starts_with("<!--") && !l.starts_with("<?xml")).collect::<Vec<_>>().join("\n")
}

#[test]
#[ignore = "needs MiKTeX"]
fn corpus_renders_identically_after_round_trip() {
    println!("{}", miktex_version().expect("MiKTeX"));
    let corpus: Vec<&str> = include_str!("../../core/tests/corpus.tex")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('%'))
        // Deliberately undefined commands cannot be typeset.
        .filter(|l| !l.contains("unknown") && !l.contains("anotherone"))
        .collect();

    let original: Vec<String> = corpus
        .iter()
        .map(|s| if has_own_delimiters(s) { s.to_string() } else { format!("\\[{s}\\]") })
        .collect();
    let rewritten: Vec<String> = original.iter().map(|s| write_formula(&parse_formula(s).value)).collect();

    let opts = Options { strict: true, ..Options::default() };
    let a = render_many(&original, &opts).unwrap_or_else(|e| panic!("original corpus failed:\n{e}"));
    let b = render_many(&rewritten, &opts).unwrap_or_else(|e| panic!("rewritten corpus failed:\n{e}"));

    let mut failures = Vec::new();
    for (i, src) in corpus.iter().enumerate() {
        match (&a[i], &b[i]) {
            (Some(x), Some(y)) if drawing(&x.svg) == drawing(&y.svg) => {}
            (Some(_), Some(_)) => failures.push(format!("renders differently: {src}\n   wrote: {}", rewritten[i])),
            _ => failures.push(format!("no output: {src}")),
        }
    }
    println!("{} equations typeset twice, {} mismatches", corpus.len(), failures.len());
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
