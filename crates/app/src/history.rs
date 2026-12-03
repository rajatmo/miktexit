//! The equation history: formulas that were copied, saved, or left behind
//! when starting a new one, newest first, kept between runs.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// How many equations are remembered.
const LIMIT: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub latex: String,
    /// Seconds since 1970, when the equation was last used.
    pub time: u64,
}

pub struct History {
    entries: Vec<Entry>,
    /// `None` keeps the history in memory only (tests).
    file: Option<PathBuf>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// One entry per line: time, a tab, and the LaTeX with newlines, tabs and
/// backslashes escaped.
fn encode(latex: &str) -> String {
    latex.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t").replace('\r', "")
}

fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

impl History {
    /// The history stored for this user.
    pub fn load() -> History {
        let file = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("miktexit").join("history.txt"));
        let mut history = History { entries: Vec::new(), file };
        if let Some(text) = history.file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()) {
            for line in text.lines() {
                if let Some((time, latex)) = line.split_once('\t') {
                    if let Ok(time) = time.parse() {
                        history.entries.push(Entry { latex: decode(latex), time });
                    }
                }
            }
        }
        history
    }

    /// A history that is never written to disk.
    #[cfg(test)]
    pub fn in_memory() -> History {
        History { entries: Vec::new(), file: None }
    }

    /// The stored history, for looking at only: nothing done to it in
    /// this run is written back.
    pub fn read_only() -> History {
        History { file: None, ..History::load() }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Records a formula as just used. A formula already in the history
    /// moves to the top instead of appearing twice. Empty formulas are
    /// ignored.
    pub fn add(&mut self, latex: &str) {
        let body: String = latex.chars().filter(|c| !c.is_whitespace()).collect();
        if matches!(body.as_str(), "" | "$$" | "\\[\\]") {
            return;
        }
        if self.entries.first().is_some_and(|e| e.latex == latex) {
            return;
        }
        self.entries.retain(|e| e.latex != latex);
        self.entries.insert(0, Entry { latex: latex.to_string(), time: now() });
        self.entries.truncate(LIMIT);
        self.save();
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.entries.len() {
            self.entries.remove(index);
            self.save();
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text: String = self.entries.iter().map(|e| format!("{}\t{}\n", e.time, encode(&e.latex))).collect();
        let _ = std::fs::write(file, text);
    }
}

/// "just now", "5 min ago", "3 days ago".
pub fn age(time: u64) -> String {
    let secs = now().saturating_sub(time);
    let plural = |n: u64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => plural(secs / 3600, "hour"),
        86_400..=2_591_999 => plural(secs / 86_400, "day"),
        _ => plural(secs / 2_592_000, "month"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_duplicates() {
        let mut h = History::in_memory();
        h.add("\\[a\\]");
        h.add("\\[b\\]");
        h.add("\\[a\\]");
        let all: Vec<&str> = h.entries().iter().map(|e| e.latex.as_str()).collect();
        assert_eq!(all, ["\\[a\\]", "\\[b\\]"]);
        // Empty formulas are not history.
        h.add("\\[\n\n\\]");
        h.add("$$");
        assert_eq!(h.entries().len(), 2);
        h.remove(0);
        assert_eq!(h.entries()[0].latex, "\\[b\\]");
        h.clear();
        assert!(h.is_empty());
    }

    #[test]
    fn stored_text_round_trips() {
        for latex in ["\\[\na\\\\b\n\\]", "x\ty", "\\frac{1}{2}", "a\\nb", "\\\\n"] {
            assert_eq!(decode(&encode(latex)), latex.replace('\r', ""));
            assert!(!encode(latex).contains('\n'));
        }
    }

    #[test]
    fn ages_read_naturally() {
        let t = now();
        assert_eq!(age(t), "just now");
        assert_eq!(age(t - 120), "2 min ago");
        assert_eq!(age(t - 3600), "1 hour ago");
        assert_eq!(age(t - 3 * 86_400), "3 days ago");
    }
}
