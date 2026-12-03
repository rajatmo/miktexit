//! Commands with arguments: fractions, roots, accents, fonts and the rest.

use super::*;

impl Engine<'_> {
    pub(super) fn command(&self, name: &str, opt: Option<&Row>, args: &[Row], path: &Path, i: usize, ctx: Ctx) -> Bx {
        if let Some(bx) = self.macros.and_then(|m| m.get(name)).and_then(|m| self.expand(m, opt, args, path, i, ctx)) {
            return bx;
        }
        // Math inside text is math again, whatever the text's font.
        let ctx = if name == "ensuremath" { Ctx { text: false, variant: Variant::Normal, ..ctx } } else { ctx };
        let Some(cmd) = commands::lookup(name) else {
            return self.text(&format!("\\{name}"), ctx.style, Variant::Roman, Ink::Unknown);
        };
        // Cell numbering: the optional argument, if present, is cell 0.
        let first = usize::from(opt.is_some());
        let cell = |n: usize| Self::child(path, i, first + n);
        let arg = |n: usize, c: Ctx| match args.get(n) {
            Some(r) => self.row(r, &cell(n), c, false),
            None => Bx::empty(),
        };
        let em = self.size(ctx.style);
        let c = self.font.constants();

        match cmd.kind {
            Kind::Frac | Kind::Binom => {
                let fstyle = match name {
                    "dfrac" | "cfrac" | "dbinom" => Style::Display,
                    "tfrac" | "tbinom" => Style::Text,
                    _ => ctx.style,
                };
                let part = if name == "cfrac" { Style::Display } else { fstyle.fraction_part() };
                let pctx = Ctx { style: part, ..ctx };
                let num = arg(0, pctx);
                let den = arg(1, pctx);
                let u = self.u(fstyle);
                let display = fstyle == Style::Display;
                let axis = self.axis(fstyle);
                let rule = cmd.kind == Kind::Frac;
                let v = |a: i16, b: i16| (if display { b } else { a }) as f32 * u;
                let (mut up, mut down, thick);
                if rule {
                    thick = c.fraction_rule_thickness().value as f32 * u;
                    up = v(c.fraction_numerator_shift_up().value, c.fraction_numerator_display_style_shift_up().value);
                    down = v(
                        c.fraction_denominator_shift_down().value,
                        c.fraction_denominator_display_style_shift_down().value,
                    );
                    let gap_n = v(c.fraction_numerator_gap_min().value, c.fraction_num_display_style_gap_min().value);
                    let gap_d =
                        v(c.fraction_denominator_gap_min().value, c.fraction_denom_display_style_gap_min().value);
                    up = up.max(axis + thick / 2.0 + gap_n + num.d);
                    down = down.max(den.h + gap_d - (axis - thick / 2.0));
                } else {
                    thick = 0.0;
                    up = v(c.stack_top_shift_up().value, c.stack_top_display_style_shift_up().value);
                    down = v(c.stack_bottom_shift_down().value, c.stack_bottom_display_style_shift_down().value);
                    let gap = v(c.stack_gap_min().value, c.stack_display_style_gap_min().value);
                    let have = (up - num.d) - (den.h - down);
                    if have < gap {
                        up += (gap - have) / 2.0;
                        down += (gap - have) / 2.0;
                    }
                }
                let pad = self.size(fstyle) * 0.12;
                let inner = num.w.max(den.w);
                let mut out = Bx { w: inner + 2.0 * pad, h: up + num.h, d: down + den.d, ..Bx::default() };
                let (nw, dw) = (num.w, den.w);
                out.place(num, pad + (inner - nw) / 2.0, -up);
                out.place(den, pad + (inner - dw) / 2.0, down);
                if rule {
                    out.items.push(Item::Rect { x: pad, y: -axis - thick / 2.0, w: inner, h: thick, ink: Ink::Normal });
                    out.with_class(Class::Ord)
                } else {
                    self.delimited(out, Some('('), Some(')'), fstyle).with_class(Class::Ord)
                }
            }

            Kind::Sqrt => {
                let body = arg(0, ctx);
                let u = self.u(ctx.style);
                let thick = c.radical_rule_thickness().value as f32 * u;
                let mut gap = if ctx.style == Style::Display {
                    c.radical_display_style_vertical_gap().value as f32 * u
                } else {
                    c.radical_vertical_gap().value as f32 * u
                };
                let extra = c.radical_extra_ascender().value as f32 * u;
                let need = body.h + body.d + gap + thick;
                let surd = self.font.glyph_id('√').unwrap_or(0);
                let s = self.font.stretch(surd, need / u, true);
                let extent = s.extent * u;
                if extent > need {
                    gap += (extent - need) / 2.0;
                }
                let top = -(body.h + gap + thick);
                let mut out = Bx::empty();
                let mut x = 0.0;

                if let Some(deg) = opt {
                    let dctx = Ctx { style: Style::ScriptScript, ..ctx };
                    let d = self.row(deg, &Self::child(path, i, 0), dctx, false);
                    let before = c.radical_kern_before_degree().value as f32 * u;
                    let after = c.radical_kern_after_degree().value as f32 * u;
                    let raise = c.radical_degree_bottom_raise_percent() as f32 / 100.0;
                    let y = top + extent - raise * extent - d.d;
                    out.h = out.h.max(-y + d.h);
                    let dw = d.w;
                    out.place(d, before.max(0.0), y);
                    x = (before + dw + after).max(0.0);
                }

                let (items, rad_w, _) = self.vertical(&s, ctx.style, x, top);
                out.items.extend(items);
                let (bw, bd, bh) = (body.w, body.d, body.h);
                out.items.push(Item::Rect { x: x + rad_w, y: top, w: bw, h: thick, ink: Ink::Normal });
                out.place(body, x + rad_w, 0.0);
                out.w = x + rad_w + bw;
                out.h = out.h.max(bh + gap + thick + extra);
                out.d = bd.max(top + extent);
                out.with_class(Class::Ord)
            }

            Kind::Over => {
                let body = arg(0, ctx);
                let u = self.u(ctx.style);
                let mut out = Bx { w: body.w, h: body.h, d: body.d, ..Bx::default() };
                let (bw, bh, glyph_id) = (body.w, body.h, single_glyph_id(&body));
                let mut class = Class::Ord;
                match name {
                    "overline" => {
                        let gap = c.overbar_vertical_gap().value as f32 * u;
                        let thick = c.overbar_rule_thickness().value as f32 * u;
                        out.items.push(Item::Rect { x: 0.0, y: -(bh + gap + thick), w: bw, h: thick, ink: Ink::Normal });
                        out.h = bh + gap + thick + c.overbar_extra_ascender().value as f32 * u;
                    }
                    "overbrace" | "overrightarrow" | "overleftarrow" | "overleftrightarrow" => {
                        let ch = match name {
                            "overbrace" => '⏞',
                            "overrightarrow" => '→',
                            "overleftarrow" => '←',
                            _ => '↔',
                        };
                        if ch != '⏞' {
                            // Arrow glyphs sit on the axis; lift that above the body.
                            let sstyle = ctx.style.script();
                            let probe = self.arrow(ch, bw, sstyle, 0.0, 0.0);
                            let gap = em * 0.08;
                            let baseline = -(bh + gap + probe.3);
                            let (items, _, ah, _) = self.arrow(ch, bw, sstyle, 0.0, baseline);
                            out.items.extend(items);
                            out.h = -baseline + ah;
                        } else if let Some(id) = self.font.glyph_id(ch) {
                            let s = self.font.stretch(id, bw / u, false);
                            let m = self.font.metrics(s.pieces[0].id);
                            let gap = em * 0.1;
                            let baseline = -(bh + gap) - m.depth * u;
                            let width = s.extent * u;
                            let (items, _) = self.horizontal(&s, ctx.style, (bw - width) / 2.0, baseline);
                            out.items.extend(items);
                            out.h = bh + gap + (m.height + m.depth) * u;
                        }
                        if name == "overbrace" {
                            class = Class::Op;
                            out.limits = true;
                        }
                    }
                    _ => {
                        let (ch, wide) = match name {
                            "hat" => ('\u{0302}', false),
                            "widehat" => ('\u{0302}', true),
                            "tilde" => ('\u{0303}', false),
                            "widetilde" => ('\u{0303}', true),
                            "bar" => ('\u{0304}', false),
                            "vec" => ('\u{20D7}', false),
                            "dot" => ('\u{0307}', false),
                            "ddot" => ('\u{0308}', false),
                            "dddot" => ('\u{20DB}', false),
                            "acute" => ('\u{0301}', false),
                            "grave" => ('\u{0300}', false),
                            "check" => ('\u{030C}', false),
                            "breve" => ('\u{0306}', false),
                            _ => ('\u{030A}', false),
                        };
                        if let Some(id) = self.font.glyph_id(ch) {
                            let s = if wide {
                                self.font.stretch(id, bw / u, false)
                            } else {
                                Stretched { pieces: vec![crate::font::Piece { id, offset: 0.0 }], extent: 0.0 }
                            };
                            let aid = s.pieces[0].id;
                            let m = self.font.metrics(aid);
                            // Where the accent's own centre is, and where the
                            // base wants it (slanted letters lean right).
                            let acc_centre = self.font.accent_attachment(aid).unwrap_or((m.x_min + m.x_max) / 2.0) * u;
                            let base_centre = glyph_id
                                .and_then(|g| self.font.accent_attachment(g))
                                .map_or(bw / 2.0, |a| a * u);
                            let rise = (bh - c.accent_base_height().value as f32 * u).max(0.0);
                            if wide && s.pieces.len() > 1 {
                                let (items, _) = self.horizontal(&s, ctx.style, (bw - s.extent * u) / 2.0, -rise);
                                out.items.extend(items);
                            } else {
                                out.items.push(Item::Glyph {
                                    id: aid,
                                    x: base_centre - acc_centre,
                                    y: -rise,
                                    size: self.size(ctx.style),
                                    ink: Ink::Normal,
                                });
                            }
                            out.h = bh.max(rise + m.height * u);
                        }
                    }
                }
                out.place(body, 0.0, 0.0);
                out.with_class(class)
            }

            Kind::Under => {
                let body = arg(0, ctx);
                let u = self.u(ctx.style);
                let mut out = Bx { w: body.w, h: body.h, d: body.d, ..Bx::default() };
                let (bw, bd) = (body.w, body.d);
                let mut class = Class::Ord;
                if name == "underline" || name == "underbar" {
                    let gap = c.underbar_vertical_gap().value as f32 * u;
                    let thick = c.underbar_rule_thickness().value as f32 * u;
                    out.items.push(Item::Rect { x: 0.0, y: bd + gap, w: bw, h: thick, ink: Ink::Normal });
                    out.d = bd + gap + thick + c.underbar_extra_descender().value as f32 * u;
                } else {
                    let ch = match name {
                        "underbrace" => '⏟',
                        "underleftarrow" => '←',
                        _ => '→',
                    };
                    if let Some(id) = self.font.glyph_id(ch) {
                        let s = self.font.stretch(id, bw / u, false);
                        let m = self.font.metrics(s.pieces[0].id);
                        let gap = em * 0.1;
                        let baseline = bd + gap + m.height * u;
                        let width = s.extent * u;
                        let (items, _) = self.horizontal(&s, ctx.style, (bw - width) / 2.0, baseline);
                        out.items.extend(items);
                        out.d = bd + gap + (m.height + m.depth) * u;
                    }
                    if name == "underbrace" {
                        class = Class::Op;
                        out.limits = true;
                    }
                }
                out.place(body, 0.0, 0.0);
                out.with_class(class)
            }

            Kind::Font => {
                let variant = Variant::from_command(name).unwrap_or(ctx.variant);
                let mut bx = arg(0, Ctx { variant, ..ctx });
                bx.limits = false;
                let class = if name.starts_with("operatorname") { Class::Op } else { Class::Ord };
                bx.with_class(class)
            }

            Kind::Overset | Kind::Underset => {
                let small = arg(0, Ctx { style: ctx.style.script(), ..ctx });
                let base = arg(1, ctx);
                let class = if name == "stackrel" { Class::Rel } else { base.class.unwrap_or(Class::Ord) };
                let gap = em * 0.12;
                let w = small.w.max(base.w);
                let mut out = Bx { w, h: base.h, d: base.d, ..Bx::default() };
                let (sw, sh, sd, bw, bh, bd) = (small.w, small.h, small.d, base.w, base.h, base.d);
                out.place(base, (w - bw) / 2.0, 0.0);
                if cmd.kind == Kind::Overset {
                    let y = -(bh + gap + sd);
                    out.h = -y + sh;
                    out.place(small, (w - sw) / 2.0, y);
                } else {
                    let y = bd + gap + sh;
                    out.d = y + sd;
                    out.place(small, (w - sw) / 2.0, y);
                }
                out.with_class(class)
            }

            Kind::XArrow => {
                let sctx = Ctx { style: ctx.style.script(), ..ctx };
                let above = arg(0, sctx);
                let below = opt.map(|r| self.row(r, &Self::child(path, i, 0), sctx, false));
                let u = self.u(ctx.style);
                let ch = if name == "xleftarrow" { '←' } else { '→' };
                let inner = above.w.max(below.as_ref().map_or(0.0, |b| b.w));
                let want = (inner + em * 0.9).max(em * 1.0);
                let mut out = Bx::empty();
                let _ = u;
                let (items, width, ah, ad) = self.arrow(ch, want, ctx.style, 0.0, 0.0);
                out.items.extend(items);
                out.w = width;
                out.h = ah;
                out.d = ad;
                let gap = em * 0.1;
                let (w, ah, ad) = (out.w, out.h, out.d);
                let (aw, abh, abd) = (above.w, above.h, above.d);
                let y = -(ah + gap + abd);
                out.h = -y + abh;
                out.place(above, (w - aw) / 2.0, y);
                if let Some(b) = below {
                    let y = ad + gap + b.h;
                    out.d = y + b.d;
                    let bw = b.w;
                    out.place(b, (w - bw) / 2.0, y);
                }
                out.with_class(Class::Rel)
            }

            Kind::Boxed => {
                let body = arg(0, ctx);
                let pad = em * 0.3;
                let thick = (em * 0.04).max(1.0);
                let mut out = Bx { w: body.w + 2.0 * pad, h: body.h + pad, d: body.d + pad, ..Bx::default() };
                out.items.push(Item::Frame { x: thick / 2.0, y: -out.h, w: out.w - thick, h: out.h + out.d, ink: Ink::Normal });
                out.place(body, pad, 0.0);
                out.with_class(Class::Ord)
            }

            Kind::Phantom => arg(0, ctx).dim().with_class(Class::Ord),

            Kind::Cancel => {
                let body = arg(0, ctx);
                let mut out = Bx { w: body.w, h: body.h, d: body.d, ..Bx::default() };
                let width = (em * 0.04).max(1.0);
                let (w, h, d) = (out.w, out.h, out.d);
                if name != "bcancel" {
                    out.items.push(Item::Line { x1: 0.0, y1: d, x2: w, y2: -h, width, ink: Ink::Normal });
                }
                if name != "cancel" {
                    out.items.push(Item::Line { x1: 0.0, y1: -h, x2: w, y2: d, width, ink: Ink::Normal });
                }
                out.place(body, 0.0, 0.0);
                out.with_class(Class::Ord)
            }

            Kind::Color => {
                // The colour name is shown small and dim so it stays editable.
                let label = arg(0, Ctx { style: Style::ScriptScript, variant: Variant::Roman, text: true }).dim();
                let body = arg(1, ctx);
                let mut out = Bx { h: body.h.max(label.h), d: body.d.max(label.d), ..Bx::default() };
                let lw = label.w + em * 0.1;
                let bw = body.w;
                out.place(label, 0.0, 0.0);
                out.place(body, lw, 0.0);
                out.w = lw + bw;
                out.with_class(Class::Ord)
            }

            Kind::Plain => {
                let class = match name {
                    "mathrel" => Class::Rel,
                    "mathbin" => Class::Bin,
                    "mathop" => Class::Op,
                    "mathopen" => Class::Open,
                    "mathclose" => Class::Close,
                    "mathpunct" => Class::Punct,
                    "mathinner" => Class::Inner,
                    _ => Class::Ord,
                };
                if name == "pmod" {
                    let mut out = self.kern(em * 0.5);
                    {
                        let part = "(mod ";
                        let t = self.text(part, ctx.style, Variant::Roman, Ink::Normal);
                        let (x, w) = (out.w, t.w);
                        out.h = out.h.max(t.h);
                        out.d = out.d.max(t.d);
                        out.place(t, x, 0.0);
                        out.w += w;
                    }
                    let body = arg(0, ctx);
                    let (x, w) = (out.w, body.w);
                    out.h = out.h.max(body.h);
                    out.d = out.d.max(body.d);
                    out.place(body, x, 0.0);
                    out.w += w;
                    let t = self.text(")", ctx.style, Variant::Roman, Ink::Normal);
                    let (x, w) = (out.w, t.w);
                    out.place(t, x, 0.0);
                    out.w += w;
                    return out.with_class(Class::Ord);
                }
                let mut bx = arg(0, ctx);
                bx.limits = name == "mathop" && ctx.style == Style::Display;
                bx.with_class(class)
            }
        }
    }
}
