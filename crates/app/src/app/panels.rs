//! The side panels: symbols, history and the typeset preview.

use super::*;

impl App {

    /// Header of a side panel: its title and a close button. Returns false
    /// when it was closed.
    pub(super) fn panel_header(ui: &mut egui::Ui, title: &str) -> bool {
        let mut open = true;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.strong(title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new("×").frame(false)).on_hover_text_at_pointer("Close this panel").clicked() {
                    open = false;
                }
            });
        });
        open
    }

    pub(super) fn symbols_panel(&mut self, ui: &mut egui::Ui) {
        if !Self::panel_header(ui, "Symbols") {
            self.settings.symbols = false;
            self.focus_canvas = true;
        }
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.symbol_search).hint_text("Find a symbol…").desired_width(f32::INFINITY),
        );
        let query = self.symbol_search.trim().trim_start_matches('\\').to_lowercase();
        let is_arrow = |c: char| matches!(c as u32, 0x2190..=0x21FF | 0x27F5..=0x27FF);
        // U+03F6 is in the Greek block, but is the relation `\backepsilon`.
        let is_greek = |c: char| matches!(c as u32, 0x0370..=0x03F5 | 0x1D6E2..=0x1D71B);
        let section_of = |s: &symbols::Symbol| match s.class {
            // The two large packages have a section each, as in LyX.
            _ if s.package == Some("wasysym") => 7,
            _ if s.package == Some("stmaryrd") => 8,
            _ if is_greek(s.ch) => 0,
            Class::Bin => 1,
            Class::Rel if is_arrow(s.ch) => 3,
            Class::Rel => 2,
            Class::Op => 4,
            _ => 5,
        };
        let usable = |s: &symbols::Symbol| {
            s.name.chars().all(|c| c.is_ascii_alphabetic())
                && self.font.as_ref().is_ok_and(|f| f.glyph_id(s.ch).is_some())
        };
        // Drawn in the math font, lowercase Greek slanted, as TeX sets it.
        let family = if self.font.is_ok() { egui::FontFamily::Name(MATH_FAMILY.into()) } else { egui::FontFamily::Proportional };
        let cell = |ui: &mut egui::Ui, s: &symbols::Symbol| {
            let shown = egui::RichText::new(math_italic(s.ch).to_string()).font(egui::FontId::new(18.0, family.clone()));
            let button = egui::Button::new(shown)
                .frame(false)
                .min_size(Vec2::new(30.0, 30.0));
            ui.add(button).on_hover_text_at_pointer(format!("\\{}", s.name)).clicked()
        };
        let mut chosen: Option<&'static str> = None;

        egui::ScrollArea::vertical().id_salt("symbols").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
            if !query.is_empty() {
                // One flat grid of matches while searching.
                let mut first = None;
                let mut shown = 0;
                ui.horizontal_wrapped(|ui| {
                    for s in symbols::all().filter(|s| usable(s) && s.name.to_lowercase().contains(&query)) {
                        first.get_or_insert(s.name);
                        shown += 1;
                        if cell(ui, s) {
                            chosen = Some(s.name);
                        }
                    }
                });
                if shown == 0 {
                    ui.weak("No symbol with that name.");
                }
                // Enter inserts the first match.
                if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    chosen = chosen.or(first);
                }
                return;
            }
            if !self.settings.recent.is_empty() {
                ui.weak("Recent");
                ui.horizontal_wrapped(|ui| {
                    for s in self.settings.recent.iter().filter_map(|n| symbols::lookup(n)) {
                        if cell(ui, s) {
                            chosen = Some(s.name);
                        }
                    }
                });
                ui.add_space(4.0);
            }
            for (i, title) in SECTIONS.iter().enumerate() {
                egui::CollapsingHeader::new(*title).default_open(i == 0).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                        if i == 6 {
                            for (name, _) in symbols::FUNCTIONS {
                                if ui.add(egui::Button::new(*name).frame(false)).clicked() {
                                    chosen = Some(name);
                                }
                            }
                            return;
                        }
                        for s in symbols::all().filter(|s| usable(s) && section_of(s) == i) {
                            if cell(ui, s) {
                                chosen = Some(s.name);
                            }
                        }
                    });
                });
            }
        });
        if let Some(name) = chosen {
            self.insert_symbol(name);
        }
    }

    /// A small picture of a formula for the history list.
    pub(super) fn thumbnail(&mut self, ctx: &egui::Context, latex: &str) -> Option<egui::TextureHandle> {
        let dark = ctx.style().visuals.dark_mode;
        let key = (latex.to_string(), dark);
        if let Some(t) = self.thumbs.get(&key) {
            return Some(t.clone());
        }
        let font = self.font.as_ref().ok()?;
        if self.thumbs.len() > 400 {
            self.thumbs.clear();
        }
        let ppp = ctx.pixels_per_point();
        let layout = Engine::new(font, (15.0 * ppp).round())
            .with_macros(&self.macros)
            .layout(&parse_formula_with(latex, &self.macros).value);
        let palette = if dark { Palette::DARK } else { Palette::LIGHT }.trusting();
        let (pixmap, _, _) = raster::render(&layout, font, 2.0, &palette, None);
        let image =
            egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
        let texture = ctx.load_texture("thumb", image, egui::TextureOptions::LINEAR);
        self.thumbs.insert(key, texture.clone());
        Some(texture)
    }

    pub(super) fn history_panel(&mut self, ui: &mut egui::Ui) {
        if !Self::panel_header(ui, "History") {
            self.settings.history = false;
            self.focus_canvas = true;
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.history_search)
                .hint_text("Search the LaTeX…")
                .desired_width(f32::INFINITY),
        );
        if self.history.is_empty() {
            ui.add_space(8.0);
            ui.weak("Equations you copy or save appear here, and so does the one you leave when you start a new one.");
            return;
        }
        let query = self.history_search.trim().to_lowercase();
        let entries: Vec<(usize, history::Entry)> = self
            .history
            .entries()
            .iter()
            .enumerate()
            .filter(|(_, e)| query.is_empty() || e.latex.to_lowercase().contains(&query))
            .map(|(i, e)| (i, e.clone()))
            .collect();
        let ppp = ui.ctx().pixels_per_point();
        let mut load = None;
        let mut remove = None;
        let footer = 30.0;
        let height = (ui.available_height() - footer).max(60.0);
        egui::ScrollArea::vertical().id_salt("history").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
            if entries.is_empty() {
                ui.weak("Nothing matches.");
            }
            for (index, entry) in &entries {
                let texture = self.thumbnail(ui.ctx(), &entry.latex);
                let width = ui.available_width();
                let image = texture.as_ref().map(|t| t.size_vec2() / ppp).unwrap_or(Vec2::new(40.0, 20.0));
                let fit = ((width - 16.0) / image.x).min(44.0 / image.y).min(1.0);
                let image = image * fit;
                let row_h = image.y + 26.0;
                let (rect, response) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
                // Whether the pointer is over the row is asked of its place,
                // not of the row: the remove button lies on top of it and
                // takes the hover, and a button that is only there while
                // the row is hovered would then come and go every frame.
                let hovered = ui.rect_contains_pointer(rect);
                if hovered {
                    ui.painter().rect_filled(rect, 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
                }
                if let Some(t) = &texture {
                    ui.painter().image(
                        t.id(),
                        Rect::from_min_size(rect.min + Vec2::new(8.0, 6.0), image),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                ui.painter().text(
                    rect.left_bottom() + Vec2::new(8.0, -4.0),
                    egui::Align2::LEFT_BOTTOM,
                    history::age(entry.time),
                    egui::FontId::proportional(11.0),
                    ui.visuals().weak_text_color(),
                );
                if hovered {
                    let x = Rect::from_min_size(rect.right_top() + Vec2::new(-24.0, 4.0), Vec2::splat(20.0));
                    if ui.put(x, egui::Button::new("×").frame(false)).on_hover_text_at_pointer("Remove from history").clicked() {
                        remove = Some(*index);
                    }
                }
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.on_hover_text_at_pointer(entry.latex.trim()).clicked() && remove.is_none() {
                    load = Some(entry.latex.clone());
                }
            }
        });
        ui.horizontal(|ui| {
            ui.weak(format!("{} equations", self.history.entries().len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("Clear…", |ui| {
                    ui.label("Remove every equation from the history?");
                    if ui.button("Clear history").clicked() {
                        self.history.clear();
                        ui.close_menu();
                    }
                });
            });
        });
        if let Some(i) = remove {
            self.history.remove(i);
        } else if let Some(latex) = load {
            self.load_from_history(&latex);
        }
    }

    pub(super) fn preview_panel(&mut self, ui: &mut egui::Ui) {
        if !Self::panel_header(ui, if cfg!(windows) { "Typeset by MiKTeX" } else { "Typeset by TeX" }) {
            self.settings.preview = false;
            self.focus_canvas = true;
        }
        // On white paper, as it will mostly be pasted; on dark paper when
        // the equation itself is light and has no background of its own,
        // or it could not be seen.
        let light = |[r, g, b]: [u8; 3]| 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 > 150.0;
        let paper = match (self.settings.color, self.settings.background) {
            (Some(colour), None) if light(colour) => Color32::from_rgb(38, 40, 46),
            _ => Color32::WHITE,
        };
        let rect = ui.available_rect_before_wrap();
        let mut drag_out = false;
        let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
        ui.painter().rect(rect.shrink(0.5), 8.0, paper, Stroke::new(1.0_f32, border));
        let inner = rect.shrink(10.0);
        match self.preview.state() {
            PreviewState::Idle => {
                ui.painter().text(
                    inner.center(),
                    egui::Align2::CENTER_CENTER,
                    "The typeset equation appears here.",
                    egui::FontId::proportional(13.0),
                    Color32::from_gray(150),
                );
            }
            PreviewState::Working => {
                ui.put(Rect::from_center_size(inner.center(), Vec2::splat(22.0)), egui::Spinner::new().color(ACCENT));
            }
            PreviewState::Failed(message) => {
                let message = message.clone();
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::both().id_salt("error").show(ui, |ui| {
                        ui.label(egui::RichText::new(message).monospace().color(Color32::from_rgb(190, 40, 40)));
                    });
                });
            }
            PreviewState::Ready { texture, stale } => {
                let natural = texture.size_vec2() / ui.ctx().pixels_per_point();
                let fit = (inner.width() / natural.x).min(inner.height() / natural.y).min(1.0);
                let tint = if *stale { Color32::from_white_alpha(90) } else { Color32::WHITE };
                let shown = Rect::from_center_size(inner.center(), natural * fit);
                ui.painter().image(texture.id(), shown, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);
                if crate::dragout::AVAILABLE && !*stale {
                    let grip = ui.interact(shown.expand(6.0), ui.id().with("drag-out"), Sense::drag());
                    drag_out = grip.drag_started();
                    grip.on_hover_cursor(egui::CursorIcon::Grab)
                        .on_hover_text_at_pointer(format!("Drag into another program, as {}", self.settings.drag.label()));
                }
            }
        }
        ui.allocate_rect(rect, Sense::hover());
        if drag_out {
            self.drag_out();
        }
    }
}

/// The slanted form of a lowercase Greek letter, which is how TeX sets it
/// in math; any other character as it is.
fn math_italic(ch: char) -> char {
    let at = |code: u32| char::from_u32(code).unwrap_or(ch);
    match ch {
        'α'..='ω' => at(0x1D6FC + (ch as u32 - 'α' as u32)),
        'ϵ' => at(0x1D716),
        'ϑ' => at(0x1D717),
        'ϰ' => at(0x1D718),
        'ϕ' => at(0x1D719),
        'ϱ' => at(0x1D71A),
        'ϖ' => at(0x1D71B),
        '∂' => at(0x1D715),
        _ => ch,
    }
}
