//! The toolbar: icons drawn by the layout engine, and dropdowns.

use super::*;

impl App {
    pub(super) fn ensure_icons(&mut self, ctx: &egui::Context) {
        let Ok(font) = &self.font else { return };
        let dark = ctx.style().visuals.dark_mode;
        let ppp = ctx.pixels_per_point();
        let scale = (ppp * 100.0) as u32;
        if self.icons.as_ref().is_some_and(|(d, s, _)| *d == dark && *s == scale) {
            return;
        }
        let engine = Engine::new(font, (17.0 * ppp).round());
        let palette = if dark { Palette::DARK } else { Palette::LIGHT };
        let mut textures = HashMap::new();
        let mut add = |latex: &'static str| {
            let layout = engine.layout(&parse_formula(&format!("${latex}$")).value);
            let (pixmap, _, _) = raster::render(&layout, font, 1.0, &palette, None);
            let image = egui::ColorImage::from_rgba_premultiplied(
                [pixmap.width() as usize, pixmap.height() as usize],
                pixmap.data(),
            );
            textures.insert(latex, ctx.load_texture(format!("icon-{latex}"), image, egui::TextureOptions::LINEAR));
        };
        for slot in BAR.iter().flat_map(|g| g.iter()) {
            match slot {
                Slot::One(t) => add(t.icon),
                Slot::Many { icon, items, .. } => {
                    add(icon);
                    items.iter().for_each(|t| add(t.icon));
                }
            }
        }
        self.icons = Some((dark, scale, textures));
    }

    /// A toolbar button showing a small formula, optionally with a
    /// dropdown mark.
    pub(super) fn icon_button(ui: &mut egui::Ui, texture: &egui::TextureHandle, dropdown: bool) -> egui::Response {
        let ppp = ui.ctx().pixels_per_point();
        let size = Vec2::new(if dropdown { 42.0 } else { 34.0 }, 32.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let area = if dropdown { Rect::from_min_max(rect.min, rect.max - Vec2::new(10.0, 0.0)) } else { rect };
        let image = texture.size_vec2() / ppp;
        let fit = ((area.width() - 6.0) / image.x).min((area.height() - 6.0) / image.y).min(1.0);
        ui.painter().image(
            texture.id(),
            Rect::from_center_size(area.center(), image * fit),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        if dropdown {
            let c = Pos2::new(rect.right() - 8.0, rect.center().y + 1.0);
            let points = vec![c + Vec2::new(-3.5, -2.0), c + Vec2::new(3.5, -2.0), c + Vec2::new(0.0, 2.5)];
            ui.painter().add(egui::Shape::convex_polygon(points, ui.visuals().weak_text_color(), Stroke::NONE));
        }
        response
    }

    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        self.ensure_icons(ui.ctx());
        let mut chosen: Option<&'static Tool> = None;
        let mut grid_action = None;
        let in_grid = self.editor.in_grid();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(2.0, 4.0);
            let Some((_, _, icons)) = &self.icons else { return };
            for (g, group) in BAR.iter().enumerate() {
                if g > 0 {
                    ui.separator();
                }
                for slot in *group {
                    match slot {
                        Slot::One(t) => {
                            let Some(texture) = icons.get(t.icon) else { continue };
                            let tip = if t.keys.is_empty() { t.tip.to_string() } else { format!("{}\n{}", t.tip, t.keys) };
                            if Self::icon_button(ui, texture, false).on_hover_text_at_pointer(tip).clicked() {
                                chosen = Some(t);
                            }
                        }
                        Slot::Many { icon, tip, items } => {
                            let Some(texture) = icons.get(icon) else { continue };
                            let id = ui.make_persistent_id(*tip);
                            let response = Self::icon_button(ui, texture, true).on_hover_text_at_pointer(*tip);
                            if response.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(id));
                            }
                            egui::popup_below_widget(ui, id, &response, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                                ui.set_min_width(190.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                                    for t in *items {
                                        let Some(texture) = icons.get(t.icon) else { continue };
                                        let tip =
                                            if t.keys.is_empty() { t.tip.to_string() } else { format!("{}\n{}", t.tip, t.keys) };
                                        if Self::icon_button(ui, texture, false).on_hover_text_at_pointer(tip).clicked() {
                                            chosen = Some(t);
                                        }
                                    }
                                });
                            });
                        }
                    }
                }
            }
            // Row and column buttons only while the cursor is in a grid.
            if in_grid {
                ui.separator();
                for (label, tip, action) in [
                    ("+ Row", "Add a row  (Ctrl+Enter)", Action::RowAdd),
                    ("+ Col", "Add a column  (Alt+M C I)", Action::ColumnAdd),
                    ("− Row", "Delete this row  (Alt+M W D)", Action::RowDelete),
                    ("− Col", "Delete this column  (Alt+M C D)", Action::ColumnDelete),
                ] {
                    if ui.add(egui::Button::new(label).frame(false)).on_hover_text_at_pointer(tip).clicked() {
                        grid_action = Some(action);
                    }
                }
            }
        });
        if let Some(t) = chosen {
            self.use_tool(t);
        }
        if let Some(action) = grid_action {
            self.apply(action);
        }
    }
}
