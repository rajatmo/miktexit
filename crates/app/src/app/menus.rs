//! The menu bar.

use super::*;

impl App {
    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::menu::bar(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.add(egui::Button::new("New").shortcut_text("Ctrl+N")).clicked() {
                    self.new_formula();
                    ui.close_menu();
                }
                if ui
                    .add(egui::Button::new("Open…").shortcut_text("Ctrl+O"))
                    .on_hover_text_at_pointer("Open the equation in a picture made by miktexit, or a LaTeX file.\nA file can also be dropped on the window.")
                    .clicked()
                {
                    ui.close_menu();
                    self.open_dialog();
                }
                ui.separator();
                if ui.add(egui::Button::new("Save as PDF…").shortcut_text("Ctrl+S")).clicked() {
                    ui.close_menu();
                    self.save_as(Format::Pdf);
                }
                ui.menu_button("Save as", |ui| self.format_menu(ui, false));
                ui.separator();
                if ui.button("Exit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui.add_enabled(self.editor.can_undo(), egui::Button::new("Undo").shortcut_text("Ctrl+Z")).clicked() {
                    self.editor.undo();
                    ui.close_menu();
                }
                if ui.add_enabled(self.editor.can_redo(), egui::Button::new("Redo").shortcut_text("Ctrl+Y")).clicked() {
                    self.editor.redo();
                    ui.close_menu();
                }
                ui.separator();
                if ui.add(egui::Button::new("Select all").shortcut_text("Ctrl+A")).clicked() {
                    self.editor.select_all();
                    self.focus_canvas = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.add(egui::Button::new("Copy equation as SVG").shortcut_text("Ctrl+Shift+C")).clicked() {
                    ui.close_menu();
                    self.copy_as(Format::Svg);
                }
                ui.menu_button("Copy equation as", |ui| self.format_menu(ui, true));
                if ui.add(egui::Button::new("Copy LaTeX").shortcut_text("Ctrl+Shift+L")).clicked() {
                    ui.close_menu();
                    self.copy_latex();
                }
            });
            ui.menu_button("Insert", |ui| {
                let mut chosen: Option<&Tool> = None;
                for group in BAR {
                    for slot in *group {
                        match slot {
                            Slot::One(t) => {
                                if ui.add(egui::Button::new(t.tip).shortcut_text(t.keys)).clicked() {
                                    chosen = Some(t);
                                }
                            }
                            Slot::Many { tip, items, .. } => {
                                ui.menu_button(*tip, |ui| {
                                    for t in *items {
                                        if ui.add(egui::Button::new(t.tip).shortcut_text(t.keys)).clicked() {
                                            chosen = Some(t);
                                        }
                                    }
                                });
                            }
                        }
                    }
                    ui.separator();
                }
                if ui.add(egui::Button::new("Thin space").shortcut_text("Ctrl+Space")).clicked() {
                    self.apply(Action::Insert(","));
                    ui.close_menu();
                }
                if let Some(t) = chosen {
                    self.use_tool(t);
                    ui.close_menu();
                }
            });
            ui.menu_button("Formula", |ui| {
                self.type_menu(ui);
                ui.separator();
                if ui.add(egui::Button::new("Cycle limits").shortcut_text("Alt+M L")).clicked() {
                    self.apply(Action::Limits);
                    ui.close_menu();
                }
                ui.add_enabled_ui(self.editor.in_grid(), |ui| {
                    ui.menu_button("Rows and columns", |ui| self.grid_menu(ui));
                });
                ui.separator();
                if ui.button("Preamble and macros…").clicked() {
                    self.show_preamble = true;
                    ui.close_menu();
                }
            });
            ui.menu_button("View", |ui| {
                ui.checkbox(&mut self.settings.symbols, "Symbols");
                ui.checkbox(&mut self.settings.history, "History");
                ui.checkbox(&mut self.settings.preview, "Typeset preview");
                ui.separator();
                ui.checkbox(&mut self.settings.source, "LaTeX source");
                ui.checkbox(&mut self.settings.toolbar, "Toolbar");
                ui.separator();
                if ui.add(egui::Button::new("Zoom in").shortcut_text("Ctrl++")).clicked() {
                    self.settings.set_zoom(self.settings.zoom * 1.15);
                }
                if ui.add(egui::Button::new("Zoom out").shortcut_text("Ctrl+-")).clicked() {
                    self.settings.set_zoom(self.settings.zoom / 1.15);
                }
                if ui.add(egui::Button::new("Actual size").shortcut_text("Ctrl+0")).clicked() {
                    self.settings.set_zoom(DEFAULT_ZOOM);
                    ui.close_menu();
                }
                ui.separator();
                let mut pref = ui.ctx().options(|o| o.theme_preference);
                for (label, value) in [
                    ("Follow Windows theme", egui::ThemePreference::System),
                    ("Light", egui::ThemePreference::Light),
                    ("Dark", egui::ThemePreference::Dark),
                ] {
                    if ui.radio_value(&mut pref, value, label).clicked() {
                        ui.ctx().set_theme(value);
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.add(egui::Button::new("Keyboard shortcuts").shortcut_text("F1")).clicked() {
                    self.show_shortcuts = true;
                    ui.close_menu();
                }
            });
        });
    }

    /// The nine formats, for copying or for saving.
    pub(super) fn format_menu(&mut self, ui: &mut egui::Ui, copy: bool) {
        for f in Format::ALL {
            let label = if copy { f.label().to_string() } else { format!("{}…", f.label()) };
            if ui.button(label).on_hover_text_at_pointer(f.description()).clicked() {
                ui.close_menu();
                if copy {
                    self.copy_as(f);
                } else {
                    self.save_as(f);
                }
            }
        }
    }

    pub(super) fn type_menu(&mut self, ui: &mut egui::Ui) {
        for (label, keys, hull) in [
            ("Inline", "Alt+M T I", Hull::Inline),
            ("Display", "Alt+M T D", Hull::Display),
            ("Aligned equations (align*)", "Alt+M T A", Hull::Env("align*".into())),
            ("Centred lines (gather*)", "Alt+M T G", Hull::Env("gather*".into())),
            ("Long equation (multline*)", "Alt+M T M", Hull::Env("multline*".into())),
        ] {
            let selected = self.editor.formula().hull == hull;
            if ui.add(egui::Button::new(label).selected(selected).shortcut_text(keys)).clicked() {
                self.editor.set_hull(hull);
                self.focus_canvas = true;
                ui.close_menu();
            }
        }
    }

    pub(super) fn grid_menu(&mut self, ui: &mut egui::Ui) {
        use miktexit_core::editor::GridFeature as G;
        let groups: [&[(&str, &str, Action)]; 4] = [
            &[
                ("Add row", "Alt+M W I", Action::RowAdd),
                ("Delete row", "Alt+M W D", Action::RowDelete),
                ("Copy row", "Alt+M W C", Action::RowCopy),
                ("Swap row with the next", "Alt+M W S", Action::RowSwap),
            ],
            &[
                ("Add column", "Alt+M C I", Action::ColumnAdd),
                ("Delete column", "Alt+M C D", Action::ColumnDelete),
                ("Copy column", "Alt+M C C", Action::ColumnCopy),
                ("Swap column with the next", "Alt+M C S", Action::ColumnSwap),
            ],
            &[
                ("Add line above", "Alt+M W A", Action::Grid(G::HlineAbove(true))),
                ("Add line below", "Alt+M W Z", Action::Grid(G::HlineBelow(true))),
                ("Add line on the left", "Alt+M C A", Action::Grid(G::VlineLeft(true))),
                ("Add line on the right", "Alt+M C Z", Action::Grid(G::VlineRight(true))),
                ("Remove line above", "Alt+M W E", Action::Grid(G::HlineAbove(false))),
                ("Remove line below", "Alt+M W X", Action::Grid(G::HlineBelow(false))),
                ("Remove line on the left", "Alt+M C E", Action::Grid(G::VlineLeft(false))),
                ("Remove line on the right", "Alt+M C X", Action::Grid(G::VlineRight(false))),
            ],
            &[
                ("Align column left", "Alt+M C L", Action::Grid(G::Align('l'))),
                ("Align column centre", "Alt+M C M", Action::Grid(G::Align('c'))),
                ("Align column right", "Alt+M C R", Action::Grid(G::Align('r'))),
                ("Top row on the line", "Alt+M W T", Action::Grid(G::Valign('t'))),
                ("Middle on the line", "Alt+M W M", Action::Grid(G::Valign('c'))),
                ("Bottom row on the line", "Alt+M W B", Action::Grid(G::Valign('b'))),
            ],
        ];
        for (i, group) in groups.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            for (label, keys, action) in *group {
                if ui.add(egui::Button::new(*label).shortcut_text(*keys)).clicked() {
                    self.apply(*action);
                    ui.close_menu();
                }
            }
        }
    }
}
