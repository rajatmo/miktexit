//! Key scripts: a line of text that stands for a sequence of key presses, for tests and scripted runs.

use super::*;

impl Editor {
    /// Applies a keystroke script, for automation and tests. Plain
    /// characters are typed; `<NAME>` markers stand for keys: `<L> <R> <U>
    /// <D>` arrows, `<SL> <SR>` shift+arrows, `<BS> <DEL> <TAB> <STAB> <ESC>
    /// <HOME> <END> <ENTER>`, and the commands `<ALL> <UNDO> <REDO> <ROW>
    /// <COL>`. An unknown marker is typed literally.
    pub fn apply_keys(&mut self, script: &str) {
        let mut rest = script;
        while !rest.is_empty() {
            if let Some(stripped) = rest.strip_prefix('<') {
                if let Some(end) = stripped.find('>') {
                    let known = match &stripped[..end] {
                        "L" => {
                            self.move_left(false);
                            Some(())
                        },
                        "R" => {
                            self.move_right(false);
                            Some(())
                        },
                        "U" => {
                            self.move_vertical(true);
                            Some(())
                        },
                        "D" => {
                            self.move_vertical(false);
                            Some(())
                        },
                        "SL" => {
                            self.move_left(true);
                            Some(())
                        },
                        "SR" => {
                            self.move_right(true);
                            Some(())
                        },
                        "BS" => {
                            self.backspace();
                            Some(())
                        },
                        "DEL" => {
                            self.delete();
                            Some(())
                        },
                        "TAB" => {
                            self.next_cell(false);
                            Some(())
                        },
                        "STAB" => {
                            self.next_cell(true);
                            Some(())
                        },
                        "ESC" => {
                            self.escape();
                            Some(())
                        },
                        "HOME" => {
                            self.move_home(false);
                            Some(())
                        },
                        "END" => {
                            self.move_end(false);
                            Some(())
                        },
                        "ENTER" => {
                            self.commit_command();
                            Some(())
                        },
                        "ALL" => {
                            self.select_all();
                            Some(())
                        },
                        "UNDO" => {
                            self.undo();
                            Some(())
                        },
                        "REDO" => {
                            self.redo();
                            Some(())
                        },
                        "ROW" => {
                            self.insert_row();
                            Some(())
                        },
                        "COL" => {
                            self.insert_column();
                            Some(())
                        },
                        _ => None,
                    };
                    if known.is_some() {
                        rest = &stripped[end + 1..];
                        continue;
                    }
                }
            }
            let c = rest.chars().next().expect("non-empty");
            self.type_char(c);
            rest = &rest[c.len_utf8()..];
        }
    }
}
