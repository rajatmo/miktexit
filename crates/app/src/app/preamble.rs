//! The preamble: the user's macros and packages, and the window that edits them.
//!
//! One preamble is used for everything: LaTeX typesets with it, the editor
//! reads the macro definitions in it so they can be typed and drawn, and
//! exported pictures carry it so they can be edited elsewhere.

use super::*;

impl App {
    /// Puts a preamble into use everywhere. It is not written to the
    /// preferences here.
    pub(super) fn use_preamble(&mut self, preamble: &str) {
        self.preamble = preamble.trim().replace('\r', "");
        self.preamble_draft = self.preamble.clone();
        self.macros = Arc::new(Macros::parse(&self.preamble));
        self.editor.set_macros(self.macros.clone());
        self.preview.set_preamble(&self.preamble);
        // Everything drawn so far was drawn with the old macros.
        self.canvas = None;
        self.thumbs.clear();
    }

    /// Uses a preamble that came with a picture being edited or was named
    /// on the command line. It applies to this window only; the user's own
    /// preamble stays as it is.
    pub fn borrow_preamble(&mut self, preamble: &str) {
        if preamble.trim() == self.preamble {
            return;
        }
        self.use_preamble(preamble);
        self.preamble_borrowed = true;
    }

    /// Applies what is in the preamble window.
    pub(super) fn apply_preamble(&mut self) {
        let draft = self.preamble_draft.clone();
        self.use_preamble(&draft);
        if !self.preamble_borrowed {
            self.settings.preamble = self.preamble.clone();
        }
        self.source = self.editor.body_latex();
        self.synced = self.source.clone();
        let n = self.macros.len();
        self.say(match n {
            0 => "Preamble applied".to_string(),
            1 => "Preamble applied  ·  1 macro".to_string(),
            n => format!("Preamble applied  ·  {n} macros"),
        });
    }

    /// The macros as the user would type them: `\R`, `\norm{·}`, `\pow[·]{·}`.
    fn macro_list(macros: &Macros) -> String {
        macros
            .iter()
            .map(|m| {
                let opt = if m.default.is_some() { "[·]" } else { "" };
                format!("\\{}{opt}{}", m.name, "{·}".repeat(m.args))
            })
            .collect::<Vec<_>>()
            .join("   ")
    }

    pub(super) fn preamble_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_preamble;
        let changed = self.preamble_draft.trim() != self.preamble;
        let (mut apply, mut revert, mut keep) = (false, false, false);
        egui::Window::new("Preamble and macros")
            .open(&mut open)
            .default_width(540.0)
            .default_height(400.0)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.screen_rect().center())
            .show(ctx, |ui| {
                ui.label("LaTeX placed before the document starts: your macros and extra packages. It is used for every equation.");
                if self.preamble_borrowed {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "This preamble was supplied for this window only. Your own preamble is unchanged.",
                    );
                }
                let rows = ((ui.available_height() - 120.0) / ui.text_style_height(&egui::TextStyle::Monospace)).max(6.0);
                egui::ScrollArea::vertical().id_salt("preamble").max_height(rows * 18.0).auto_shrink([false, true]).show(
                    ui,
                    |ui| {
                        let edit = egui::TextEdit::multiline(&mut self.preamble_draft)
                            .code_editor()
                            .hint_text("\\newcommand{\\R}{\\mathbb{R}}\n\\newcommand{\\norm}[1]{\\left\\lVert #1\\right\\rVert}\n\\usepackage{siunitx}")
                            .desired_rows(rows as usize)
                            .desired_width(f32::INFINITY);
                        let response = ui.add(edit);
                        // Ctrl+Enter applies without reaching for the mouse.
                        if response.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter)) {
                            apply = true;
                        }
                    },
                );
                let found = Macros::parse(&self.preamble_draft);
                if found.is_empty() {
                    ui.weak(
                        "No macros found. \\newcommand, \\renewcommand, \\def, \\DeclareMathOperator and \
                         \\DeclarePairedDelimiter are understood by the editor; everything else is passed to LaTeX.",
                    );
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.weak("The editor will know:");
                        ui.label(egui::RichText::new(Self::macro_list(&found)).monospace());
                    });
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    apply |= ui
                        .add_enabled(changed, egui::Button::new("Apply"))
                        .on_hover_text("Ctrl+Enter")
                        .clicked();
                    revert = ui.add_enabled(changed, egui::Button::new("Revert")).clicked();
                    if self.preamble_borrowed && ui.button("Keep as my preamble").clicked() {
                        keep = true;
                    }
                    if changed {
                        ui.weak("Not applied yet");
                    } else if matches!(self.preview.state(), PreviewState::Failed(_)) {
                        ui.colored_label(ui.visuals().warn_fg_color, "LaTeX reports an error; see the typeset preview");
                    }
                });
            });
        self.show_preamble = open;
        if keep {
            self.preamble_borrowed = false;
            apply = true;
        }
        if apply {
            self.apply_preamble();
        } else if revert {
            self.preamble_draft = self.preamble.clone();
        }
    }
}
