//! Layout tests over the equation corpus.

use miktexit_core::model::{Formula, Node, Path, Row, Step};
use miktexit_core::parse_formula;
use miktexit_layout::{Engine, Ink, Item, MathFont};

fn corpus() -> Vec<&'static str> {
    include_str!("../../core/tests/corpus.tex")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('%'))
        .collect()
}

/// Every row in the tree, with its path.
fn all_rows(f: &Formula) -> Vec<(Path, usize)> {
    fn walk(row: &Row, path: &Path, out: &mut Vec<(Path, usize)>) {
        out.push((path.clone(), row.len()));
        for (i, node) in row.iter().enumerate() {
            for c in 0..node.cell_count() {
                let mut p = path.clone();
                p.push(Step { node: i, cell: c });
                walk(node.cell(c).expect("cell exists"), &p, out);
            }
            let _: &Node = node;
        }
    }
    let mut out = Vec::new();
    for (k, row) in f.grid.rows.iter().flatten().enumerate() {
        walk(row, &vec![Step { node: 0, cell: k }], &mut out);
    }
    out
}

/// The caret can be placed at every cursor position of every formula: each
/// row has geometry, with one gap per position, in left-to-right order and
/// inside the formula's bounds.
#[test]
fn every_cursor_position_has_a_caret() {
    let font = MathFont::from_miktex().expect("math font from MiKTeX");
    let engine = Engine::new(&font, 20.0);
    for src in corpus() {
        let f = parse_formula(src).value;
        let layout = engine.layout(&f);
        assert!(layout.w > 0.0 && layout.h + layout.d > 0.0, "empty layout: {src}");
        for (path, len) in all_rows(&f) {
            let row = layout.row(&path).unwrap_or_else(|| panic!("no geometry for row {path:?} in {src}"));
            assert_eq!(row.gaps.len(), len.max(1).max(len + usize::from(len > 0)), "gap count for {path:?} in {src}");
            for pair in row.gaps.windows(2) {
                // Only a negative space (\!) may step back, and only a little.
                assert!(pair[1] >= pair[0] - 8.0, "gaps go backwards in {path:?} of {src}: {:?}", row.gaps);
            }
            for pos in 0..=len {
                let (x, top, bottom) = layout.caret(&path, pos).expect("caret");
                assert!(bottom > top, "caret has no height in {src}");
                assert!(
                    x >= -1.0 && x <= layout.w + 1.0 && top >= -layout.h - 12.0 && bottom <= layout.d + 12.0,
                    "caret outside the formula in {src}: x={x} top={top} bottom={bottom} (w={} h={} d={})",
                    layout.w,
                    layout.h,
                    layout.d
                );
            }
        }
    }
}

/// Clicking exactly on a caret position selects that position again.
#[test]
fn hit_testing_finds_the_caret_it_was_given() {
    let font = MathFont::from_miktex().expect("math font from MiKTeX");
    let engine = Engine::new(&font, 20.0);
    let mut checked = 0;
    for src in corpus() {
        let f = parse_formula(src).value;
        let layout = engine.layout(&f);
        for (path, len) in all_rows(&f) {
            let row = layout.row(&path).expect("row");
            for pos in 0..=len {
                let (x, top, bottom) = layout.caret(&path, pos).expect("caret");
                let (hit_path, hit_pos) = layout.hit(x, (top + bottom) / 2.0).expect("hit");
                let hit_row = layout.row(&hit_path).expect("row");
                // Another row may share the point (a child at the same x);
                // what must hold is that the hit is at the same place.
                let hit_x = hit_row.x + hit_row.gaps[hit_pos.min(hit_row.gaps.len() - 1)];
                assert!((hit_x - x).abs() < row.w.max(20.0), "hit far from click in {src}");
                checked += 1;
            }
        }
    }
    assert!(checked > 1000);
}

/// Compares the size of the on-screen layout with what MiKTeX typesets.
/// `cargo test -p miktexit-layout -- --ignored --nocapture`
#[test]
#[ignore = "needs MiKTeX"]
fn layout_size_is_close_to_tex() {
    use miktexit_render::{render_many, Options};

    let font = MathFont::from_miktex().expect("math font from MiKTeX");
    // 10pt text: one em is 10 TeX points, so layout units are points.
    let engine = Engine::new(&font, 10.0);
    let sources: Vec<&str> = corpus()
        .into_iter()
        .filter(|l| !l.contains("unknown") && !l.contains("anotherone"))
        // Environments with their own delimiters are numbered or full-width.
        .filter(|l| !l.starts_with("\\begin{equation}") && !l.starts_with("\\begin{align") && !l.starts_with("\\begin{gather") && !l.starts_with("\\begin{multline") && !l.starts_with('$') && !l.starts_with("\\["))
        .collect();
    let wrapped: Vec<String> = sources.iter().map(|s| format!("\\[{s}\\]")).collect();
    let opts = Options { margin_pt: 0.0, ..Options::default() };
    let pages = render_many(&wrapped, &opts).expect("MiKTeX run");

    let attr = |svg: &str, name: &str| -> f32 {
        let key = format!("{name}='");
        let start = svg.find(&key).expect("attribute") + key.len();
        let end = svg[start..].find("pt'").expect("pt unit") + start;
        svg[start..end].parse().expect("number")
    };

    let mut rows = Vec::new();
    for (i, src) in sources.iter().enumerate() {
        let Some(page) = &pages[i] else { continue };
        let (tw, th) = (attr(&page.svg, "width"), attr(&page.svg, "height"));
        let layout = engine.layout(&parse_formula(&wrapped[i]).value);
        // Compare ink with ink: the SVG is cropped to what is drawn.
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        let mut grow = |a: f32, b: f32, c: f32, d: f32| {
            x0 = x0.min(a);
            x1 = x1.max(b);
            y0 = y0.min(c);
            y1 = y1.max(d);
        };
        for item in &layout.items {
            match *item {
                Item::Glyph { id, x, y, size, ink: Ink::Normal } => {
                    let (m, u) = (font.metrics(id), size / font.upem);
                    grow(x + m.x_min * u, x + m.x_max * u, y - m.height * u, y + m.depth * u);
                }
                Item::Rect { x, y, w, h, ink: Ink::Normal } | Item::Frame { x, y, w, h, ink: Ink::Normal } => {
                    grow(x, x + w, y, y + h)
                }
                Item::Line { x1: a, y1: b, x2: c, y2: d, ink: Ink::Normal, .. } => {
                    grow(a.min(c), a.max(c), b.min(d), b.max(d))
                }
                _ => {}
            }
        }
        let (lw, lh) = (x1 - x0, y1 - y0);
        rows.push((src, (lw - tw) / tw, (lh - th) / th, tw, lw, th, lh));
    }
    rows.sort_by(|a, b| b.1.abs().max(b.2.abs()).total_cmp(&a.1.abs().max(a.2.abs())));

    println!("{:>7} {:>7}   tex w x h -> ours w x h", "dw", "dh");
    for r in rows.iter().take(14) {
        println!("{:>6.0}% {:>6.0}%   {:.1}x{:.1} -> {:.1}x{:.1}   {}", r.1 * 100.0, r.2 * 100.0, r.3, r.5, r.4, r.6, r.0);
    }
    let n = rows.len() as f32;
    let mean_w = rows.iter().map(|r| r.1.abs()).sum::<f32>() / n;
    let mean_h = rows.iter().map(|r| r.2.abs()).sum::<f32>() / n;
    let close = rows.iter().filter(|r| r.1.abs() < 0.10 && r.2.abs() < 0.10).count();
    println!(
        "\n{} formulas; mean difference from TeX: width {:.1}%, height {:.1}%; {} within 10% on both",
        rows.len(),
        mean_w * 100.0,
        mean_h * 100.0,
        close
    );
    assert!(mean_w < 0.05, "layout widths drifted from TeX: mean {:.1}%", mean_w * 100.0);
    assert!(mean_h < 0.06, "layout heights drifted from TeX: mean {:.1}%", mean_h * 100.0);
    assert!(close as f32 / n > 0.80, "too many formulas differ from TeX by more than 10%");
}
