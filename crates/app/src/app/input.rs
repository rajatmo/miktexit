//! Keyboard input for the editor.

use super::*;

impl App {
    pub(super) fn keyboard(&mut self, ui: &mut egui::Ui) {
        let (events, held) = ui.input(|i| (i.events.clone(), i.modifiers));
        for event in events {
            if matches!(
                event,
                egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Cut | egui::Event::Key { pressed: true, .. }
            ) {
                self.last_activity = Instant::now();
            }
            match event {
                egui::Event::Text(text) => {
                    // Ctrl and Alt combinations are shortcuts, not text.
                    // (AltGr reports both and does type characters.)
                    if (held.ctrl || held.alt) && !(held.ctrl && held.alt) {
                        continue;
                    }
                    self.goal_x = None;
                    for c in text.chars() {
                        if self.prefix != Prefix::None {
                            let (title, _) = keys::hints(self.prefix);
                            match keys::resolve(self.prefix, c) {
                                Outcome::Action(a) => {
                                    self.prefix = Prefix::None;
                                    self.apply(a);
                                }
                                Outcome::Prefix(p) => {
                                    self.prefix = p;
                                    self.prefix_at = Instant::now();
                                }
                                Outcome::Unknown => {
                                    self.prefix = Prefix::None;
                                    self.say(format!("{title} {c} is not a shortcut"));
                                }
                            }
                        } else {
                            self.editor.type_char(c);
                        }
                    }
                }
                egui::Event::Copy => match self.editor.copy() {
                    Some(t) => ui.ctx().copy_text(t),
                    // With nothing selected, Ctrl+C copies the equation.
                    None => self.copy_as(Format::Svg),
                },
                egui::Event::Cut => {
                    if let Some(t) = self.editor.cut() {
                        ui.ctx().copy_text(t);
                    }
                }
                egui::Event::Paste(text) => self.editor.paste(&text),
                egui::Event::Key { key, pressed: true, modifiers, .. } => self.key(key, modifiers),
                _ => {}
            }
        }
    }

    pub(super) fn key(&mut self, key: Key, m: egui::Modifiers) {
        let (shift, ctrl, alt) = (m.shift, m.command, m.alt);
        if key != Key::ArrowUp && key != Key::ArrowDown {
            self.goal_x = None;
        }
        // Prefix keys.
        if alt && !ctrl && (key == Key::M || key == Key::C) {
            self.editor.commit_command();
            self.prefix = if key == Key::M { Prefix::Math } else { Prefix::Font };
            self.prefix_at = Instant::now();
            return;
        }
        if self.prefix != Prefix::None {
            // Letters arrive as text; here only keys that end the sequence.
            match key {
                Key::Escape => {
                    self.prefix = Prefix::None;
                    return;
                }
                Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Backspace | Key::Delete
                | Key::Enter | Key::Tab => self.prefix = Prefix::None,
                _ => return,
            }
        }
        match key {
            Key::ArrowLeft if ctrl => self.editor.step_over(false, shift),
            Key::ArrowRight if ctrl => self.editor.step_over(true, shift),
            Key::ArrowLeft => self.editor.move_left(shift),
            Key::ArrowRight => self.editor.move_right(shift),
            Key::ArrowUp => self.vertical(true, shift),
            Key::ArrowDown => self.vertical(false, shift),
            Key::Home if ctrl && alt => self.editor.move_to_structure_edge(false, shift),
            Key::End if ctrl && alt => self.editor.move_to_structure_edge(true, shift),
            Key::Home => self.editor.move_home(shift),
            Key::End => self.editor.move_end(shift),
            Key::Backspace if ctrl => self.editor.delete_node(false),
            Key::Delete if ctrl => self.editor.delete_node(true),
            Key::Backspace => self.editor.backspace(),
            Key::Delete if !shift => self.editor.delete(),
            Key::Escape => self.editor.escape(),
            Key::Tab => self.tab(shift),
            Key::Enter if ctrl => self.editor.insert_row(),
            Key::Enter => self.editor.commit_command(),
            // As in LyX: Ctrl+Alt+Space is a normal space, the other two thin.
            Key::Space if ctrl && alt => self.editor.insert_command(" "),
            Key::Space if ctrl => self.editor.insert_command(","),
            Key::L if ctrl && !shift => self.editor.type_char(char::from(92)),
            Key::V if ctrl && shift => {
                if let Some(text) = self.clipboard.paste_text() {
                    self.editor.paste(&text);
                }
            }
            // As in LyX: in a matrix the row goes, elsewhere the rest of the cell.
            Key::K if ctrl && self.editor.in_grid() => self.editor.delete_row(),
            Key::K if ctrl => self.editor.delete_to_end(),
            // The older copy, paste and cut keys.
            Key::Insert if ctrl => {
                if let Some(text) = self.editor.copy() {
                    let _ = self.clipboard.copy_text(&text);
                }
            }
            Key::Insert if shift => {
                if let Some(text) = self.clipboard.paste_text() {
                    self.editor.paste(&text);
                }
            }
            Key::Delete if shift => {
                if let Some(text) = self.editor.cut() {
                    let _ = self.clipboard.copy_text(&text);
                }
            }
            Key::M if ctrl && shift => self.apply(Action::ToggleDisplay),
            Key::M if ctrl => self.editor.insert_command("text"),
            Key::B if ctrl && alt => self.editor.insert_command("mathbf"),
            Key::B if ctrl => self.editor.insert_command("boldsymbol"),
            Key::E if ctrl => self.editor.insert_command("mathcal"),
            Key::U if ctrl => self.editor.insert_command("underline"),
            Key::P if ctrl && shift => self.editor.insert_command("mathtt"),
            Key::N if ctrl && alt => self.apply(Action::Number),
            Key::Z if ctrl && shift => {
                self.editor.redo();
            }
            Key::Z if ctrl => {
                self.editor.undo();
            }
            Key::Y if ctrl => {
                self.editor.redo();
            }
            Key::A if ctrl => self.editor.select_all(),
            Key::C if ctrl && shift => self.copy_as(Format::Svg),
            Key::L if ctrl && shift => self.copy_latex(),
            Key::S if ctrl => self.save_as(Format::Pdf),
            Key::N if ctrl => self.new_formula(),
            Key::O if ctrl => self.open_dialog(),
            Key::H if ctrl => self.settings.history = !self.settings.history,
            Key::Plus | Key::Equals if ctrl => self.settings.set_zoom(self.settings.zoom * 1.15),
            Key::Minus if ctrl => self.settings.set_zoom(self.settings.zoom / 1.15),
            Key::Num0 if ctrl => self.settings.set_zoom(DEFAULT_ZOOM),
            _ => {}
        }
    }

    /// Tab completes a command being typed; otherwise it moves between cells.
    pub(super) fn tab(&mut self, back: bool) {
        if let Some(name) = self.editor.pending_command().map(str::to_string) {
            let candidates = self.editor.complete(&name, 50);
            if let Some(first) = candidates.first() {
                // Extend to the longest prefix all candidates share, or take
                // the best match if that adds nothing.
                let mut common = first.to_string();
                for c in &candidates {
                    while !c.starts_with(&common) {
                        common.pop();
                    }
                }
                let chosen = if common.len() > name.len() { common } else { first.to_string() };
                self.editor.set_pending_command(&chosen);
            }
            return;
        }
        self.editor.next_cell(back);
    }

    /// Up/Down: move to the row above or below, to the position closest to
    /// where the caret was horizontally when the run of presses began.
    pub(super) fn vertical(&mut self, up: bool, extend: bool) {
        self.editor.commit_command();
        let Some(target) = self.editor.vertical_target(up) else { return };
        let mut goal = self.goal_x;
        let pos = self.canvas.as_ref().and_then(|c| {
            let cursor = self.editor.cursor();
            let (x, _, _) = c.layout.caret(&cursor.path, cursor.pos)?;
            let x = *goal.get_or_insert(x);
            let row = c.layout.row(&target)?;
            row.gaps
                .iter()
                .enumerate()
                .min_by(|a, b| (row.x + a.1 - x).abs().total_cmp(&(row.x + b.1 - x).abs()))
                .map(|(i, _)| i)
        });
        self.goal_x = goal;
        self.editor.set_cursor(target, pos.unwrap_or(0), extend);
    }
}
