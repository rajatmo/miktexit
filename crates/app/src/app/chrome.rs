//! What surrounds the editor: the source box, the controls strip, the status line and the shortcuts window.

use super::*;

impl App {

    /// The LaTeX of the formula's contents. The outer delimiters are not
    /// shown: the type selector below owns them.
    pub(super) fn source_box(&mut self, ui: &mut egui::Ui) {
        let warn_height = self.warnings.len().min(2) as f32 * 20.0;
        let height = (ui.available_height() - warn_height).max(30.0);
        let row = ui.text_style_height(&egui::TextStyle::Monospace);
        let mut response = None;
        egui::ScrollArea::vertical().id_salt("source").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
            let edit = egui::TextEdit::multiline(&mut self.source)
                .code_editor()
                .hint_text("LaTeX")
                .desired_rows(((height - 8.0) / row).floor().max(1.0) as usize)
                .desired_width(f32::INFINITY);
            response = Some(ui.add(edit));
        });
        let response = response.expect("added above");
        if response.changed() {
            // Typed delimiters or an environment are taken as they are;
            // otherwise the text is the contents of the current type.
            let text = self.source.trim();
            let explicit = text.starts_with('$')
                || text.starts_with("\\[")
                || text.starts_with("\\(")
                || text
                    .strip_prefix("\\begin{")
                    .and_then(|r| r.split_once('}'))
                    .is_some_and(|(name, _)| commands::hull(name).is_some());
            let full = if explicit { text.to_string() } else { self.wrap(&self.source) };
            self.warnings = self.editor.set_latex(&full);
            self.synced = self.editor.body_latex();
        } else if !response.has_focus() {
            // The editor changed the formula: show its LaTeX.
            let current = self.editor.body_latex();
            if current != self.synced {
                self.source = current.clone();
                self.synced = current;
                self.warnings.clear();
            }
        }
        for w in self.warnings.iter().take(2) {
            ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {w}"));
        }
    }

    /// The strip under the editor: formula type, export size, and Copy.
    pub(super) fn controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let hull = self.editor.formula().hull.clone();
            for (label, tip, value) in [
                ("Inline", "Within a line of text:  $…$", Hull::Inline),
                ("Display", "On its own line:  \\[…\\]", Hull::Display),
                ("Align", "Several lines aligned at &:  align*", Hull::Env("align*".into())),
            ] {
                if ui.selectable_label(hull == value, label).on_hover_text_at_pointer(tip).clicked() {
                    self.editor.set_hull(value);
                    self.focus_canvas = true;
                }
            }
            if let Hull::Env(name) = &hull {
                if name != "align*" {
                    let _ = ui.selectable_label(true, name.as_str());
                }
            }
            ui.add_space(14.0);
            ui.weak("Size");
            ui.add(egui::DragValue::new(&mut self.settings.export_pt).range(6.0..=144.0).speed(0.5).suffix(" pt")).on_hover_text_at_pointer(
                "Font size of copied and saved equations.\n36 pt suits slides; 10 to 12 pt matches document text.",
            );
            ui.add_space(10.0);
            Self::colour_control(
                ui,
                "Colour",
                "Colour of the copied and saved equation. Off: black.",
                &mut self.settings.color,
                [ACCENT.r(), ACCENT.g(), ACCENT.b()],
            );
            ui.add_space(6.0);
            Self::colour_control(
                ui,
                "Background",
                "Colour behind the copied and saved equation. Off: transparent.",
                &mut self.settings.background,
                [255, 255, 255],
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.menu_button("Other formats…", |ui| {
                    ui.menu_button("Copy as", |ui| self.format_menu(ui, true));
                    ui.menu_button("Save as", |ui| self.format_menu(ui, false));
                    if crate::dragout::AVAILABLE {
                        ui.menu_button("Dragging out gives", |ui| {
                            for f in [Format::Svg, Format::Pdf, Format::Png, Format::Jpeg, Format::Eps] {
                                if ui.radio_value(&mut self.settings.drag, f, f.label()).on_hover_text_at_pointer(f.description()).clicked() {
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                });
                if ui
                    .add(egui::Button::new("Save PDF…"))
                    .on_hover_text_at_pointer("Save the typeset equation  (Ctrl+S)")
                    .clicked()
                {
                    self.save_as(Format::Pdf);
                }
                if ui
                    .add(egui::Button::new("Copy LaTeX"))
                    .on_hover_text_at_pointer("Copy the LaTeX of the equation, with its delimiters  (Ctrl+Shift+L)")
                    .clicked()
                {
                    self.copy_latex();
                }
                // The main button: Done in a host's session, otherwise Copy.
                let primary = |text: &str| egui::Button::new(egui::RichText::new(text).color(Color32::WHITE)).fill(ACCENT);
                let file = self.session.as_ref().map(|s| s.file_name());
                let copy = if file.is_some() { egui::Button::new("Copy SVG") } else { primary("Copy SVG") };
                if ui.add(copy).on_hover_text_at_pointer("Copy the typeset equation  (Ctrl+Shift+C)").clicked() {
                    self.copy_as(Format::Svg);
                }
                if let Some(file) = file {
                    let tip = format!("Write the equation to {file} and return.\nClose the window to cancel.");
                    if ui.add(primary("Done")).on_hover_text_at_pointer(tip).clicked() {
                        self.finish_session(ui.ctx());
                    }
                }
            });
        });
    }

    /// A tick box that switches a colour on, with its swatch beside it
    /// while it is on. `initial` is the colour it starts with.
    fn colour_control(ui: &mut egui::Ui, label: &str, tip: &str, colour: &mut Option<[u8; 3]>, initial: [u8; 3]) {
        let mut on = colour.is_some();
        if ui.checkbox(&mut on, label).on_hover_text_at_pointer(tip).changed() {
            *colour = on.then_some(initial);
        }
        if let Some(rgb) = colour {
            ui.color_edit_button_srgb(rgb).on_hover_text_at_pointer(tip);
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let mut open_preview = false;
        ui.horizontal(|ui| {
            // Left: a key sequence in progress, then a recent message, then
            // where the cursor is.
            let fresh = self.status_at.elapsed().as_secs_f32() < MESSAGE_SECS && !self.status.is_empty();
            if self.prefix != Prefix::None {
                let (title, items) = keys::hints(self.prefix);
                let options: Vec<String> = items.iter().take(9).map(|(k, what)| format!("{k} {what}")).collect();
                ui.label(egui::RichText::new(format!("{title} …")).strong().color(ACCENT));
                ui.add(egui::Label::new(egui::RichText::new(options.join("   ·   ")).weak()).truncate());
            } else if fresh {
                ui.add(egui::Label::new(self.status.as_str()).truncate());
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
            } else {
                ui.add(egui::Label::new(egui::RichText::new(self.breadcrumb()).weak()).truncate());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(format!("{:.0}%", self.settings.zoom / DEFAULT_ZOOM * 100.0));
                ui.separator();
                match self.preview.state() {
                    PreviewState::Failed(message) => {
                        let first = message.lines().find(|l| l.starts_with('!')).unwrap_or("LaTeX error");
                        let label = egui::Label::new(egui::RichText::new(first).color(ui.visuals().error_fg_color))
                            .truncate()
                            .sense(Sense::click());
                        if ui.add(label).on_hover_text_at_pointer("Click to see the LaTeX error").clicked() {
                            open_preview = true;
                        }
                    }
                    _ if self.preview.is_pending() => {
                        ui.weak("typesetting…");
                    }
                    PreviewState::Ready { .. } => {
                        ui.weak("typeset ✓");
                    }
                    _ => {}
                }
            });
        });
        if open_preview {
            self.settings.preview = true;
        }
    }

    pub(super) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_shortcuts;
        egui::Window::new("Keyboard shortcuts")
            .collapsible(false)
            .open(&mut open)
            .default_width(620.0)
            .default_height(440.0)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.screen_rect().center())
            .vscroll(true)
            .show(ctx, |ui| {
                ui.weak("The keys follow LyX's math editor.");
                for (title, rows) in keys::REFERENCE {
                    ui.add_space(6.0);
                    ui.strong(*title);
                    // Every table is equally wide, so that the stripes of
                    // one do not end short of the next one's. A fixed
                    // width: one taken from the window would make the
                    // window grow with every frame.
                    let rest = 440.0;
                    egui::Grid::new(*title).num_columns(2).min_col_width(215.0).spacing([18.0, 4.0]).striped(true).show(
                        ui,
                        |ui| {
                            for (k, what) in *rows {
                                ui.label(egui::RichText::new(*k).monospace());
                                ui.horizontal(|ui| {
                                    ui.set_min_width(rest);
                                    ui.label(*what);
                                });
                                ui.end_row();
                            }
                        },
                    );
                }
            });
        self.show_shortcuts = open;
    }
}
