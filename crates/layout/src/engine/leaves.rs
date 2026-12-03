//! Single glyphs, text, placeholders, and the glyphs that stretch: delimiters, braces and arrows.

use super::*;

impl Engine<'_> {
    pub(super) fn glyph(&self, id: u16, style: Style, ink: Ink) -> Bx {
        let m = self.font.metrics(id);
        let u = self.u(style);
        Bx {
            w: m.advance * u,
            h: m.height * u,
            d: m.depth * u,
            items: vec![Item::Glyph { id, x: 0.0, y: 0.0, size: self.size(style), ink }],
            italic: m.italic * u,
            single_glyph: true,
            ..Bx::default()
        }
    }

    pub(super) fn char_glyph(&self, ch: char, style: Style, ink: Ink) -> Bx {
        match self.font.glyph_id(ch).or_else(|| self.font.glyph_id('?')) {
            Some(id) => self.glyph(id, style, ink),
            None => Bx::empty(),
        }
    }

    /// Upright running text.
    pub(super) fn text(&self, s: &str, style: Style, variant: Variant, ink: Ink) -> Bx {
        let mut out = Bx::empty();
        let space = self.size(style) * 0.333;
        for ch in s.chars() {
            if ch == ' ' {
                out.w += space;
                continue;
            }
            let g = self.char_glyph(map_char(ch, variant), style, ink);
            let (w, h, d) = (g.w, g.h, g.d);
            let x = out.w;
            out.place(g, x, 0.0);
            out.w += w;
            out.h = out.h.max(h);
            out.d = out.d.max(d);
        }
        out
    }

    pub(super) fn placeholder(&self, style: Style) -> Bx {
        let s = self.size(style);
        let (w, h) = (s * 0.5, s * 0.62);
        Bx {
            w: w + s * 0.08,
            h,
            d: 0.0,
            items: vec![Item::Frame { x: s * 0.04, y: -h, w, h, ink: Ink::Dim }],
            ..Bx::default()
        }
    }

    pub(super) fn kern(&self, w: f32) -> Bx {
        Bx { w, ..Bx::default() }
    }

    // ---- stretchy glyphs --------------------------------------------------

    /// Places a vertically stretched glyph with its top at `top`. Returns
    /// the items' box: width, and extent in pixels.
    pub(super) fn vertical(&self, s: &Stretched, style: Style, x: f32, top: f32) -> (Vec<Item>, f32, f32) {
        let u = self.u(style);
        let extent = s.extent * u;
        let mut items = Vec::new();
        let mut width = 0.0f32;
        for p in &s.pieces {
            let m = self.font.metrics(p.id);
            let baseline = top + extent - p.offset * u - m.depth * u;
            items.push(Item::Glyph { id: p.id, x, y: baseline, size: self.size(style), ink: Ink::Normal });
            width = width.max(m.advance * u);
        }
        (items, width, extent)
    }

    /// Places a horizontally stretched glyph with its ink starting at `x`.
    /// Returns the items and the stretched width.
    pub(super) fn horizontal(&self, s: &Stretched, style: Style, x: f32, baseline: f32) -> (Vec<Item>, f32) {
        let u = self.u(style);
        let mut items = Vec::new();
        for p in &s.pieces {
            let m = self.font.metrics(p.id);
            items.push(Item::Glyph {
                id: p.id,
                x: x + p.offset * u - m.x_min * u,
                y: baseline,
                size: self.size(style),
                ink: Ink::Normal,
            });
        }
        (items, s.extent * u)
    }

    /// An arrow at least `width` wide starting at `x`. Fonts often cannot
    /// stretch arrows, so the shaft is extended with a rule when needed.
    /// Returns the items, the final width, and the arrow's height and depth.
    pub(super) fn arrow(&self, ch: char, width: f32, style: Style, x: f32, baseline: f32) -> (Vec<Item>, f32, f32, f32) {
        let Some(id) = self.font.glyph_id(ch) else { return (Vec::new(), width, 0.0, 0.0) };
        let u = self.u(style);
        let s = self.font.stretch(id, width / u, false);
        let m = self.font.metrics(s.pieces[0].id);
        let natural = s.extent * u;
        if natural >= width - 0.5 || ch == '↔' {
            let (items, w) = self.horizontal(&s, style, x, baseline);
            return (items, w.max(width), m.height * u, m.depth * u);
        }
        let thick = self.font.constants().fraction_rule_thickness().value as f32 * u;
        let shaft_y = baseline - self.axis(style) - thick / 2.0;
        let overlap = natural * 0.4;
        let mut items = Vec::new();
        if ch == '←' {
            let (g, _) = self.horizontal(&s, style, x, baseline);
            items.extend(g);
            items.push(Item::Rect { x: x + natural - overlap, y: shaft_y, w: width - natural + overlap, h: thick, ink: Ink::Normal });
        } else {
            let (g, _) = self.horizontal(&s, style, x + width - natural, baseline);
            items.extend(g);
            items.push(Item::Rect { x, y: shaft_y, w: width - natural + overlap, h: thick, ink: Ink::Normal });
        }
        (items, width, m.height * u, m.depth * u)
    }

    /// A delimiter tall enough for a body reaching `h` above and `d` below
    /// the baseline, centred on the math axis.
    pub(super) fn delimiter(&self, ch: Option<char>, h: f32, d: f32, style: Style) -> Bx {
        let Some(ch) = ch else { return self.kern(self.size(style) * 0.12) };
        let Some(id) = self.font.glyph_id(ch) else { return Bx::empty() };
        let axis = self.axis(style);
        let delta = (h - axis).max(d + axis);
        // TeX: \delimiterfactor 901, \delimitershortfall 5pt.
        let target = (delta * 2.0 * 0.901).max(delta * 2.0 - self.size(style) * 0.5);
        let s = self.font.stretch(id, target / self.u(style), true);
        let extent = s.extent * self.u(style);
        let top = -(axis + extent / 2.0);
        let (items, w, _) = self.vertical(&s, style, 0.0, top);
        Bx { w, h: -top, d: top + extent, items, ..Bx::default() }
    }
}
