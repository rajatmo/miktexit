//! One node: characters, symbols, groups, delimiters, text.

use super::*;

impl Engine<'_> {
    pub(super) fn node(&self, node: &Node, path: &Path, i: usize, ctx: Ctx) -> Bx {
        match node {
            Node::Char(ch) => self.char_node(*ch, ctx),
            Node::Sym(name) => self.symbol(name, ctx),
            Node::Group(r) => self.row(r, &Self::child(path, i, 0), ctx, false).with_class(Class::Ord),
            Node::Cmd { name, opt, args } => self.command(name, opt.as_ref(), args, path, i, ctx),
            Node::Macro { name, args, .. } => {
                // Drawn as its expansion; `command` falls back to the name
                // in red if the macro has since gone.
                self.command(name, None, args, path, i, ctx)
            }
            Node::Script { .. } => Bx::empty(),
            Node::Delim { left, right, body } => {
                let b = self.row(body, &Self::child(path, i, 0), ctx, false);
                self.delimited(b, delimiter_char(left), delimiter_char(right), ctx.style).with_class(Class::Inner)
            }
            Node::Text { name, body } => {
                let (variant, dim) = match name.as_str() {
                    "textbf" => (Variant::Bold, false),
                    "textit" | "textsl" => (Variant::Italic, false),
                    "textsf" => (Variant::Sans, false),
                    "texttt" => (Variant::Typewriter, false),
                    "label" | "tag" => (Variant::Roman, true),
                    _ => (Variant::Roman, false),
                };
                let tctx = Ctx { variant, text: true, ..ctx };
                let bx = self.row(body, &Self::child(path, i, 0), tctx, false);
                (if dim { bx.dim() } else { bx }).with_class(Class::Ord)
            }
            Node::Env { name, arg, grid } => {
                let spec = self.grid_spec(name, arg.as_deref(), grid, ctx);
                self.grid(grid, &spec, path, i, ctx).with_class(Class::Ord)
            }
            Node::Raw(s) => match s.as_str() {
                "~" => self.kern(self.size(ctx.style) * 0.333),
                p if param_number(p).is_some_and(|_| !self.frames.borrow().is_empty()) => {
                    let n = param_number(p).expect("checked");
                    self.parameter(n, ctx).unwrap_or_else(Bx::empty)
                }
                m if m.starts_with("\\middle") => match delimiter_char(&m["\\middle".len()..]) {
                    // A middle delimiter adds no space of its own.
                    Some(ch) => self.char_glyph(ch, ctx.style, Ink::Normal),
                    None => Bx::empty(),
                },
                _ => self.text(s, ctx.style, Variant::Roman, Ink::Unknown).with_class(Class::Ord),
            },
        }
    }

    pub(super) fn char_node(&self, ch: char, ctx: Ctx) -> Bx {
        if ctx.text {
            // Class `None`: no inter-atom spacing inside text.
            return match ch {
                ' ' => self.kern(self.size(ctx.style) * 0.333),
                _ => self.char_glyph(map_char(ch, ctx.variant), ctx.style, Ink::Normal),
            };
        }
        let class = symbols::char_class(ch);
        let shown = match ch {
            '-' => '−',
            '*' => '∗',
            _ => map_char(ch, ctx.variant),
        };
        self.char_glyph(shown, ctx.style, Ink::Normal).with_class(class)
    }

    /// A delimiter of one of TeX's four fixed sizes, as `\bigl(` gives.
    fn big_delimiter(&self, command: &str, delimiter: &str, ctx: Ctx) -> Bx {
        let (step, side) = commands::big(command).unwrap_or((1, ' '));
        // TeX builds these around an empty box 8.5, 11.5, 14.5 or 17.5 pt
        // tall in 10 pt text, centred on the axis.
        let total = [0.85, 1.15, 1.45, 1.75][step - 1] * self.size(ctx.style);
        let axis = self.axis(ctx.style);
        let class = match side {
            'l' => Class::Open,
            'r' => Class::Close,
            'm' => Class::Rel,
            _ => Class::Ord,
        };
        self.delimiter(delimiter_char(delimiter), total / 2.0 + axis, total / 2.0 - axis, ctx.style).with_class(class)
    }

    pub(super) fn symbol(&self, name: &str, ctx: Ctx) -> Bx {
        if let Some((command, delimiter)) = commands::split_big(name) {
            return self.big_delimiter(command, delimiter, ctx);
        }
        if let Some(bx) = self.macros.and_then(|m| m.get(name)).and_then(|m| self.expand(m, None, &[], &inert(), 0, ctx)) {
            return bx;
        }
        let em = self.size(ctx.style);
        let mu = em / 18.0;
        // Explicit spaces take no part in atom spacing.
        let space = match name {
            "," | "thinspace" => Some(3.0 * mu),
            ":" | ">" | "medspace" => Some(4.0 * mu),
            ";" | "thickspace" => Some(5.0 * mu),
            "!" | "negthinspace" => Some(-3.0 * mu),
            "negmedspace" => Some(-4.0 * mu),
            "negthickspace" => Some(-5.0 * mu),
            " " | "nobreakspace" | "space" => Some(em * 0.333),
            "enspace" | "enskip" => Some(em * 0.5),
            "quad" => Some(em),
            "qquad" => Some(2.0 * em),
            "\\" | "hline" | "nonumber" | "notag" | "displaylimits" | "allowbreak" => Some(0.0),
            _ => None,
        };
        if let Some(w) = space {
            return self.kern(w);
        }

        if name == "prime" && ctx.style.is_script() {
            // The font's prime is drawn raised already. In a superscript, use
            // it at the size of the base and cancel the script's own raise.
            let big = if ctx.style == Style::Script { Style::Text } else { Style::Script };
            let mut bx = self.char_glyph('′', big, Ink::Normal);
            let drop = self.font.constants().superscript_shift_up().value as f32 * self.u(big);
            for it in &mut bx.items {
                it.shift(0.0, drop);
            }
            bx.h = (bx.h - drop).max(0.0);
            bx.d = 0.0;
            bx.single_glyph = false;
            return bx.with_class(Class::Ord);
        }

        if name == "not" {
            // As in TeX: a slash that takes no room, so it lies over the
            // sign that follows.
            let mut bx = self.char_glyph('/', ctx.style, Ink::Normal).with_class(Class::Rel);
            let over = self.size(ctx.style) * 0.14;
            for it in &mut bx.items {
                it.shift(over, 0.0);
            }
            bx.w = 0.0;
            bx.single_glyph = false;
            return bx;
        }
        if let Some(sym) = symbols::lookup(name) {
            let ch = match sym.ch {
                c if ('α'..='ω').contains(&c) || "ϵϑϰϕϱϖ∂".contains(c) => {
                    map_char(c, if ctx.variant == Variant::BoldItalic { Variant::BoldItalic } else { Variant::Normal })
                }
                c => c,
            };
            let Some(mut id) = self.font.glyph_id(ch) else {
                return self.text(&format!("\\{name}"), ctx.style, Variant::Roman, Ink::Unknown).with_class(sym.class);
            };
            let big = sym.class == Class::Op;
            if big && ctx.style == Style::Display {
                id = self.font.display_operator(id);
            }
            let mut bx = self.glyph(id, ctx.style, Ink::Normal).with_class(sym.class);
            if big {
                // Centre large operators on the math axis.
                let shift = (bx.h - bx.d) / 2.0 - self.axis(ctx.style);
                for it in &mut bx.items {
                    it.shift(0.0, shift);
                }
                bx.h -= shift;
                bx.d += shift;
                bx.limits = sym.limits == Limits::Display && ctx.style == Style::Display;
            }
            return bx;
        }

        if let Some(limits) = symbols::function(name) {
            let mut bx = self.text(name, ctx.style, Variant::Roman, Ink::Normal).with_class(Class::Op);
            bx.limits = limits && ctx.style == Style::Display;
            return bx;
        }

        self.text(&format!("\\{name}"), ctx.style, Variant::Roman, Ink::Unknown).with_class(Class::Ord)
    }

    pub(super) fn delimited(&self, body: Bx, left: Option<char>, right: Option<char>, style: Style) -> Bx {
        let l = self.delimiter(left, body.h, body.d, style);
        let r = self.delimiter(right, body.h, body.d, style);
        let mut out = Bx::empty();
        out.h = body.h.max(l.h).max(r.h);
        out.d = body.d.max(l.d).max(r.d);
        let (lw, bw, rw) = (l.w, body.w, r.w);
        out.place(l, 0.0, 0.0);
        out.place(body, lw, 0.0);
        out.place(r, lw + bw, 0.0);
        out.w = lw + bw + rw;
        out
    }
}
