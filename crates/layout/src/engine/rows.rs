//! A row of nodes: atom spacing, cursor positions, and scripts.

use super::*;

impl Engine<'_> {
    pub(super) fn child(path: &Path, node: usize, cell: usize) -> Path {
        let mut p = path.clone();
        p.push(Step { node, cell });
        p
    }

    /// Lays out a row and records its cursor positions. `lead_ord` puts an
    /// invisible ordinary atom in front (see [`GridSpec::relation_columns`]).
    pub(super) fn row(&self, row: &Row, path: &Path, ctx: Ctx, lead_ord: bool) -> Bx {
        let mut ctx = ctx;
        let mut units: Vec<Bx> = Vec::new();
        // For each node: the unit it belongs to and its offset inside it.
        let mut node_pos: Vec<(usize, f32)> = Vec::with_capacity(row.len());

        for (i, node) in row.iter().enumerate() {
            match node {
                Node::Script { sub, sup } => {
                    // Attach to the nearest preceding unit that is an atom.
                    let k = match units.iter().rposition(|u| u.class.is_some()) {
                        Some(k) => k,
                        None => {
                            units.push(Bx::empty().with_class(Class::Ord));
                            units.len() - 1
                        }
                    };
                    let base = std::mem::take(&mut units[k]);
                    node_pos.push((k, base.w));
                    units[k] = self.scripts(base, sub.as_ref(), sup.as_ref(), path, i, ctx);
                }
                Node::Sym(name) if name == "limits" || name == "nolimits" => {
                    if let Some(last) = units.iter_mut().rev().find(|u| u.class.is_some()) {
                        last.limits = name == "limits";
                    }
                    node_pos.push((units.len(), 0.0));
                    units.push(Bx::empty());
                }
                Node::Sym(name) if style_switch(name).is_some() => {
                    ctx.style = style_switch(name).expect("checked");
                    node_pos.push((units.len(), 0.0));
                    units.push(Bx::empty());
                }
                Node::Sym(name) if is_font_switch(name) => {
                    ctx.variant = Variant::from_command(name).expect("checked");
                    node_pos.push((units.len(), 0.0));
                    units.push(Bx::empty());
                }
                _ => {
                    node_pos.push((units.len(), 0.0));
                    units.push(self.node(node, path, i, ctx));
                }
            }
        }

        // Binary operators in a unary position are ordinary (TeXbook, ch. 18).
        let atoms: Vec<usize> = (0..units.len()).filter(|&k| units[k].class.is_some()).collect();
        let mut classes: Vec<Class> = atoms.iter().map(|&k| units[k].class.expect("atom")).collect();
        for a in 0..classes.len() {
            if classes[a] != Class::Bin {
                continue;
            }
            let prev = if a == 0 { None } else { Some(classes[a - 1]) };
            let prev = if a == 0 && lead_ord { Some(Class::Ord) } else { prev };
            let next = classes.get(a + 1).copied();
            let unary_before =
                matches!(prev, None | Some(Class::Bin | Class::Op | Class::Rel | Class::Open | Class::Punct));
            let unary_after = matches!(next, None | Some(Class::Rel | Class::Close | Class::Punct));
            if unary_before || unary_after {
                classes[a] = Class::Ord;
            }
        }

        let mu = self.size(ctx.style) / 18.0;
        let mut out = Bx::empty();
        let mut unit_x = vec![0.0f32; units.len() + 1];
        let mut prev_class = if lead_ord { Some(Class::Ord) } else { None };
        let mut atom_index = 0;
        let mut x = 0.0f32;
        let mut last_italic = 0.0;
        for (k, unit) in units.into_iter().enumerate() {
            if unit.class.is_some() {
                let class = classes[atom_index];
                atom_index += 1;
                if let Some(p) = prev_class {
                    x += spacing(p, class, ctx.style.is_script()) * mu;
                }
                prev_class = Some(class);
            }
            unit_x[k] = x;
            let (w, h, d) = (unit.w, unit.h, unit.d);
            last_italic = unit.italic;
            out.single_glyph = unit.single_glyph;
            out.limits = unit.limits;
            out.place(unit, x, 0.0);
            x += w;
            out.h = out.h.max(h);
            out.d = out.d.max(d);
        }
        let count = unit_x.len() - 1;
        unit_x[count] = x;
        out.w = x;

        let mut gaps: Vec<f32> = node_pos.iter().map(|&(k, off)| unit_x[k] + off).collect();
        gaps.push(x);

        if row.is_empty() {
            let ph = self.placeholder(ctx.style);
            out.w = ph.w;
            out.h = ph.h;
            out.d = ph.d;
            // The caret sits a third of the way into the placeholder box.
            gaps = vec![ph.w / 3.0];
            out.place(ph, 0.0, 0.0);
        }
        if count != 1 {
            out.single_glyph = false;
            out.limits = false;
            out.italic = 0.0;
        } else {
            out.italic = last_italic;
        }
        out.class = if atoms.len() == 1 { Some(classes[0]) } else { Some(Class::Ord) };

        let s = self.size(ctx.style);
        out.rows.push(RowGeom {
            path: path.clone(),
            x: 0.0,
            y: 0.0,
            gaps,
            w: out.w,
            h: out.h.max(s * 0.74),
            d: out.d.max(s * 0.24),
            size: s,
        });
        out
    }

    /// Attaches sub- and superscripts to `base`.
    pub(super) fn scripts(&self, base: Bx, sub: Option<&Row>, sup: Option<&Row>, path: &Path, node: usize, ctx: Ctx) -> Bx {
        let c = self.font.constants();
        let u = self.u(ctx.style);
        let sctx = Ctx { style: ctx.style.script(), ..ctx };
        // Cell order: subscript first.
        let sub_cell = 0;
        let sup_cell = usize::from(sub.is_some());
        let sub_bx = sub.map(|r| self.row(r, &Self::child(path, node, sub_cell), sctx, false));
        let sup_bx = sup.map(|r| self.row(r, &Self::child(path, node, sup_cell), sctx, false));

        let mut out = Bx { class: base.class, ..Bx::default() };
        let (bw, bh, bd, italic, is_glyph, is_op) =
            (base.w, base.h, base.d, base.italic, base.single_glyph && base.class != Some(Class::Op), base.class == Some(Class::Op));

        if base.limits {
            // Above and below, centred.
            let w = bw.max(sub_bx.as_ref().map_or(0.0, |b| b.w)).max(sup_bx.as_ref().map_or(0.0, |b| b.w));
            out.w = w;
            out.h = bh;
            out.d = bd;
            out.place(base, (w - bw) / 2.0, 0.0);
            if let Some(s) = sup_bx {
                let gap = (c.upper_limit_gap_min().value as f32 * u)
                    .max(c.upper_limit_baseline_rise_min().value as f32 * u - s.d);
                let y = -(bh + gap + s.d);
                out.h = -y + s.h;
                let x = (w - s.w) / 2.0 + italic / 2.0;
                out.place(s, x, y);
            }
            if let Some(s) = sub_bx {
                let gap = (c.lower_limit_gap_min().value as f32 * u)
                    .max(c.lower_limit_baseline_drop_min().value as f32 * u - s.h);
                let y = bd + gap + s.h;
                out.d = y + s.d;
                let x = (w - s.w) / 2.0 - italic / 2.0;
                out.place(s, x, y);
            }
            return out;
        }

        let mut up = 0.0f32;
        let mut down = 0.0f32;
        if let Some(s) = &sup_bx {
            up = (c.superscript_shift_up().value as f32 * u).max(s.d + c.superscript_bottom_min().value as f32 * u);
            if !is_glyph {
                up = up.max(bh - c.superscript_baseline_drop_max().value as f32 * u);
            }
        }
        if let Some(s) = &sub_bx {
            down = (c.subscript_shift_down().value as f32 * u).max(s.h - c.subscript_top_max().value as f32 * u);
            if !is_glyph {
                down = down.max(bd + c.subscript_baseline_drop_min().value as f32 * u);
            }
        }
        if let (Some(p), Some(b)) = (&sup_bx, &sub_bx) {
            let gap = (up - p.d) - (b.h - down);
            let min = c.sub_superscript_gap_min().value as f32 * u;
            if gap < min {
                down += min - gap;
            }
        }

        // The superscript clears the slant of the base; on a large operator
        // the subscript tucks under it instead.
        let (sup_x, sub_x) = if is_op { (bw, bw - italic) } else { (bw + italic, bw) };
        out.h = bh;
        out.d = bd;
        out.place(base, 0.0, 0.0);
        let after = c.space_after_script().value as f32 * u;
        let mut w = bw;
        if let Some(s) = sup_bx {
            out.h = out.h.max(up + s.h);
            w = w.max(sup_x + s.w + after);
            out.place(s, sup_x, -up);
        }
        if let Some(s) = sub_bx {
            out.d = out.d.max(down + s.d);
            w = w.max(sub_x + s.w + after);
            out.place(s, sub_x, down);
        }
        out.w = w;
        out
    }
}
