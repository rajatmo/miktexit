//! miktexit: a LaTeXiT-style equation editor for Windows on MiKTeX.
//!
//! The window shows the WYSIWYG editor with the LaTeX source beneath it,
//! the history on the left and the typeset preview on the right. This
//! file only reads the command line and starts the window; the window
//! itself is in [`app`].

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod clipboard;
#[cfg(not(windows))]
mod desktop;
mod dragout;
mod history;
mod keys;
mod paths;
mod preview;
mod session;
mod settings;

use app::{App, Services};
use eframe::egui;
use keys::Prefix;
use miktexit_embed::app::EXIT_CANCELLED;
use miktexit_layout::MathFont;
use session::Session;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// What the command line asked for.
///
/// ```text
/// miktexit [LATEX | FILE]             FILE: a picture made by miktexit
/// miktexit --edit FILE [--size PT]     edit a picture for another program
/// miktexit --preamble FILE ...         use this preamble, in this window only
/// miktexit --install-desktop-entry     Linux: add miktexit to the applications menu
/// miktexit --remove-desktop-entry      Linux: take it out again
/// ```
///
/// `--keys SCRIPT`, `--finish` (press Done as soon as the equation is
/// typeset), `--screenshot FILE.png`, `--bench-start` and
/// `--show PANEL[,PANEL]` exist for automated testing of the window.
/// `--clean` starts from the defaults with an empty history and writes
/// nothing, for pictures of the window that show nothing of the user's.
#[derive(Default)]
struct Launch {
    initial: String,
    edit: Option<PathBuf>,
    size: Option<f32>,
    preamble: Option<PathBuf>,
    /// `Some(true)` to add the Linux menu entry, `Some(false)` to remove it.
    desktop_entry: Option<bool>,
    keys: Option<String>,
    finish: bool,
    /// Start from the defaults with an empty history, and leave no trace.
    clean: bool,
    screenshot: Option<String>,
    bench: bool,
    show: String,
}

impl Launch {
    fn parse(mut args: impl Iterator<Item = String>) -> Launch {
        let mut launch = Launch::default();
        while let Some(a) = args.next() {
            match a.as_str() {
                "--edit" => launch.edit = args.next().map(PathBuf::from),
                "--size" => launch.size = args.next().and_then(|v| v.parse().ok()),
                "--preamble" => launch.preamble = args.next().map(PathBuf::from),
                "--install-desktop-entry" => launch.desktop_entry = Some(true),
                "--remove-desktop-entry" => launch.desktop_entry = Some(false),
                "--keys" => launch.keys = args.next(),
                "--finish" => launch.finish = true,
                "--clean" => launch.clean = true,
                "--screenshot" => launch.screenshot = args.next(),
                "--bench-start" => launch.bench = true,
                "--show" => launch.show = args.next().unwrap_or_default(),
                _ => launch.initial = a,
            }
        }
        launch
    }

    /// Scripted runs, and sessions that override a preference, must leave
    /// the user's preferences and history as they found them.
    fn services(&self) -> Services {
        if self.clean {
            return Services::clean();
        }
        if self.bench || self.screenshot.is_some() || self.size.is_some() || self.finish {
            Services::look_only()
        } else {
            Services::system()
        }
    }

    /// Applies the options that adjust a freshly made window.
    fn configure(&self, app: &mut App) {
        if let Some(pt) = self.size {
            app.settings.export_pt = pt.clamp(6.0, 144.0);
        }
        if let Some(file) = &self.preamble {
            match std::fs::read_to_string(file) {
                Ok(text) => app.borrow_preamble(&text),
                Err(e) => eprintln!("miktexit: {}: {e}", file.display()),
            }
        }
        if let Some(k) = &self.keys {
            app.editor.apply_keys(k);
        }
        app.aids.screenshot = self.screenshot.clone();
        app.aids.bench = self.bench;
        for panel in self.show.split(',') {
            let s = &mut app.settings;
            match panel {
                "prefix" => {
                    app.prefix = Prefix::Math;
                    app.prefix_at = Instant::now() - std::time::Duration::from_secs(5);
                }
                "shortcuts" => app.show_shortcuts = true,
                "delimiters" => app.show_delimiters = true,
                "matrix" => app.show_matrix = true,
                "preamble" => app.show_preamble = true,
                "symbols" => s.symbols = true,
                "history" => s.history = true,
                "preview" => s.preview = true,
                "all" => (s.symbols, s.history, s.preview) = (true, true, true),
                "default" => {
                    let kept = (s.export_pt, s.zoom);
                    *s = settings::Settings::default();
                    (s.export_pt, s.zoom) = kept;
                }
                _ => {}
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let started = Instant::now();
    let mut launch = Launch::parse(std::env::args().skip(1));

    // A host's editing session: the equation comes from the picture file.
    let saved = Arc::new(AtomicBool::new(false));
    let mut session = None;
    if let Some(file) = &launch.edit {
        match Session::open(file, saved.clone()) {
            Ok((s, latex)) => {
                if !latex.is_empty() {
                    launch.initial = latex;
                }
                session = Some(s);
            }
            Err(message) => {
                eprintln!("miktexit: {message}");
                std::process::exit(1);
            }
        }
    }
    let in_session = session.is_some();
    let title = match &session {
        Some(s) => format!("miktexit: {}", s.file_name()),
        None => "miktexit".to_string(),
    };

    let font = MathFont::from_tex();
    if let Some(install) = launch.desktop_entry {
        #[cfg(not(windows))]
        let done = if install { desktop::install() } else { desktop::remove() };
        #[cfg(windows)]
        let done: Result<String, String> = Err(format!(
            "{} is for Linux; on Windows the installer adds the Start menu entry",
            if install { "--install-desktop-entry" } else { "--remove-desktop-entry" }
        ));
        match done {
            Ok(message) => println!("{message}"),
            Err(message) => {
                eprintln!("miktexit: {message}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([840.0, 540.0])
        .with_min_inner_size([520.0, 340.0])
        .with_title(title);
    if let Some(icon) = app::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "miktexit",
        options,
        Box::new(move |cc| {
            // A file named on the command line is opened, as when a
            // picture is dropped on the program's icon.
            let file = Some(PathBuf::from(&launch.initial)).filter(|p| !launch.initial.is_empty() && p.is_file());
            let initial = if file.is_some() { "" } else { launch.initial.as_str() };
            let mut app = App::new(&cc.egui_ctx, font, initial, started, launch.services());
            if let Some(file) = &file {
                app.open_file(file);
            }
            launch.configure(&mut app);
            if let Some(session) = session {
                app = app.with_session(session);
                if launch.finish {
                    app.finish_when_typeset();
                }
            }
            Ok(Box::new(app))
        }),
    )?;

    if in_session && !saved.load(Ordering::SeqCst) {
        std::process::exit(EXIT_CANCELLED);
    }
    Ok(())
}
