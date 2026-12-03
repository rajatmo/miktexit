//! What the window does to the equation: tools, copying, saving, history.

use super::*;

impl App {
    pub(super) fn apply(&mut self, action: Action) {
        match action {
            Action::Insert(name) => match name {
                "pmatrix" | "bmatrix" | "vmatrix" | "matrix" | "cases" | "aligned" => {
                    self.editor.insert_matrix(name, 2, 2)
                }
                _ => self.editor.insert_command(name),
            },
            Action::Delims(l, r) => self.editor.insert_delimiters(l, r),
            Action::Type(c) => self.editor.type_char(c),
            Action::Root => self.editor.insert_root(),
            Action::Limits => {
                if !self.editor.toggle_limits() {
                    self.say("Limits apply to an operator such as ∑ or ∫ just before the cursor");
                }
            }
            Action::ToggleDisplay => {
                let hull = if self.editor.formula().hull == Hull::Inline { Hull::Display } else { Hull::Inline };
                self.editor.set_hull(hull);
            }
            Action::Hull(name) => self.editor.set_hull(match name {
                "" => Hull::Inline,
                "display" => Hull::Display,
                other => Hull::Env(other.into()),
            }),
            Action::RowAdd => self.editor.append_row(),
            Action::Grid(feature) => {
                if let Err(why) = self.editor.grid_feature(feature) {
                    self.say(why);
                }
            }
            Action::RowDelete => self.editor.delete_row(),
            Action::RowCopy => self.editor.copy_row(),
            Action::RowSwap => self.editor.swap_row(),
            Action::ColumnSwap => self.editor.swap_column(),
            Action::LimitsSet(want) => {
                if !self.editor.set_limits(Some(want)) {
                    self.say("Limits apply to an operator such as ∑ or ∫ beside the cursor");
                }
            }
            Action::DelimiterDialog => {
                self.show_delimiters = true;
                return;
            }
            Action::MatrixDialog => {
                self.show_matrix = true;
                return;
            }
            Action::Number => {
                if self.editor.toggle_numbering() {
                    self.say(if self.editor.is_numbered() { "Numbered" } else { "Not numbered" });
                } else {
                    self.say("An inline formula has no number");
                }
            }
            Action::ColumnAdd => self.editor.insert_column(),
            Action::ColumnDelete => self.editor.delete_column(),
            Action::ColumnCopy => self.editor.copy_column(),
        }
        self.focus_canvas = true;
    }

    /// Runs a tool chosen with the mouse and shows its shortcut, which is
    /// how the keys get learned.
    pub(super) fn use_tool(&mut self, t: &Tool) {
        self.apply(t.action);
        if t.keys.is_empty() {
            self.say(t.tip);
        } else {
            self.say(format!("{}  ·  {}", t.tip, t.keys));
        }
    }

    pub(super) fn insert_symbol(&mut self, name: &'static str) {
        self.editor.insert_command(name);
        self.focus_canvas = true;
        self.settings.note_symbol(name);
        self.say(format!("\\{name}"));
    }

    pub(super) fn copy_as(&mut self, format: Format) {
        match self.preview.current() {
            Some(rendered) => {
                let result = self.clipboard.copy(&rendered.scaled(self.settings.export_pt / 10.0), format);
                let ok = result.is_ok();
                self.say(result.unwrap_or_else(|e| format!("Copy failed: {e}")));
                if ok {
                    self.history.add(&self.editor.latex());
                }
            }
            None if self.preview.is_pending() => {
                // Do it as soon as MiKTeX has finished.
                self.deferred = Some(Deferred::Copy(format));
                self.say("Typesetting, then copying…");
            }
            None => self.say("Nothing to copy: the formula is empty or has a LaTeX error"),
        }
    }

    pub(super) fn copy_latex(&mut self) {
        let result = self.clipboard.copy_text(&self.editor.latex());
        self.say(match result {
            Ok(()) => "LaTeX copied".to_string(),
            Err(e) => format!("Copy failed: {e}"),
        });
    }

    /// Asks where to save. The file type follows the extension chosen;
    /// `preferred` is the type offered first.
    pub(super) fn save_as(&mut self, preferred: Format) {
        let Some(rendered) = self.preview.current().map(|r| r.scaled(self.settings.export_pt / 10.0)) else {
            self.say(if self.preview.is_pending() {
                "Still typesetting; try again in a moment"
            } else {
                "Nothing to save: the formula is empty or has a LaTeX error"
            });
            return;
        };
        let mut dialog = rfd::FileDialog::new().set_file_name(format!("equation.{}", preferred.extension()));
        let mut order = vec![preferred];
        order.extend(Format::ALL.into_iter().filter(|f| *f != preferred));
        for f in &order {
            dialog = dialog.add_filter(format!("{} (*.{})", f.label(), f.extension()), &[f.extension()]);
        }
        let Some(mut path) = dialog.save_file() else { return };
        let format = match path.extension().and_then(|e| e.to_str()).and_then(Format::from_extension) {
            Some(f) => f,
            None => {
                path.set_extension(preferred.extension());
                preferred
            }
        };
        let result = export(&rendered, format, SAVE_SCALE)
            .map_err(|e| e.to_string())
            .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()));
        match result {
            Ok(()) => {
                self.say(format!("Saved {}", path.display()));
                self.history.add(&self.editor.latex());
            }
            Err(e) => self.say(format!("Save failed: {e}")),
        }
    }

    /// Ends a host's editing session: writes the picture back to its file
    /// and closes the window.
    pub(super) fn finish_session(&mut self, ctx: &egui::Context) {
        let Some(session) = &self.session else { return };
        let result = match self.preview.current() {
            Some(rendered) => session.finish(&rendered.scaled(self.settings.export_pt / 10.0), SAVE_SCALE),
            None if self.preview.is_pending() => {
                self.deferred = Some(Deferred::Finish);
                self.say("Typesetting, then finishing…");
                return;
            }
            None => Err("the formula is empty or has a LaTeX error".to_string()),
        };
        match result {
            Ok(()) => {
                self.history.add(&self.editor.latex());
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.say(format!("Cannot finish: {e}")),
        }
    }

    /// Hands the typeset equation to another program by dragging: it is
    /// written to a file and that file is dragged from under the mouse.
    pub(super) fn drag_out(&mut self) {
        let format = self.settings.drag;
        let Some(rendered) = self.preview.current().map(|r| r.scaled(self.settings.export_pt / 10.0)) else { return };
        let dir = std::env::temp_dir().join("miktexit-drag");
        let file = dir.join(format!("equation.{}", format.extension()));
        let written = export(&rendered, format, SAVE_SCALE)
            .map_err(|e| e.to_string())
            .and_then(|bytes| std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&file, bytes)).map_err(|e| e.to_string()));
        let result = written.and_then(|()| crate::dragout::drag_file(&file));
        // The button went up over the other program; this window never
        // saw it.
        self.release_pointer = true;
        match result {
            Ok(true) => {
                self.history.add(&self.editor.latex());
                self.say(format!("Dragged out as {}", format.label()));
            }
            Ok(false) => {}
            Err(e) => self.say(format!("Could not drag: {e}")),
        }
    }

    /// Asks for a picture or LaTeX file and opens the equation in it.
    pub(super) fn open_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("Equations (pictures made by miktexit, LaTeX)", &["svg", "png", "jpg", "jpeg", "pdf", "tex", "txt"])
            .add_filter("All files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            self.open_file(&path);
        }
    }

    /// Opens the equation stored in a picture made by miktexit, or the
    /// LaTeX in a text file. The equation on screen goes to the history.
    pub fn open_file(&mut self, path: &std::path::Path) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::read(path) {
            Ok(bytes) => self.open_bytes(&name, &bytes),
            Err(e) => self.say(format!("Cannot open {name}: {e}")),
        }
    }

    pub(super) fn open_bytes(&mut self, name: &str, bytes: &[u8]) {
        let text_file = [".tex", ".txt", ".latex"].iter().any(|ext| name.to_ascii_lowercase().ends_with(ext));
        let latex = miktexit_embed::source(bytes).or_else(|| {
            // A text file holding a formula, not a whole document.
            let text = std::str::from_utf8(bytes).ok().filter(|_| text_file)?;
            (!text.contains("\\documentclass") && !text.trim().is_empty()).then(|| text.trim().to_string())
        });
        let Some(latex) = latex else {
            self.say(format!("{name} holds no equation: only pictures made by miktexit carry their LaTeX"));
            return;
        };
        self.history.add(&self.editor.latex());
        if let Some(preamble) = miktexit_embed::preamble(bytes) {
            self.borrow_preamble(&preamble);
        }
        self.warnings = self.editor.set_latex(&latex);
        self.focus_canvas = true;
        self.say(format!("Opened {name}  ·  Ctrl+Z goes back"));
    }

    /// Opens a file dropped on the window, and shows where to drop while
    /// one is held over it.
    pub(super) fn open_dropped(&mut self, ctx: &egui::Context) {
        let (hovering, dropped) = ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone()));
        if hovering {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha(150));
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Drop to open the equation",
                egui::FontId::proportional(22.0),
                Color32::WHITE,
            );
        }
        if let Some(file) = dropped.first() {
            match (&file.path, &file.bytes) {
                (Some(path), _) => self.open_file(path),
                (None, Some(bytes)) => self.open_bytes(&file.name, bytes),
                _ => {}
            }
        }
    }

    /// Starts an empty formula, keeping the old one in the history.
    pub(super) fn new_formula(&mut self) {
        self.history.add(&self.editor.latex());
        self.editor.set_latex("\\[\\]");
        self.focus_canvas = true;
    }

    pub(super) fn load_from_history(&mut self, latex: &str) {
        self.history.add(&self.editor.latex());
        self.warnings = self.editor.set_latex(latex);
        self.focus_canvas = true;
        self.say("Loaded from history  ·  Ctrl+Z goes back");
    }

    /// The formula's contents wrapped in the current outer delimiters.
    pub(super) fn wrap(&self, body: &str) -> String {
        let f = self.editor.formula();
        match &f.hull {
            Hull::Inline => format!("${body}$"),
            Hull::Display => format!("\\[{body}\\]"),
            Hull::Env(name) => {
                let arg = f.arg.as_ref().map(|a| format!("{{{a}}}")).unwrap_or_default();
                format!("\\begin{{{name}}}{arg}{body}\\end{{{name}}}")
            }
        }
    }

    /// Where the cursor is, in words: "display › fraction › numerator".
    pub(super) fn breadcrumb(&self) -> String {
        let f = self.editor.formula();
        let cursor = self.editor.cursor();
        let mut parts = vec![match &f.hull {
            Hull::Inline => "inline".to_string(),
            Hull::Display => "display".to_string(),
            Hull::Env(n) => n.clone(),
        }];
        if f.grid.nrows() * f.grid.ncols() > 1 {
            let cols = f.grid.ncols().max(1);
            let cell = cursor.path[0].cell;
            parts.push(format!("row {}, column {}", cell / cols + 1, cell % cols + 1));
        }
        for depth in 1..cursor.path.len() {
            let step = cursor.path[depth];
            let Some(node) = f.row_at(&cursor.path[..depth]).and_then(|r| r.get(step.node)) else { break };
            match node {
                Node::Cmd { name, opt, .. } => {
                    let kind = commands::lookup(name).map(|c| c.kind);
                    let has_opt = opt.is_some();
                    let (what, cell) = match (kind, step.cell) {
                        (Some(commands::Kind::Frac), 0) => ("fraction", "numerator"),
                        (Some(commands::Kind::Frac), _) => ("fraction", "denominator"),
                        (Some(commands::Kind::Binom), 0) => ("binomial", "top"),
                        (Some(commands::Kind::Binom), _) => ("binomial", "bottom"),
                        (Some(commands::Kind::Sqrt), 0) if has_opt => ("root", "index"),
                        (Some(commands::Kind::Sqrt), _) => ("root", ""),
                        _ => (name.as_str(), ""),
                    };
                    parts.push(what.to_string());
                    if !cell.is_empty() {
                        parts.push(cell.to_string());
                    }
                }
                Node::Script { sub, .. } => {
                    parts.push(if step.cell == 0 && sub.is_some() { "subscript" } else { "superscript" }.to_string())
                }
                Node::Delim { .. } => parts.push("delimiters".into()),
                Node::Text { .. } => parts.push("text".into()),
                Node::Group(_) => parts.push("group".into()),
                Node::Env { name, grid, .. } => {
                    let cols = grid.ncols().max(1);
                    parts.push(format!("{name}, row {}, column {}", step.cell / cols + 1, step.cell % cols + 1));
                }
                _ => {}
            }
        }
        let mut text = parts.join("  ›  ");
        let row = f.row_at(&cursor.path);
        if let Some(Node::Sym(name)) = cursor.pos.checked_sub(1).and_then(|i| row.and_then(|r| r.get(i))) {
            text.push_str(&format!("      after \\{name}"));
        }
        text
    }
}
