//! Renders every corpus equation with the on-screen layout engine into one
//! tall PNG, for checking the layout by eye.
//!
//! `cargo run -p miktexit-layout --example sheet -- out.png [first] [count]`

use miktexit_core::parse_formula;
use miktexit_layout::raster::{draw, Palette};
use miktexit_layout::{Engine, MathFont};
use tiny_skia::{Color, Pixmap};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "sheet.png".into());
    let first: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let count: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);

    let font = MathFont::from_miktex().expect("math font");
    let engine = Engine::new(&font, 26.0);
    let corpus: Vec<&str> = include_str!("../../core/tests/corpus.tex")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('%'))
        .skip(first)
        .take(count)
        .collect();

    let layouts: Vec<_> = corpus.iter().map(|src| engine.layout(&parse_formula(src).value)).collect();
    let columns = 3usize;
    let col_w = 470.0f32;
    let pad = 14.0f32;
    // Lay the formulas out in rows of `columns`.
    let mut row_heights = Vec::new();
    for chunk in layouts.chunks(columns) {
        row_heights.push(chunk.iter().map(|l| l.h + l.d).fold(0.0f32, f32::max) + 2.0 * pad);
    }
    let height: f32 = row_heights.iter().sum();
    let mut pixmap = Pixmap::new((col_w * columns as f32) as u32, height.ceil() as u32).expect("size");
    pixmap.fill(Color::WHITE);

    let mut y = 0.0;
    for (r, chunk) in layouts.chunks(columns).enumerate() {
        let max_h = chunk.iter().map(|l| l.h).fold(0.0f32, f32::max);
        for (c, l) in chunk.iter().enumerate() {
            draw(&mut pixmap, l, &font, c as f32 * col_w + pad, y + pad + max_h, &Palette::LIGHT);
        }
        y += row_heights[r];
    }
    pixmap.save_png(&out).expect("write png");
    println!("{} formulas -> {out}", layouts.len());
}
