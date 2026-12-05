//! The window: its state, and how one frame is put together.
//!
//! [`App`] owns the editor and the view state. Everything it needs from
//! outside (typesetting, the clipboard, the history, the preferences file)
//! is handed to it as [`Services`], so the same window runs against the
//! real system, in a host's editing session, or in tests with stand-ins.
//!
//! The parts of the window live in the submodules, one concern each.

mod actions;
mod canvas;
mod chrome;
mod dialogs;
mod icon;
mod input;
mod menus;
mod panels;
mod preamble;
mod test_aids;
#[cfg(test)]
mod tests;
mod toolbar;
mod tools;

pub use icon::window_icon;
#[cfg(not(windows))]
pub use icon::ICON_PNG;
pub use test_aids::TestAids;

use crate::clipboard::{Clipboard, SystemClipboard};
use crate::history::{self, History};
use crate::keys::{self, Action, Outcome, Prefix};
use crate::preview::{Preview, PreviewState};
use crate::session::Session;
use crate::settings::{FileStore, Settings, SettingsStore, Theme, DEFAULT_ZOOM};
use eframe::egui::{self, Color32, Key, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use miktexit_core::editor::Editor;
use miktexit_core::model::{Hull, Node};
use miktexit_core::symbols::{self, Class};
use miktexit_core::{commands, parse_formula, parse_formula_with, Macros};
use miktexit_layout::raster::{self, Palette};
use miktexit_layout::{Engine, Layout, MathFont};
use miktexit_render::{export, Format, MikTex, Typesetter};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tools::{Slot, Tool, BAR, SECTIONS};

pub const ACCENT: Color32 = Color32::from_rgb(58, 124, 232);
/// Pixels per point for saved images: 300 dpi.
const SAVE_SCALE: f32 = 300.0 / 72.0;
/// How long a message stays on the status line.
const MESSAGE_SECS: f32 = 4.0;
/// Starting widths of the side panels. The window grows by this much when
/// a panel opens and shrinks again when it closes, so the editor keeps
/// its room.
const HISTORY_WIDTH: f32 = 220.0;
const SYMBOLS_WIDTH: f32 = 236.0;
/// The name the math fonts go by in the interface, when they were found.
const MATH_FAMILY: &str = "math";
const PREVIEW_WIDTH: f32 = 400.0;

/// What the window uses but does not own the workings of.
pub struct Services {
    pub typesetter: Arc<dyn Typesetter>,
    pub clipboard: Box<dyn Clipboard>,
    pub history: History,
    pub settings: Box<dyn SettingsStore>,
}

impl Services {
    /// The real thing: MiKTeX, the Windows clipboard, the user's files.
    pub fn system() -> Services {
        Services {
            typesetter: Arc::new(MikTex),
            clipboard: Box::new(SystemClipboard),
            history: History::load(),
            settings: Box::new(FileStore::for_user(true)),
        }
    }

    /// Reads the user's preferences and history but changes nothing: for
    /// scripted runs and for sessions that override a preference.
    pub fn look_only() -> Services {
        Services {
            history: History::read_only(),
            settings: Box::new(FileStore::for_user(false)),
            ..Services::system()
        }
    }

    /// The real typesetter and clipboard, but nothing of the user's: an
    /// empty history and default preferences, neither read nor written.
    /// For demonstrations and pictures of the window.
    pub fn clean() -> Services {
        Services { history: History::in_memory(), settings: Box::new(FileStore::nowhere()), ..Services::system() }
    }

    /// Nothing outside the program is read or written: stand-ins for
    /// everything, with the clipboard shared with the caller.
    #[cfg(test)]
    pub fn detached(typesetter: Arc<dyn Typesetter>, clipboard: crate::clipboard::MemoryClipboard) -> Services {
        Services {
            typesetter,
            clipboard: Box::new(clipboard),
            history: History::in_memory(),
            settings: Box::new(crate::settings::MemoryStore::default()),
        }
    }
}

/// Something to do as soon as the formula has been typeset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Deferred {
    Copy(Format),
    Finish,
}

/// The formula drawn into a texture, remade only when something changes.
struct Canvas {
    /// The LaTeX, the size, the theme, and whether TeX rejected a command.
    key: (String, u32, bool, bool),
    texture: egui::TextureHandle,
    layout: Layout,
    /// Texture pixel where the layout's origin (left, baseline) is.
    origin: (f32, f32),
}

pub struct App {
    font: Result<MathFont, String>,
    pub editor: Editor,
    /// Text of the source box (the formula's contents, without its outer
    /// delimiters) and the LaTeX it was last in step with.
    source: String,
    synced: String,
    warnings: Vec<String>,
    pub settings: Settings,
    /// The preferences as last handed to the store.
    settings_saved: String,
    store: Box<dyn SettingsStore>,
    clipboard: Box<dyn Clipboard>,
    canvas: Option<Canvas>,
    preview: Preview,
    history: History,
    /// Set when another program asked for this equation to be edited.
    session: Option<Session>,
    status: String,
    status_at: Instant,
    pub show_shortcuts: bool,
    /// The delimiter and matrix dialogs, and what they are set to.
    pub show_delimiters: bool,
    pub show_matrix: bool,
    delimiters: dialogs::DelimiterChoice,
    matrix: dialogs::MatrixChoice,
    /// The preamble in use, and the macros the editor read from it.
    preamble: String,
    macros: Arc<Macros>,
    /// The text in the preamble window, applied or not.
    preamble_draft: String,
    pub show_preamble: bool,
    /// The preamble came with a picture being edited: it is not written
    /// to the user's preferences.
    preamble_borrowed: bool,
    /// Which side panels the window has already made room for.
    panels_sized: (bool, bool, bool),
    symbol_search: String,
    history_search: String,
    focus_canvas: bool,
    /// LyX-style key sequence in progress, and when it started.
    pub prefix: Prefix,
    pub prefix_at: Instant,
    /// Horizontal position kept across consecutive Up/Down presses.
    goal_x: Option<f32>,
    /// Toolbar icons for the current theme and display scale, by LaTeX.
    icons: Option<(bool, u32, HashMap<&'static str, egui::TextureHandle>)>,
    /// Small pictures of history entries.
    thumbs: HashMap<(String, bool), egui::TextureHandle>,
    /// A drag out of the window has just ended. The mouse button was
    /// released somewhere else, so the window has to be told.
    release_pointer: bool,
    /// Asked for while the typesetter was still working.
    deferred: Option<Deferred>,
    /// When the user last typed or clicked; keeps the caret solid meanwhile.
    last_activity: Instant,
    /// Where the formula was last drawn: screen position of its origin and
    /// screen points per layout pixel.
    view: Option<(Pos2, f32)>,
    started: Instant,
    pub aids: TestAids,
}

impl App {
    pub fn new(
        ctx: &egui::Context,
        font: Result<MathFont, String>,
        initial: &str,
        started: Instant,
        services: Services,
    ) -> Self {
        if let Ok(f) = &font {
            // Let the UI font show math glyphs in the symbol panel.
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("math".into(), egui::FontData::from_static(f.data()));
            let mut names = vec!["math".to_string()];
            for (i, data) in f.fallback_data().into_iter().enumerate() {
                names.push(format!("math-{}", i + 2));
                fonts.font_data.insert(names[i + 1].clone(), egui::FontData::from_static(data));
            }
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().extend(names.iter().cloned());
            }
            // The math fonts alone, for symbols shown as they are typeset.
            fonts.families.insert(egui::FontFamily::Name(MATH_FAMILY.into()), names);
            ctx.set_fonts(fonts);
        }
        style(ctx);

        let Services { typesetter, clipboard, history, settings: store } = services;
        let settings = store.load().map(|text| Settings::parse(&text)).unwrap_or_default();
        ctx.set_theme(match settings.theme {
            Theme::Light => egui::ThemePreference::Light,
            Theme::Dark => egui::ThemePreference::Dark,
            Theme::System => egui::ThemePreference::System,
        });

        let (editor, warnings) =
            if initial.trim().is_empty() { (Editor::default(), Vec::new()) } else { Editor::from_latex(initial) };
        let source = editor.body_latex();
        let preamble = settings.preamble.clone();
        let mut app = App {
            font,
            editor,
            synced: source.clone(),
            source,
            warnings,
            settings,
            settings_saved: String::new(),
            store,
            clipboard,
            canvas: None,
            preview: Preview::new(ctx.clone(), typesetter),
            history,
            session: None,
            status: String::new(),
            status_at: Instant::now(),
            show_shortcuts: false,
            show_delimiters: false,
            show_matrix: false,
            delimiters: Default::default(),
            matrix: Default::default(),
            preamble: String::new(),
            macros: Arc::new(Macros::none()),
            preamble_draft: String::new(),
            show_preamble: false,
            preamble_borrowed: false,
            panels_sized: (false, false, false),
            symbol_search: String::new(),
            history_search: String::new(),
            focus_canvas: true,
            prefix: Prefix::None,
            prefix_at: Instant::now(),
            goal_x: None,
            icons: None,
            thumbs: HashMap::new(),
            release_pointer: false,
            deferred: None,
            last_activity: Instant::now(),
            view: None,
            started,
            aids: TestAids::default(),
        };
        app.use_preamble(&preamble);
        app.source = app.editor.body_latex();
        app.synced = app.source.clone();
        app
    }

    /// Turns this window into an editing session for another program.
    pub fn with_session(mut self, session: Session) -> Self {
        // A preamble named on the command line wins over the picture's.
        if let Some(preamble) = session.preamble().filter(|_| !self.preamble_borrowed) {
            self.borrow_preamble(preamble);
        }
        self.session = Some(session);
        self
    }

    /// Presses Done for the user as soon as the equation has been typeset.
    pub fn finish_when_typeset(&mut self) {
        self.deferred = Some(Deferred::Finish);
    }

    /// Hands the preferences to the store when they have changed.
    fn save_settings(&mut self, ctx: &egui::Context) {
        self.settings.theme = match ctx.options(|o| o.theme_preference) {
            egui::ThemePreference::Light => Theme::Light,
            egui::ThemePreference::Dark => Theme::Dark,
            egui::ThemePreference::System => Theme::System,
        };
        let text = self.settings.to_text();
        // Not while something is being dragged.
        if text == self.settings_saved || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        self.store.save(&text);
        self.settings_saved = text;
    }

    /// How formulas are typeset right now: the preamble and the colours.
    fn tex_options(&self) -> miktexit_render::Options {
        miktexit_render::Options {
            preamble: self.preamble.clone(),
            color: self.settings.color,
            background: self.settings.background,
            ..Default::default()
        }
    }

    fn say(&mut self, message: impl Into<String>) {
        self.status = message.into();
        self.status_at = Instant::now();
    }

    /// Carries out what was asked for while typesetting was under way.
    fn run_deferred(&mut self, ctx: &egui::Context) {
        let Some(deferred) = self.deferred else { return };
        if self.preview.current().is_some() {
            self.deferred = None;
            match deferred {
                Deferred::Copy(format) => self.copy_as(format),
                Deferred::Finish => self.finish_session(ctx),
            }
        } else if !self.preview.is_pending() {
            self.deferred = None;
            self.say("Not done: LaTeX reported an error");
        }
    }
}

/// The look of the window.
fn style(ctx: &egui::Context) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(6.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 4.0);
        style.spacing.menu_margin = egui::Margin::same(6.0);
        let round = Rounding::same(6.0);
        let w = &mut style.visuals.widgets;
        for v in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            v.rounding = round;
        }
        style.visuals.window_rounding = Rounding::same(8.0);
        style.visuals.menu_rounding = Rounding::same(8.0);
        style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.45);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        style.visuals.hyperlink_color = ACCENT;
    });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if std::mem::take(&mut self.release_pointer) {
            let pos = ctx.pointer_latest_pos().unwrap_or_default();
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: raw.modifiers,
            });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // The equation on screen when the app closes is worth keeping.
        self.history.add(&self.editor.latex());
    }
}

impl App {
    /// Widens the window when a side panel opens and narrows it again when
    /// one closes, unless the window is maximised.
    fn make_room_for_panels(&mut self, ctx: &egui::Context) {
        let now = (self.settings.history, self.settings.symbols, self.settings.preview);
        if now == self.panels_sized {
            return;
        }
        let change = |was: bool, is: bool, width: f32| match (was, is) {
            (false, true) => width,
            (true, false) => -width,
            _ => 0.0,
        };
        let delta = change(self.panels_sized.0, now.0, HISTORY_WIDTH)
            + change(self.panels_sized.1, now.1, SYMBOLS_WIDTH)
            + change(self.panels_sized.2, now.2, PREVIEW_WIDTH);
        self.panels_sized = now;
        let (size, maximized) = ctx.input(|i| {
            let v = i.viewport();
            // Wayland does not say where the window is, so there the size
            // of the drawing area stands in.
            let size = v.inner_rect.map_or(i.screen_rect().size(), |r| r.size());
            (Some(size), v.maximized.unwrap_or(false) || v.fullscreen.unwrap_or(false))
        });
        if let (Some(size), false) = (size, maximized) {
            let width = (size.x + delta).max(520.0);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(width, size.y)));
        }
    }

    /// Draws the whole window and handles its input.
    fn ui(&mut self, ctx: &egui::Context) {
        if let Err(message) = &self.font {
            let message = message.clone();
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.add_space(30.0);
                ui.heading("miktexit cannot start");
                ui.add_space(8.0);
                ui.label(message);
                ui.label(format!("miktexit needs {} on PATH, with the Latin Modern Math font (lm-math).", miktexit_render::TEX));
            });
            return;
        }

        self.open_dropped(ctx);
        self.preview.set_options(self.tex_options());
        self.preview.request(&self.editor.latex(), ctx.pixels_per_point());
        self.run_deferred(ctx);
        if ctx.input(|i| i.key_pressed(Key::F1)) {
            self.show_shortcuts = !self.show_shortcuts;
        }

        self.make_room_for_panels(ctx);
        egui::TopBottomPanel::top("menu").show(ctx, |ui| self.menu_bar(ui));
        if self.settings.toolbar {
            egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
                ui.add_space(2.0);
                self.toolbar(ui);
                ui.add_space(2.0);
            });
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| self.status_bar(ui));
        egui::TopBottomPanel::bottom("controls").show(ctx, |ui| {
            ui.add_space(5.0);
            self.controls(ui);
            ui.add_space(5.0);
        });
        if self.settings.history {
            egui::SidePanel::left("history")
                .resizable(true)
                .default_width(HISTORY_WIDTH)
                .width_range(160.0..=420.0)
                .show(ctx, |ui| self.history_panel(ui));
        }
        if self.settings.symbols {
            egui::SidePanel::right("symbols")
                .resizable(true)
                .default_width(SYMBOLS_WIDTH)
                .width_range(150.0..=420.0)
                .show(ctx, |ui| self.symbols_panel(ui));
        }
        if self.settings.preview {
            egui::SidePanel::right("preview")
                .resizable(true)
                .default_width(PREVIEW_WIDTH)
                .width_range(160.0..=600.0)
                .show(ctx, |ui| self.preview_panel(ui));
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            let full = ui.available_rect_before_wrap();
            if !self.settings.source {
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(full), |ui| self.canvas(ui));
                return;
            }
            // Editor on top, source below, with a draggable divider.
            const HANDLE: f32 = 9.0;
            let canvas_h = (full.height() * self.settings.split).clamp(90.0, (full.height() - 60.0).max(90.0));
            let canvas_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), canvas_h));
            let handle_rect = Rect::from_min_size(canvas_rect.left_bottom(), Vec2::new(full.width(), HANDLE));
            let bottom = Rect::from_min_max(handle_rect.left_bottom(), full.max);

            let handle = ui.interact(handle_rect, ui.id().with("split"), Sense::drag());
            let active = handle.hovered() || handle.dragged();
            if active {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            let grip =
                if active { ACCENT.gamma_multiply(0.8) } else { ui.visuals().widgets.noninteractive.bg_stroke.color };
            ui.painter().rect_filled(Rect::from_center_size(handle_rect.center(), Vec2::new(44.0, 3.0)), 2.0, grip);
            if handle.dragged() {
                self.settings.split = ((canvas_h + handle.drag_delta().y) / full.height()).clamp(0.2, 0.85);
            }
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(canvas_rect), |ui| self.canvas(ui));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bottom), |ui| self.source_box(ui));
        });
        if self.show_shortcuts {
            self.shortcuts_window(ctx);
        }
        if self.show_preamble {
            self.preamble_window(ctx);
        }
        if self.show_delimiters {
            self.delimiter_window(ctx);
        }
        if self.show_matrix {
            self.matrix_window(ctx);
        }
        self.save_settings(ctx);
        self.aids.frame(ctx, self.started, self.preview.is_pending());
    }
}
