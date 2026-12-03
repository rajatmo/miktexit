//! Matrices, cases and alignments.

use super::*;

impl Engine<'_> {
    pub(super) fn grid_spec(&self, name: &str, arg: Option<&str>, grid: &Grid, ctx: Ctx) -> GridSpec {
        let n = grid.ncols().max(1);
        let uniform = |a: Align, sep: f32| (vec![a; n], vec![sep; n]);
        let pairs = |gap: f32| {
            let aligns = (0..n).map(|c| if c % 2 == 0 { Align::Right } else { Align::Left }).collect();
            let seps = (0..n).map(|c| if c % 2 == 0 { gap } else { 0.0 }).collect();
            (aligns, seps)
        };
        let display = ctx.style == Style::Display;
        let mut rules = vec![0u8; n + 1];
        let (columns, style, left, right, row_gap, relation_columns) = match name {
            "pmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('('), Some(')'), 0.0, false),
            "bmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('['), Some(']'), 0.0, false),
            "Bmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('{'), Some('}'), 0.0, false),
            "vmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('|'), Some('|'), 0.0, false),
            "Vmatrix" => (uniform(Align::Center, 1.0), Style::Text, Some('‖'), Some('‖'), 0.0, false),
            "smallmatrix" => (uniform(Align::Center, 0.5), Style::Script, None, None, 0.0, false),
            "substack" | "subarray" => (uniform(Align::Center, 0.5), Style::Script, None, None, 0.0, false),
            "cases" => (uniform(Align::Left, 1.0), Style::Text, Some('{'), None, 0.0, false),
            "aligned" | "split" | "alignedat" | "align" | "alignat" | "flalign" | "eqnarray" => {
                (pairs(2.0), Style::Display, None, None, 0.3, true)
            }
            "gathered" | "gather" | "multline" => (uniform(Align::Center, 1.0), Style::Display, None, None, 0.3, false),
            "array" => {
                // The column specification is the last braced part of the
                // argument: `{c|c}` or `[t]{c|c}`. A `|` is a vertical rule
                // before the column that follows it.
                let columns = arg.unwrap_or("");
                let columns = &columns[columns.rfind('{').map_or(0, |i| i + 1)..];
                let mut spec: Vec<Align> = Vec::new();
                let mut bars = 0u8;
                for c in columns.chars() {
                    let align = match c {
                        'l' => Align::Left,
                        'c' => Align::Center,
                        'r' => Align::Right,
                        '|' => {
                            bars = bars.saturating_add(1);
                            continue;
                        }
                        _ => continue,
                    };
                    if let Some(slot) = rules.get_mut(spec.len()) {
                        *slot = bars;
                    }
                    bars = 0;
                    spec.push(align);
                }
                rules[spec.len().min(n)] = rules[spec.len().min(n)].max(bars);
                let aligns = (0..n).map(|c| spec.get(c).copied().unwrap_or(Align::Center)).collect();
                ((aligns, vec![1.0; n]), if display { Style::Text } else { ctx.style }, None, None, 0.0, false)
            }
            _ => (uniform(Align::Center, 1.0), Style::Text, None, None, 0.0, false),
        };
        let (aligns, col_sep) = columns;
        GridSpec { aligns, col_sep, style, left, right, row_gap, relation_columns, rules }
    }

    pub(super) fn grid(&self, grid: &Grid, spec: &GridSpec, path: &Path, node: usize, ctx: Ctx) -> Bx {
        let cctx = Ctx { style: spec.style, ..ctx };
        let em = self.size(spec.style);
        let ncols = grid.ncols().max(1);
        let mut cells: Vec<Vec<Bx>> = Vec::new();
        for (r, row) in grid.rows.iter().enumerate() {
            let mut out = Vec::new();
            for (c, cell) in row.iter().enumerate() {
                let p = Self::child(path, node, r * ncols + c);
                let lead = spec.relation_columns && c % 2 == 1;
                out.push(self.row(cell, &p, cctx, lead));
            }
            cells.push(out);
        }

        let mut col_w = vec![0.0f32; ncols];
        for row in &cells {
            for (c, b) in row.iter().enumerate() {
                col_w[c] = col_w[c].max(b.w);
            }
        }
        // Every row is at least a strut high so rows keep an even rhythm.
        // `cases` stretches its rows by 1.2, as LaTeX does.
        let stretch = if spec.left == Some('{') && spec.right.is_none() { 1.2 } else { 1.0 };
        let (strut_h, strut_d) = (em * 0.84 * stretch, em * 0.36 * stretch);
        // `\hline` at the start of a row draws a rule above it. A last
        // row holding nothing else is only there to carry that rule and
        // takes no height.
        let is_hline = |n: &Node| matches!(n, Node::Sym(name) if name == "hline");
        let hlines: Vec<usize> =
            grid.rows.iter().map(|row| row.first().map_or(0, |cell| cell.iter().take_while(|n| is_hline(n)).count())).collect();
        let rule_only = |r: usize| {
            r + 1 == grid.rows.len()
                && r > 0
                && hlines[r] > 0
                && grid.rows[r].iter().enumerate().all(|(c, cell)| if c == 0 { cell.len() == hlines[r] } else { cell.is_empty() })
        };
        let rows_hd: Vec<(f32, f32)> = cells
            .iter()
            .enumerate()
            .map(|(r, row)| {
                if rule_only(r) {
                    return (0.0, 0.0);
                }
                row.iter().fold((strut_h, strut_d), |(h, d), b| (h.max(b.h), d.max(b.d)))
            })
            .collect();
        let gaps = (0..rows_hd.len()).filter(|&r| r > 0 && !rule_only(r)).count();
        let total: f32 = rows_hd.iter().map(|(h, d)| h + d).sum::<f32>() + spec.row_gap * em * gaps as f32;

        let axis = self.axis(ctx.style);
        let mut inner = Bx { h: total / 2.0 + axis, d: total / 2.0 - axis, ..Bx::default() };
        let mut col_x = vec![0.0f32; ncols];
        // A rule at an outer edge stands half a column gap from the cells.
        let edge = em * 0.5;
        let rule = (em * 0.04).max(1.0);
        let bars = |c: usize| spec.rules.get(c).copied().unwrap_or(0);
        let mut x = if bars(0) > 0 { edge } else { 0.0 };
        let mut rule_x: Vec<(f32, u8)> = if bars(0) > 0 { vec![(rule / 2.0, bars(0))] } else { Vec::new() };
        for c in 0..ncols {
            if c > 0 {
                if bars(c) > 0 {
                    rule_x.push((x + spec.col_sep[c] * em / 2.0, bars(c)));
                }
                x += spec.col_sep[c] * em;
            }
            col_x[c] = x;
            x += col_w[c];
        }
        if bars(ncols) > 0 {
            x += edge;
            rule_x.push((x - rule / 2.0, bars(ncols)));
        }
        inner.w = x;
        for (at, count) in rule_x {
            // Two rules stand 0.2 em apart, centred on the place of one.
            for k in 0..count.min(2) {
                let dx = if count > 1 { (k as f32 - 0.5) * em * 0.2 } else { 0.0 };
                inner.items.push(Item::Line { x1: at + dx, y1: -inner.h, x2: at + dx, y2: inner.d, width: rule, ink: Ink::Normal });
            }
        }

        let mut y = -inner.h;
        for (r, row) in cells.into_iter().enumerate() {
            let (h, d) = rows_hd[r];
            if r > 0 && !rule_only(r) {
                y += spec.row_gap * em;
            }
            for k in 0..hlines[r].min(2) {
                let at = y + k as f32 * em * 0.2;
                inner.items.push(Item::Line { x1: 0.0, y1: at, x2: inner.w, y2: at, width: rule, ink: Ink::Normal });
            }
            let baseline = y + h;
            for (c, b) in row.into_iter().enumerate() {
                let dx = match spec.aligns[c] {
                    Align::Left => 0.0,
                    Align::Center => (col_w[c] - b.w) / 2.0,
                    Align::Right => col_w[c] - b.w,
                };
                inner.place(b, col_x[c] + dx, baseline);
            }
            y = baseline + d;
        }

        if spec.left.is_some() || spec.right.is_some() {
            self.delimited(inner, spec.left, spec.right, ctx.style)
        } else {
            inner
        }
    }
}
