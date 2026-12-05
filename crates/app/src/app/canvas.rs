//! The editor surface: drawing the formula, the caret and selection, the mouse, and the popups beside the cursor.

use super::*;

impl App {
    pub(super) fn canvas(&mut self, ui: &mut egui::Ui) {
        let Ok(font) = &self.font else { return };
        let ppp = ui.ctx().pixels_per_point();
        let dark = ui.visuals().dark_mode;
        let em = (self.settings.zoom * ppp).round();
        // A command the editor does not know is shown in red only once TeX
        // has said it does not know it either.
        let rejected = matches!(self.preview.state(), PreviewState::Failed(m) if m.contains("Undefined control sequence"));
        let key = (self.editor.latex(), em as u32, dark, rejected);
        const MARGIN: f32 = 8.0;

        if self.canvas.as_ref().is_none_or(|c| c.key != key) {
            let layout = Engine::new(font, em).with_macros(&self.macros).layout(self.editor.formula());
            let palette = if dark { Palette::DARK } else { Palette::LIGHT };
            let palette = if rejected { palette } else { palette.trusting() };
            let (pixmap, ox, oy) = raster::render(&layout, font, MARGIN * ppp, &palette, None);
            let image = egui::ColorImage::from_rgba_premultiplied(
                [pixmap.width() as usize, pixmap.height() as usize],
                pixmap.data(),
            );
            let texture = ui.ctx().load_texture("formula", image, egui::TextureOptions::LINEAR);
            self.canvas = Some(Canvas { key, texture, layout, origin: (ox, oy) });
        }
        let canvas = self.canvas.as_ref().expect("just built");

        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let focused = response.has_focus();
        let paper = if dark { Color32::from_rgb(24, 25, 29) } else { Color32::WHITE };
        let border =
            if focused { ACCENT.gamma_multiply(0.7) } else { ui.visuals().widgets.noninteractive.bg_stroke.color };
        painter.rect(rect.shrink(0.5), 8.0, paper, Stroke::new(1.0_f32, border));

        // Centre the formula; shrink it to fit if it is larger than the pane.
        let natural = canvas.texture.size_vec2() / ppp;
        let room = rect.size() - Vec2::splat(16.0);
        let fit = (room.x / natural.x).min(room.y / natural.y).clamp(0.05, 1.0);
        let shown = natural * fit;
        let top_left = rect.center() - shown / 2.0;
        let origin = top_left + Vec2::new(canvas.origin.0, canvas.origin.1) / ppp * fit;
        let to_screen = |x: f32, y: f32| origin + Vec2::new(x, y) / ppp * fit;
        self.view = Some((origin, fit / ppp));

        // A quiet outline around the cell being edited, when it is nested.
        let cursor = self.editor.cursor().clone();
        if cursor.path.len() > 1 && focused {
            if let Some(row) = canvas.layout.row(&cursor.path) {
                let a = to_screen(row.x, row.y - row.h) - Vec2::new(2.0, 1.0);
                let b = to_screen(row.x + row.w, row.y + row.d) + Vec2::new(2.0, 1.0);
                painter.rect(
                    Rect::from_two_pos(a, b),
                    3.0,
                    ACCENT.gamma_multiply(0.06),
                    Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.3)),
                );
            }
        }
        // Selection behind the glyphs; paler when the editor is not active.
        if let Some((path, start, end)) = self.editor.selection() {
            if let Some(row) = canvas.layout.row(path) {
                let last = row.gaps.len() - 1;
                let a = to_screen(row.x + row.gaps[start.min(last)], row.y - row.h);
                let b = to_screen(row.x + row.gaps[end.min(last)], row.y + row.d);
                let strength = if focused { 0.28 } else { 0.14 };
                painter.rect_filled(Rect::from_two_pos(a, b), 3.0, ACCENT.gamma_multiply(strength));
            }
        }
        painter.image(
            canvas.texture.id(),
            Rect::from_min_size(top_left, shown),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );

        // What the editor looks like before this frame's input, to tell
        // whether the picture must be redrawn straight away.
        let state = |e: &Editor| {
            (
                e.latex(),
                e.cursor().clone(),
                e.selection().map(|(_, s, t)| (s, t)),
                e.pending_command().map(str::to_string),
            )
        };
        let before = state(&self.editor);

        // Mouse. A click places the cursor (Shift+click selects up to it), a
        // drag selects from where the button went down, a double click
        // selects the cell and a triple click everything.
        let hit = |p: Pos2| {
            let local = (p - origin) * ppp / fit;
            canvas.layout.hit(local.x, local.y)
        };
        if response.clicked() || response.drag_started() || response.secondary_clicked() {
            response.request_focus();
            self.prefix = Prefix::None;
            self.last_activity = Instant::now();
            self.goal_x = None;
        }
        let shift = ui.input(|i| i.modifiers.shift);
        if response.triple_clicked() {
            self.editor.select_all();
        } else if response.double_clicked() {
            self.editor.select_row();
        } else if response.drag_started() {
            let from = ui.input(|i| i.pointer.press_origin()).or(response.interact_pointer_pos());
            if let Some((path, pos)) = from.and_then(hit) {
                self.editor.set_cursor(path, pos, shift);
            }
        } else if response.dragged() {
            if let Some((path, pos)) = response.interact_pointer_pos().and_then(hit) {
                self.editor.select_to(path, pos);
                self.last_activity = Instant::now();
            }
        } else if response.clicked() {
            if let Some((path, pos)) = response.interact_pointer_pos().and_then(hit) {
                self.editor.set_cursor(path, pos, shift);
            }
        } else if response.secondary_clicked() && self.editor.selection().is_none() {
            // Right-click away from a selection moves the cursor there.
            if let Some((path, pos)) = response.interact_pointer_pos().and_then(hit) {
                self.editor.set_cursor(path, pos, false);
            }
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        let mut menu_action: Option<&str> = None;
        let mut menu_format = None;
        let mut menu_hull = false;
        response.context_menu(|ui| {
            let selected = self.editor.selection().is_some();
            for (label, keys, id, enabled) in [
                ("Cut", "Ctrl+X", "cut", selected),
                ("Copy", "Ctrl+C", "copy", selected),
                ("Paste", "Ctrl+V", "paste", true),
                ("Select all", "Ctrl+A", "all", true),
            ] {
                if ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(keys)).clicked() {
                    menu_action = Some(id);
                    ui.close_menu();
                }
            }
            ui.separator();
            if ui.add(egui::Button::new("Copy equation as SVG").shortcut_text("Ctrl+Shift+C")).clicked() {
                menu_format = Some(Format::Svg);
                ui.close_menu();
            }
            ui.menu_button("Copy equation as", |ui| {
                for f in Format::ALL {
                    if ui.button(f.label()).on_hover_text_at_pointer(f.description()).clicked() {
                        menu_format = Some(f);
                        ui.close_menu();
                    }
                }
            });
            if ui.add(egui::Button::new("Copy LaTeX").shortcut_text("Ctrl+Shift+L")).clicked() {
                menu_action = Some("latex");
                ui.close_menu();
            }
            ui.separator();
            ui.menu_button("Formula type", |ui| {
                menu_hull = true;
                self.type_menu(ui);
            });
            if self.editor.in_grid() {
                ui.menu_button("Rows and columns", |ui| self.grid_menu(ui));
            }
        });
        let _ = menu_hull;
        if response.hovered() {
            let (zoom, ctrl) = ui.input(|i| (i.zoom_delta(), i.modifiers.command));
            if ctrl && (zoom - 1.0).abs() > 0.001 {
                self.settings.set_zoom(self.settings.zoom * zoom);
            }
        }
        match menu_action {
            Some("cut") => {
                if let Some(text) = self.editor.cut() {
                    let _ = self.clipboard.copy_text(&text);
                }
            }
            Some("copy") => {
                if let Some(text) = self.editor.copy() {
                    let _ = self.clipboard.copy_text(&text);
                }
            }
            Some("paste") => {
                if let Some(text) = self.clipboard.paste_text() {
                    self.editor.paste(&text);
                }
            }
            Some("all") => self.editor.select_all(),
            Some("latex") => self.copy_latex(),
            _ => {}
        }
        if let Some(format) = menu_format {
            self.copy_as(format);
        }
        if std::mem::take(&mut self.focus_canvas) {
            response.request_focus();
        }

        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true },
                )
            });
            self.keyboard(ui);
        }

        // The formula was drawn before this frame's input was handled, so
        // after any change draw again at once instead of waiting.
        if state(&self.editor) != before {
            ui.ctx().request_repaint();
        }

        // Caret: only while the editor has the keyboard. Solid while typing
        // or moving, blinking once idle.
        let canvas = self.canvas.as_ref().expect("built above");
        let cursor = self.editor.cursor();
        if let Some((x, top, bottom)) = canvas.layout.caret(&cursor.path, cursor.pos) {
            let idle = self.last_activity.elapsed().as_secs_f64();
            let blink_on = idle < 0.6 || ((idle - 0.6) * 1.7) as i64 % 2 == 1;
            let (a, b) = (to_screen(x, top), to_screen(x, bottom));
            if focused && blink_on && self.editor.selection().is_none() {
                painter.line_segment([a, b], Stroke::new(2.0_f32, ACCENT));
            }
            if focused {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(290));
                self.command_popup(ui, b);
            }
        }
        if self.editor.formula().body().is_empty() && self.editor.formula().grid.nrows() == 1 {
            painter.text(
                rect.center() + Vec2::new(0.0, 44.0),
                egui::Align2::CENTER_CENTER,
                "Type an equation.     \\ for commands     ^ _ for scripts     Alt+M for structures",
                egui::FontId::proportional(13.0),
                ui.visuals().weak_text_color(),
            );
        }
        if fit < 0.999 {
            painter.text(
                rect.right_bottom() - Vec2::new(10.0, 8.0),
                egui::Align2::RIGHT_BOTTOM,
                format!("shown at {:.0}% to fit", fit * 100.0),
                egui::FontId::proportional(11.0),
                ui.visuals().weak_text_color(),
            );
        }
        self.prefix_popup(ui, rect);
    }

    /// Shows the command being typed after a backslash, with completions.
    pub(super) fn command_popup(&mut self, ui: &mut egui::Ui, at: Pos2) {
        let Some(name) = self.editor.pending_command().map(str::to_string) else { return };
        let candidates = if name.is_empty() { Vec::new() } else { self.editor.complete(&name, 8) };
        egui::Area::new(egui::Id::new("command-popup"))
            .fixed_pos(at + Vec2::new(0.0, 6.0))
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(egui::RichText::new(format!("\\{name}")).monospace().strong().color(ACCENT));
                    for (i, c) in candidates.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let glyph = symbols::lookup(c).map(|s| s.ch.to_string()).unwrap_or_default();
                            ui.add_sized([20.0, 18.0], egui::Label::new(egui::RichText::new(glyph).size(16.0)));
                            let text = egui::RichText::new(format!("\\{c}")).monospace();
                            ui.label(if i == 0 { text.strong() } else { text.weak() });
                        });
                    }
                    if name.is_empty() {
                        ui.weak("Type a command name: frac, sqrt, alpha, sum …");
                    } else if !candidates.is_empty() {
                        ui.label(egui::RichText::new("Tab completes · Space inserts · Esc cancels").small().weak());
                    } else {
                        ui.label(egui::RichText::new("Not known to the editor; kept as typed for TeX").small().weak());
                    }
                });
            });
    }

    /// After a pause, shows what can follow a prefix key such as Alt+M.
    /// (The status line shows the same at once; fluent typists never see
    /// this popup.)
    pub(super) fn prefix_popup(&mut self, ui: &mut egui::Ui, canvas: Rect) {
        if self.prefix == Prefix::None {
            return;
        }
        let waited = self.prefix_at.elapsed().as_secs_f32();
        if waited < 0.6 {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f32(0.61 - waited));
            return;
        }
        let (title, items) = keys::hints(self.prefix);
        egui::Area::new(egui::Id::new("prefix-popup"))
            .fixed_pos(canvas.left_bottom() + Vec2::new(10.0, -10.0))
            .pivot(egui::Align2::LEFT_BOTTOM)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(egui::RichText::new(format!("{title}  then…")).strong().color(ACCENT));
                    egui::Grid::new("prefix-grid").num_columns(8).spacing([10.0, 3.0]).show(ui, |ui| {
                        for (i, (key, what)) in items.iter().enumerate() {
                            ui.label(egui::RichText::new(*key).monospace().strong());
                            ui.label(*what);
                            if i % 4 == 3 {
                                ui.end_row();
                            }
                        }
                    });
                    ui.label(egui::RichText::new("Esc cancels").small().weak());
                });
            });
    }
}
