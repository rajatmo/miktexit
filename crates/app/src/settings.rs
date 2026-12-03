//! The remembered preferences, and where they are kept.
//!
//! [`Settings`] is plain data with a text form; a [`SettingsStore`] keeps
//! that text. The window knows neither the file nor its format.

use miktexit_core::symbols;
use miktexit_render::Format;
use std::path::PathBuf;

pub const DEFAULT_ZOOM: f32 = 30.0;
/// LaTeX typesets at 10pt; copies and saves are enlarged to this font size
/// so they suit slides and documents without resizing.
pub const DEFAULT_EXPORT_PT: f32 = 36.0;
const DEFAULT_SPLIT: f32 = 0.62;
/// How many recently used symbols are remembered.
const RECENT: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    fn name(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Font size, in points, of copied and saved equations.
    pub export_pt: f32,
    /// Size of the formula in the editor, in screen points per em.
    pub zoom: f32,
    /// Share of the height given to the editor when the source is shown.
    pub split: f32,
    // What is shown.
    pub toolbar: bool,
    pub source: bool,
    pub symbols: bool,
    pub history: bool,
    pub preview: bool,
    /// Symbols picked lately, newest first.
    pub recent: Vec<&'static str>,
    pub theme: Theme,
    /// LaTeX put before the document starts: the macros and packages of the user.
    pub preamble: String,
    /// Colour of copied and saved equations; black when `None`.
    pub color: Option<[u8; 3]>,
    /// Colour behind them; transparent when `None`.
    pub background: Option<[u8; 3]>,
    /// The kind of file that is dragged out of the window.
    pub drag: Format,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            export_pt: DEFAULT_EXPORT_PT,
            zoom: DEFAULT_ZOOM,
            split: DEFAULT_SPLIT,
            toolbar: true,
            source: true,
            symbols: false,
            history: true,
            preview: true,
            recent: Vec::new(),
            theme: Theme::System,
            preamble: String::new(),
            color: None,
            background: None,
            drag: Format::Svg,
        }
    }
}

impl Settings {
    /// Reads `key=value` lines. Anything missing or unreadable keeps its
    /// default, so an old or damaged file never stops the app.
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        let on = |v: &str| v == "on";
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "export_pt" => s.export_pt = value.parse().unwrap_or(DEFAULT_EXPORT_PT).clamp(6.0, 144.0),
                "zoom" => s.set_zoom(value.parse().unwrap_or(DEFAULT_ZOOM)),
                "split" => s.split = value.parse().unwrap_or(DEFAULT_SPLIT).clamp(0.2, 0.85),
                "toolbar" => s.toolbar = on(value),
                "source" => s.source = on(value),
                "symbols" => s.symbols = on(value),
                "history" => s.history = on(value),
                "preview" => s.preview = on(value),
                "recent" => {
                    s.recent = value
                        .split(',')
                        .filter_map(|n| symbols::lookup(n.trim()).map(|s| s.name))
                        .take(RECENT)
                        .collect()
                }
                "theme" => {
                    s.theme = match value {
                        "light" => Theme::Light,
                        "dark" => Theme::Dark,
                        _ => Theme::System,
                    }
                }
                "preamble" => s.preamble = unfold(value),
                "color" => s.color = parse_colour(value),
                "background" => s.background = parse_colour(value),
                "drag" => s.drag = Format::from_extension(value).unwrap_or(Format::Svg),
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        let flag = |b: bool| if b { "on" } else { "off" };
        format!(
            "export_pt={}\nzoom={}\nsplit={}\ntoolbar={}\nsource={}\nsymbols={}\nhistory={}\npreview={}\nrecent={}\ntheme={}\npreamble={}\ncolor={}\nbackground={}\ndrag={}\n",
            self.export_pt,
            self.zoom,
            self.split,
            flag(self.toolbar),
            flag(self.source),
            flag(self.symbols),
            flag(self.history),
            flag(self.preview),
            self.recent.join(","),
            self.theme.name(),
            fold(&self.preamble),
            colour_text(self.color),
            colour_text(self.background),
            self.drag.extension(),
        )
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(12.0, 96.0);
    }

    /// Moves a symbol to the front of the recently used ones.
    pub fn note_symbol(&mut self, name: &'static str) {
        self.recent.retain(|n| *n != name);
        self.recent.insert(0, name);
        self.recent.truncate(RECENT);
    }
}

/// A colour as `rrggbb`; `none` when there is none.
fn colour_text(colour: Option<[u8; 3]>) -> String {
    match colour {
        Some([r, g, b]) => format!("{r:02x}{g:02x}{b:02x}"),
        None => "none".into(),
    }
}

/// Reads `rrggbb`, with or without a leading `#`.
pub fn parse_colour(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// Puts text of several lines on one, for a `key=value` line.
fn fold(text: &str) -> String {
    text.replace('\r', "").replace('\\', "\\\\").replace('\n', "\\n")
}

/// Undoes [`fold`].
fn unfold(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push(c),
        }
    }
    out
}

/// Somewhere the preferences text is kept between runs.
pub trait SettingsStore {
    fn load(&self) -> Option<String>;
    fn save(&mut self, text: &str);
}

/// The user's settings file.
pub struct FileStore {
    path: Option<PathBuf>,
    /// False for runs that must leave the preferences as they found them.
    writable: bool,
}

impl FileStore {
    /// A store that holds nothing and keeps nothing: the window starts
    /// from the defaults and leaves no trace.
    pub fn nowhere() -> FileStore {
        FileStore { path: None, writable: false }
    }

    pub fn for_user(writable: bool) -> FileStore {
        let path = crate::paths::config_dir().map(|d| d.join("settings.txt"));
        FileStore { path, writable }
    }
}

impl SettingsStore for FileStore {
    fn load(&self) -> Option<String> {
        std::fs::read_to_string(self.path.as_ref()?).ok()
    }

    fn save(&mut self, text: &str) {
        let (Some(path), true) = (&self.path, self.writable) else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, text);
    }
}

/// Keeps the preferences for this run only.
#[cfg(test)]
#[derive(Default)]
pub struct MemoryStore(pub Option<String>);

#[cfg(test)]
impl SettingsStore for MemoryStore {
    fn load(&self) -> Option<String> {
        self.0.clone()
    }

    fn save(&mut self, text: &str) {
        self.0 = Some(text.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_form_round_trips() {
        let mut s = Settings { export_pt: 24.0, split: 0.5, symbols: true, history: false, theme: Theme::Dark, ..Default::default() };
        s.set_zoom(45.0);
        s.note_symbol("alpha");
        s.note_symbol("beta");
        s.note_symbol("alpha");
        assert_eq!(s.recent, ["alpha", "beta"]);
        assert_eq!(Settings::parse(&s.to_text()), s);
    }

    #[test]
    fn colours_are_kept() {
        let s = Settings { color: Some([200, 30, 30]), background: Some([0, 0, 255]), ..Default::default() };
        assert!(s.to_text().contains("color=c81e1e\nbackground=0000ff\n"));
        assert_eq!(Settings::parse(&s.to_text()), s);
        assert_eq!(Settings::parse("color=none\nbackground=red").color, None);
        assert_eq!(parse_colour("#FFffFF"), Some([255, 255, 255]));
        assert_eq!((parse_colour("fff"), parse_colour("gggggg"), parse_colour("ééé")), (None, None, None));
    }

    #[test]
    fn a_preamble_of_several_lines_is_kept() {
        let preamble = "\\newcommand{\\R}{\\mathbb{R}}\n% a = b\n\\def\\n{\\nu}\\\\";
        let s = Settings { preamble: preamble.to_string(), ..Default::default() };
        let text = s.to_text();
        assert_eq!(text.lines().filter(|l| l.starts_with("preamble=")).count(), 1);
        assert_eq!(Settings::parse(&text).preamble, preamble);
        // Windows line ends are not kept.
        assert_eq!(Settings::parse(&Settings { preamble: "a\r\nb".into(), ..Default::default() }.to_text()).preamble, "a\nb");
    }

    #[test]
    fn bad_input_falls_back_to_defaults() {
        let d = Settings::default();
        assert_eq!(Settings::parse(""), d);
        assert_eq!(Settings::parse("nonsense\nzoom=abc\nexport_pt=\nunknown=1\nrecent=notasymbol"), d);
        // Out-of-range numbers are brought into range.
        let s = Settings::parse("zoom=1000\nexport_pt=1\nsplit=0.99");
        assert_eq!((s.zoom, s.export_pt, s.split), (96.0, 6.0, 0.85));
        // History and the preview are open unless switched off.
        assert!(d.history && d.preview && !d.symbols);
        assert!(!Settings::parse("history=off").history);
    }

    #[test]
    fn stores_keep_the_text() {
        let mut m = MemoryStore::default();
        assert_eq!(m.load(), None);
        m.save("zoom=40\n");
        assert_eq!(m.load().as_deref(), Some("zoom=40\n"));
    }
}
