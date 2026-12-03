//! The user's macros, drawn as what they expand to.

use super::*;

impl Engine<'_> {
    /// Lays out what a macro expands to. Its arguments keep their place in
    /// the formula, so the cursor can go into them where the body shows
    /// them. `None` if the macro is defined in terms of itself.
    pub(super) fn expand(&self, m: &Macro, opt: Option<&Row>, args: &[Row], path: &Path, i: usize, ctx: Ctx) -> Option<Bx> {
        if self.frames.borrow().len() >= MAX_EXPANSION {
            return None;
        }
        let first = usize::from(opt.is_some());
        let missing = |row: Row| Slot { row, path: inert(), used: true };
        let mut slots = Vec::new();
        while let Some(param) = m.param(slots.len() + 1) {
            slots.push(match param {
                Param::Optional => match opt {
                    Some(r) => Slot { row: r.clone(), path: Self::child(path, i, 0), used: false },
                    None => missing(m.default.clone().unwrap_or_default()),
                },
                Param::Arg(k) => match args.get(k) {
                    Some(r) => Slot { row: r.clone(), path: Self::child(path, i, first + k), used: false },
                    None => missing(Row::new()),
                },
            });
        }
        self.frames.borrow_mut().push(slots);
        let mut bx = self.row(&m.body, &inert(), ctx, false);
        let slots = self.frames.borrow_mut().pop().expect("pushed above");
        // An argument the body does not show is drawn after it, dimmed, so
        // that the cursor still has somewhere to be.
        for slot in slots.iter().filter(|s| !s.used) {
            let extra = self.row(&slot.row, &slot.path, ctx, false).dim();
            let (x, w) = (bx.w, extra.w);
            bx.h = bx.h.max(extra.h);
            bx.d = bx.d.max(extra.d);
            bx.place(extra, x, 0.0);
            bx.w += w;
            bx.single_glyph = false;
        }
        bx.rows.retain(|r| !is_inert(&r.path));
        if bx.class.is_none() {
            bx.class = Some(Class::Ord);
        }
        Some(bx)
    }

    /// Lays out parameter `#number` of the macro being expanded.
    pub(super) fn parameter(&self, number: usize, ctx: Ctx) -> Option<Bx> {
        // The argument was written outside the macro, so while it is laid
        // out the macro's own parameters are out of reach.
        let mut frame = self.frames.borrow_mut().pop()?;
        let bx = frame.get_mut(number - 1).map(|slot| {
            let path = if slot.used { inert() } else { slot.path.clone() };
            slot.used = true;
            self.row(&slot.row, &path, ctx, false)
        });
        self.frames.borrow_mut().push(frame);
        bx
    }
}
