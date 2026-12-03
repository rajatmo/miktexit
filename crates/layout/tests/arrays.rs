//! Rules in arrays: `|` in the column specification and `\hline`.

use miktexit_core::parse_formula;
use miktexit_layout::{Engine, Item, Layout, MathFont};

fn layout(font: &MathFont, src: &str) -> Layout {
    Engine::new(font, 20.0).layout(&parse_formula(src).value)
}

/// The rules of a layout as (vertical, horizontal) counts.
fn rules(layout: &Layout) -> (usize, usize) {
    let lines = layout.items.iter().filter_map(|it| match it {
        Item::Line { x1, y1, x2, y2, .. } => Some((x1 == x2, y1 == y2)),
        _ => None,
    });
    lines.fold((0, 0), |(v, h), (vertical, horizontal)| (v + usize::from(vertical), h + usize::from(horizontal)))
}

#[test]
fn bars_in_the_column_specification_are_drawn() {
    let font = MathFont::from_tex().expect("math font from TeX");
    let plain = layout(&font, r"\begin{array}{cc}a&b\\c&d\end{array}");
    assert_eq!(rules(&plain), (0, 0));

    let middle = layout(&font, r"\begin{array}{c|c}a&b\\c&d\end{array}");
    assert_eq!(rules(&middle), (1, 0));
    // A rule between columns stands in the gap that is there anyway.
    assert_eq!(middle.w, plain.w);
    // It runs the full height of the array.
    let Some(Item::Line { y1, y2, x1, .. }) = middle.items.iter().find(|it| matches!(it, Item::Line { .. })) else {
        panic!("no rule")
    };
    assert!((y2 - y1 - (middle.h + middle.d)).abs() < 0.01 && *x1 > 0.0 && *x1 < middle.w);

    // Rules at the edges make room for themselves; a double bar is two.
    let boxed = layout(&font, r"\begin{array}{|c||c|}a&b\\c&d\end{array}");
    assert_eq!(rules(&boxed), (4, 0));
    assert!((boxed.w - plain.w - 20.0).abs() < 0.01, "{} vs {}", boxed.w, plain.w);
    // The position argument does not confuse the column specification.
    assert_eq!(rules(&layout(&font, r"\begin{array}[t]{c|c}a&b\end{array}")), (1, 0));
}

#[test]
fn hline_draws_a_rule_above_its_row() {
    let font = MathFont::from_tex().expect("math font from TeX");
    let plain = layout(&font, r"\begin{array}{cc}a&b\\c&d\end{array}");
    let ruled = layout(&font, r"\begin{array}{cc}\hline a&b\\\hline c&d\\\hline\end{array}");
    assert_eq!(rules(&ruled), (0, 3));
    // The last `\hline` stands under the array without adding a row.
    assert!((ruled.h + ruled.d - plain.h - plain.d).abs() < 0.01, "{} vs {}", ruled.h + ruled.d, plain.h + plain.d);
    // The cursor can still go everywhere.
    assert!(ruled.rows.len() >= 4);
}
