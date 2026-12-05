//! Tests that drive the window itself, without opening one: real key
//! presses, Alt+M sequences, clicks and drags go through the same code as
//! in the running app. They need MiKTeX for the math font.
use super::*;
use eframe::egui::{Event, Modifiers, PointerButton, RawInput};
use crate::clipboard::MemoryClipboard;
use miktexit_core::model::{Path, Step};
use std::sync::atomic::{AtomicBool, Ordering};

/// A typesetter that answers at once with a small drawing, or with an
/// error for `\\broken`.
fn stand_in(formula: &str, options: &miktexit_render::Options) -> Result<miktexit_render::Rendered, miktexit_render::RenderError> {
    if formula.contains("\\broken") {
        return Err(miktexit_render::RenderError::Latex("! Undefined control sequence.".into()));
    }
    // `\norm` exists only when the preamble defines it.
    if formula.contains("\\norm") && !options.preamble.contains("\\norm") {
        return Err(miktexit_render::RenderError::Latex("! Undefined control sequence.".into()));
    }
    Ok(miktexit_render::Rendered {
        svg: "<svg xmlns='http://www.w3.org/2000/svg' width='30pt' height='10pt' viewBox='0 0 30 10'><rect width='30' height='10'/></svg>".into(),
        dvi: Vec::new(),
        tex: String::new(),
        formula: formula.into(),
        preamble: options.preamble.clone(),
    })
}

struct Harness {
    ctx: egui::Context,
    app: App,
    time: f64,
    clipboard: MemoryClipboard,
    /// The mouse cursor and the number of things drawn in the last frame.
    seen: (egui::CursorIcon, usize),
}

const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;
fn ctrl() -> Modifiers {
    Modifiers { ctrl: true, command: true, ..Modifiers::NONE }
}

impl Harness {
    fn new(latex: &str) -> Harness {
        let ctx = egui::Context::default();
        let font = MathFont::from_tex();
        // Detached services keep test runs away from the user's
        // preferences, history and clipboard, and from MiKTeX's typesetter.
        let clipboard = MemoryClipboard::default();
        let services = Services::detached(Arc::new(stand_in), clipboard.clone());
        let mut app = App::new(&ctx, font, latex, Instant::now(), services);
        // Start from the bare window: the tests open panels themselves.
        app.settings.history = false;
        app.settings.preview = false;
        let mut h = Harness { ctx, app, time: 0.0, clipboard, seen: (egui::CursorIcon::Default, 0) };
        // A few frames to lay out and give the canvas keyboard focus.
        for _ in 0..3 {
            h.frame(Vec::new(), NONE);
        }
        h
    }

    fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.time += 0.02;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 680.0))),
            time: Some(self.time),
            modifiers,
            events,
            focused: true,
            ..Default::default()
        };
        let app = &mut self.app;
        let out = self.ctx.run(input, |ctx| app.ui(ctx));
        self.seen = (out.platform_output.cursor_icon, out.shapes.len());
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        let event = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        self.frame(vec![event], modifiers);
        self.frame(Vec::new(), NONE);
    }

    fn text(&mut self, text: &str) {
        for c in text.chars() {
            self.frame(vec![Event::Text(c.to_string())], NONE);
        }
        self.frame(Vec::new(), NONE);
    }

    /// Screen position of a cursor position, at mid caret height.
    fn at(&self, path: &Path, pos: usize) -> Pos2 {
        let canvas = self.app.canvas.as_ref().expect("canvas");
        let (origin, scale) = self.app.view.expect("view");
        let (x, top, bottom) = canvas.layout.caret(path, pos).expect("caret");
        origin + Vec2::new(x, (top + bottom) / 2.0) * scale
    }

    fn press(&mut self, at: Pos2, pressed: bool, modifiers: Modifiers) {
        let button = Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers };
        self.frame(vec![Event::PointerMoved(at), button], modifiers);
    }

    fn click(&mut self, at: Pos2, modifiers: Modifiers) {
        self.press(at, true, modifiers);
        self.press(at, false, modifiers);
        self.frame(Vec::new(), NONE);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.press(from, true, NONE);
        for i in 1..=6 {
            let p = from + (to - from) * (i as f32 / 6.0);
            self.frame(vec![Event::PointerMoved(p)], NONE);
        }
        self.press(to, false, NONE);
        self.frame(Vec::new(), NONE);
    }

    /// Lets the double-click window pass.
    fn wait(&mut self) {
        self.time += 1.0;
        self.frame(Vec::new(), NONE);
    }

    /// Runs frames until the stand-in typesetter has answered.
    fn settle(&mut self) {
        for _ in 0..200 {
            self.time += 0.4;
            self.frame(Vec::new(), NONE);
            if !self.app.preview.is_pending() && self.app.deferred.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("typesetting did not settle");
    }

    fn latex(&mut self) -> String {
        self.app.editor.commit_command();
        miktexit_core::write_row(self.app.editor.formula().body())
    }

    fn selected(&self) -> Option<String> {
        self.app.editor.copy()
    }
}

fn root() -> Path {
    vec![Step { node: 0, cell: 0 }]
}
fn cell(node: usize, cell: usize) -> Path {
    vec![Step { node: 0, cell: 0 }, Step { node, cell }]
}

#[test]
fn typing_reaches_the_editor() {
    let mut h = Harness::new("");
    h.text("x^2 +y");
    assert_eq!(h.latex(), "x^{2}+y");
}

#[test]
fn lyx_prefix_keys() {
    let mut h = Harness::new("");
    // Alt+M F: fraction. Then the numerator, Down, the denominator.
    h.key(Key::M, ALT);
    assert_eq!(h.app.prefix, Prefix::Math);
    h.text("f");
    assert_eq!(h.app.prefix, Prefix::None);
    h.text("a");
    h.key(Key::ArrowDown, NONE);
    h.text("b");
    assert_eq!(h.latex(), "\\frac{a}{b}");
    h.key(Key::ArrowRight, NONE);
    // Alt+M G A: alpha. Alt+M (: delimiters. Alt+M S: root.
    h.key(Key::M, ALT);
    h.text("g");
    assert_eq!(h.app.prefix, Prefix::Greek);
    h.text("a");
    h.key(Key::M, ALT);
    h.text("(");
    h.text("x");
    h.key(Key::ArrowRight, NONE);
    h.key(Key::M, ALT);
    h.text("s");
    h.text("y");
    assert_eq!(h.latex(), "\\frac{a}{b}\\alpha\\left(x\\right)\\sqrt{y}");
    // Escape abandons a sequence; an unknown key does nothing.
    h.key(Key::M, ALT);
    h.key(Key::Escape, NONE);
    assert_eq!(h.app.prefix, Prefix::None);
    h.key(Key::M, ALT);
    h.text("?");
    assert_eq!(h.latex(), "\\frac{a}{b}\\alpha\\left(x\\right)\\sqrt{y}");
}

#[test]
fn control_shortcuts() {
    let mut h = Harness::new("a+\\frac{1}{2}=b");
    // Ctrl+Left moves by words without entering anything: over b, then
    // over the relation and the fraction before it.
    h.key(Key::ArrowLeft, ctrl());
    h.key(Key::ArrowLeft, ctrl());
    h.text("x");
    assert_eq!(h.latex(), "a+x\\frac{1}{2}=b");
    h.key(Key::Delete, ctrl());
    assert_eq!(h.latex(), "a+x=b");
    h.key(Key::Z, ctrl());
    assert_eq!(h.latex(), "a+x\\frac{1}{2}=b");
    h.key(Key::Y, ctrl());
    assert_eq!(h.latex(), "a+x=b");
    h.key(Key::K, ctrl());
    assert_eq!(h.latex(), "a+x");
    h.key(Key::A, ctrl());
    assert_eq!(h.selected().as_deref(), Some("a+x"));
    // Ctrl+M: text. Ctrl+Space: thin space.
    let mut h = Harness::new("");
    h.key(Key::M, ctrl());
    h.text("if");
    h.key(Key::ArrowRight, NONE);
    h.key(Key::Space, ctrl());
    h.text("x");
    assert_eq!(h.latex(), "\\text{if}\\,x");
}

#[test]
fn shift_arrows_select() {
    let mut h = Harness::new("abc\\sqrt{xy}");
    h.key(Key::ArrowLeft, SHIFT);
    assert_eq!(h.selected().as_deref(), Some("\\sqrt{xy}"));
    h.key(Key::ArrowLeft, SHIFT);
    assert_eq!(h.selected().as_deref(), Some("c\\sqrt{xy}"));
    h.key(Key::ArrowRight, SHIFT);
    assert_eq!(h.selected().as_deref(), Some("\\sqrt{xy}"));
    h.text("z");
    assert_eq!(h.latex(), "abcz");
    // Shift+Up from the denominator to the numerator takes the fraction.
    let mut h = Harness::new("\\frac{12}{34}");
    h.key(Key::ArrowLeft, NONE);
    h.key(Key::ArrowDown, NONE);
    h.key(Key::ArrowUp, SHIFT);
    assert_eq!(h.selected().as_deref(), Some("\\frac{12}{34}"));
}

#[test]
fn clicks_place_the_cursor() {
    let mut h = Harness::new("a+\\frac{12}{345}+b");
    // In the numerator, between 1 and 2.
    h.click(h.at(&cell(2, 0), 1), NONE);
    assert_eq!((h.app.editor.cursor().path.clone(), h.app.editor.cursor().pos), (cell(2, 0), 1));
    h.wait();
    // In the denominator, at its end.
    h.click(h.at(&cell(2, 1), 3), NONE);
    assert_eq!((h.app.editor.cursor().path.clone(), h.app.editor.cursor().pos), (cell(2, 1), 3));
    h.wait();
    // In the outer row, right after `a`; typing lands there.
    h.click(h.at(&root(), 1), NONE);
    h.text("x");
    assert_eq!(h.latex(), "ax+\\frac{12}{345}+b");
}

#[test]
fn dragging_selects() {
    let mut h = Harness::new("ab\\frac{12}{34}cd");
    // Within the outer row.
    h.drag(h.at(&root(), 0), h.at(&root(), 2));
    assert_eq!(h.selected().as_deref(), Some("ab"));
    h.wait();
    // From inside the numerator out to the end: the fraction comes whole.
    h.drag(h.at(&cell(2, 0), 1), h.at(&root(), 5));
    assert_eq!(h.selected().as_deref(), Some("\\frac{12}{34}cd"));
    h.wait();
    // Inside the numerator only.
    h.drag(h.at(&cell(2, 0), 0), h.at(&cell(2, 0), 2));
    assert_eq!(h.selected().as_deref(), Some("12"));
    h.wait();
    // Backwards.
    h.drag(h.at(&root(), 5), h.at(&root(), 3));
    assert_eq!(h.selected().as_deref(), Some("cd"));
    h.text("z");
    assert_eq!(h.latex(), "ab\\frac{12}{34}z");
}

#[test]
fn shift_click_and_multiple_clicks() {
    let mut h = Harness::new("abc\\sqrt{xyz}d");
    h.click(h.at(&root(), 1), NONE);
    h.wait();
    h.click(h.at(&root(), 3), SHIFT);
    assert_eq!(h.selected().as_deref(), Some("bc"));
    h.wait();
    // Double click: the cell. Triple click: everything.
    let p = h.at(&cell(3, 0), 1);
    h.click(p, NONE);
    h.click(p, NONE);
    assert_eq!(h.selected().as_deref(), Some("xyz"));
    h.click(p, NONE);
    assert_eq!(h.selected().as_deref(), Some("abc\\sqrt{xyz}d"));
}

#[test]
fn side_panels_are_off_until_ticked() {
    let mut h = Harness::new("x");
    assert!(!h.app.settings.symbols && !h.app.settings.history && !h.app.settings.preview);
    let narrow = h.app.view.expect("view").0.x;
    // Opening panels takes room from the editor; typing still works.
    h.app.settings.symbols = true;
    h.app.settings.history = true;
    h.app.settings.preview = true;
    for _ in 0..3 {
        h.frame(Vec::new(), NONE);
    }
    assert!(h.app.view.expect("view").0.x != narrow);
    h.app.focus_canvas = true;
    h.frame(Vec::new(), NONE);
    h.frame(Vec::new(), NONE);
    h.text("+y");
    assert_eq!(h.latex(), "x+y");
    // Ctrl+H toggles the history.
    h.key(Key::H, ctrl());
    assert!(!h.app.settings.history);
}

/// With the pointer at rest anywhere on a history entry, every frame looks
/// the same: nothing comes and goes, and the mouse cursor stays as it is.
#[test]
fn hovering_a_history_entry_is_steady() {
    let mut h = Harness::new("a+b");
    h.key(Key::N, ctrl());
    h.text("c");
    h.key(Key::H, ctrl());
    assert!(h.app.settings.history && h.app.history.entries().len() == 1);
    // Part of this grid may lie on the editor, where the caret blinks;
    // `flicker` does not take that for flicker.
    let grid = || (70..220).step_by(3).flat_map(|y| (6..330).step_by(3).map(move |x| Pos2::new(x as f32, y as f32)));
    assert_eq!(h.flicker(grid()), [], "the window keeps changing with the pointer at rest");
    let mut over_entry = 0;
    for at in grid() {
        h.frame(vec![Event::PointerMoved(at)], NONE);
        h.frame(vec![Event::PointerMoved(at)], NONE);
        over_entry += usize::from(h.seen.0 == egui::CursorIcon::PointingHand);
    }
    assert!(over_entry > 20, "the pointer was over the entry at {over_entry} places only");
}

impl Harness {
    /// Rests the pointer at each of `places` and returns those where the
    /// window then changes from frame to frame. The blinking caret changes
    /// it now and then, which is not counted: flicker changes it most
    /// frames.
    fn flicker(&mut self, places: impl Iterator<Item = Pos2>) -> Vec<Pos2> {
        let mut found = Vec::new();
        for at in places {
            // Long enough for a tooltip to have come up.
            for _ in 0..8 {
                self.time += 0.08;
                self.frame(vec![Event::PointerMoved(at)], NONE);
            }
            let mut last = self.seen;
            let mut changes = 0;
            for _ in 0..8 {
                self.frame(vec![Event::PointerMoved(at)], NONE);
                changes += usize::from(self.seen != last);
                last = self.seen;
            }
            if changes >= 3 {
                found.push(at);
            }
        }
        found
    }

    /// Flicker anywhere in the window. Every pixel row and every pixel
    /// column is visited, at a few places each, because the strip between
    /// two widgets where this goes wrong can be one pixel wide.
    fn flicker_anywhere(&mut self) -> Vec<Pos2> {
        let rows = (2..680).flat_map(|y| (30..1000).step_by(97).map(move |x| Pos2::new(x as f32, y as f32)));
        let columns = (2..1000).flat_map(|x| (30..680).step_by(61).map(move |y| Pos2::new(x as f32, y as f32)));
        let mut found = self.flicker(rows);
        found.extend(self.flicker(columns));
        found
    }
}

/// Nowhere in the window does a resting pointer make things come and go:
/// with every panel open, and with each of the windows over it.
#[test]
#[ignore = "slow: a few minutes"]
fn nothing_flickers_under_a_resting_pointer() {
    let mut h = Harness::new(r"\frac{a}{b}+\sqrt{x}");
    h.key(Key::N, ctrl());
    h.text("c");
    h.app.settings.history = true;
    h.app.settings.preview = true;
    h.app.settings.symbols = true;
    assert_eq!(h.flicker_anywhere(), [], "with every panel open");
    for window in ["shortcuts", "delimiters", "matrix", "preamble"] {
        match window {
            "shortcuts" => h.app.show_shortcuts = true,
            "delimiters" => h.app.show_delimiters = true,
            "matrix" => h.app.show_matrix = true,
            _ => h.app.show_preamble = true,
        }
        assert_eq!(h.flicker_anywhere(), [], "with the {window} window open");
        h.app.show_shortcuts = false;
        h.app.show_delimiters = false;
        h.app.show_matrix = false;
        h.app.show_preamble = false;
    }
}

#[test]
fn history_keeps_and_restores_equations() {
    let mut h = Harness::new("a+b");
    // Starting a new formula keeps the old one.
    h.key(Key::N, ctrl());
    assert_eq!(h.latex(), "");
    assert_eq!(h.app.history.entries().len(), 1);
    h.text("c");
    // Loading from history swaps them: the one left behind is kept too.
    let old = h.app.history.entries()[0].latex.clone();
    h.app.load_from_history(&old);
    h.frame(Vec::new(), NONE);
    assert_eq!(h.latex(), "a+b");
    let all: Vec<String> = h.app.history.entries().iter().map(|e| e.latex.clone()).collect();
    assert_eq!(all.len(), 2);
    assert!(all[0].contains('c') && all[1].contains("a+b"));
    // Undo goes back to what was there before loading.
    h.key(Key::Z, ctrl());
    assert_eq!(h.latex(), "c");
    // Thumbnails can be drawn for every entry.
    let ctx = h.ctx.clone();
    for latex in all {
        assert!(h.app.thumbnail(&ctx, &latex).is_some());
    }
}

#[test]
fn source_box_edits_the_contents() {
    let mut h = Harness::new("\\[x\\]");
    assert_eq!(h.app.source, "x");
    // Plain contents keep the current type.
    h.app.source = "y^2".into();
    let full = h.app.wrap(&h.app.source.clone());
    h.app.editor.set_latex(&full);
    assert_eq!(h.app.editor.latex().replace('\n', ""), "\\[y^{2}\\]");
    // The type selector's wrapper follows the formula type.
    h.app.editor.set_hull(Hull::Inline);
    assert_eq!(h.app.wrap("z"), "$z$");
    h.app.editor.set_hull(Hull::Env("align*".into()));
    assert_eq!(h.app.wrap("a&=b"), "\\begin{align*}a&=b\\end{align*}");
}

#[test]
fn status_line_says_where_the_cursor_is() {
    let mut h = Harness::new("\\frac{a}{b}+\\alpha");
    assert_eq!(h.app.breadcrumb(), "display      after \\alpha");
    h.click(h.at(&cell(0, 1), 1), NONE);
    assert_eq!(h.app.breadcrumb(), "display  ›  fraction  ›  denominator");
    let mut h = Harness::new("x^{2}");
    h.key(Key::ArrowUp, NONE);
    assert_eq!(h.app.breadcrumb(), "display  ›  superscript");
}

#[test]
fn copy_goes_through_the_injected_clipboard() {
    let mut h = Harness::new("");
    h.text("a+b");
    // Asked for at once, while typesetting is still under way: the copy
    // happens when the result arrives.
    h.key(Key::C, Modifiers { shift: true, ..ctrl() });
    h.settle();
    let held = h.clipboard.0.borrow();
    let (format, formula, svg) = held.picture.as_ref().expect("a picture was copied");
    assert_eq!((*format, formula.as_str()), (Format::Svg, "\\[\na+b\n\\]"));
    // Enlarged from LaTeX's 10 pt to the default 36 pt.
    assert!(svg.contains("width='108pt'"), "{svg}");
    drop(held);
    // The copied equation is in the history.
    assert_eq!(h.app.history.entries()[0].latex, "\\[\na+b\n\\]");
}

#[test]
fn a_latex_error_is_reported_and_nothing_is_copied() {
    let mut h = Harness::new("\\[\\broken\\]");
    h.settle();
    assert!(matches!(h.app.preview.state(), PreviewState::Failed(m) if m.contains("Undefined control sequence")));
    h.key(Key::C, Modifiers { shift: true, ..ctrl() });
    h.settle();
    assert!(h.clipboard.0.borrow().picture.is_none());
    assert!(h.app.status.starts_with("Nothing to copy"), "{}", h.app.status);
}

#[test]
fn preferences_reach_the_store_and_come_back() {
    let mut h = Harness::new("");
    h.app.settings.symbols = true;
    h.app.settings.set_zoom(48.0);
    h.frame(Vec::new(), NONE);
    let stored = h.app.store.load().expect("saved");
    let read = Settings::parse(&stored);
    assert!(read.symbols && !read.history && read.zoom == 48.0, "{stored}");
}

const NORM: &str = "\\newcommand{\\norm}[1]{\\left\\lVert #1\\right\\rVert}";

#[test]
fn an_applied_preamble_is_used_by_latex_the_editor_and_the_preferences() {
    let mut h = Harness::new("");
    h.text("\\norm x");
    h.settle();
    // Not defined yet: LaTeX refuses it and the editor sees a bare name.
    assert!(matches!(h.app.preview.state(), PreviewState::Failed(_)));
    assert_eq!(h.app.editor.formula().body().len(), 2);

    h.app.show_preamble = true;
    h.app.preamble_draft = format!("{NORM}\n");
    h.frame(Vec::new(), NONE);
    h.app.apply_preamble();
    h.settle();
    assert!(h.app.status.contains("1 macro"), "{}", h.app.status);
    // The formula on screen became a structure and is typeset again.
    assert_eq!(h.latex(), "\\norm{x}");
    assert_eq!(h.app.preview.current().expect("typeset").preamble, NORM);
    // The source box follows.
    assert_eq!(h.app.source.trim(), "\\norm{x}");
    // It is remembered.
    assert_eq!(Settings::parse(&h.app.store.load().expect("saved")).preamble, NORM);

    // Typing the macro now gives its argument a cell.
    h.app.new_formula();
    h.frame(Vec::new(), NONE);
    h.text("\\norm y");
    h.key(Key::ArrowRight, NONE);
    h.text("+1");
    assert_eq!(h.latex(), "\\norm{y}+1");
    // It is drawn as its expansion, not as an unknown command.
    let canvas = h.app.canvas.as_ref().expect("canvas");
    assert!(canvas.layout.rows.iter().any(|r| r.path == cell(0, 0)));
}

#[test]
fn a_picture_brings_its_preamble_to_a_session() {
    let dir = std::env::temp_dir().join(format!("miktexit-app-preamble-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("eq.png");
    let saved = Arc::new(AtomicBool::new(false));
    let (session, _) = Session::open(&file, saved.clone()).expect("open");

    // Made where the preamble is set up.
    let mut h = Harness::new("");
    h.app.preamble_draft = NORM.to_string();
    h.app.apply_preamble();
    h.app.session = Some(session);
    h.text("\\norm x");
    let ctx = h.ctx.clone();
    h.app.finish_session(&ctx);
    h.settle();
    assert!(saved.load(Ordering::SeqCst), "{}", h.app.status);

    // Opened where it is not: the picture's preamble is used, for this
    // window only.
    let (session, latex) = Session::open(&file, Arc::default()).expect("reopen");
    assert_eq!(session.preamble(), Some(NORM));
    let mut h = Harness::new(&latex);
    h.app = h.app.with_session(session);
    h.settle();
    assert_eq!(h.latex(), "\\norm{x}");
    assert_eq!(h.app.editor.formula().body().len(), 1);
    assert!(h.app.preview.current().is_some());
    assert!(h.app.preamble_borrowed && h.app.settings.preamble.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_dialogs_insert_what_they_are_set_to() {
    let mut h = Harness::new("");
    h.text("ab");
    h.key(Key::ArrowLeft, SHIFT);
    // Both windows draw without trouble.
    h.app.show_delimiters = true;
    h.app.show_matrix = true;
    h.frame(Vec::new(), NONE);
    h.frame(Vec::new(), NONE);

    // Around the selection, growing: ( b ].
    h.app.delimiters = dialogs::DelimiterChoice { left: 0, right: 3, matched: false, size: 0 };
    h.app.insert_chosen_delimiters();
    assert_eq!(h.latex(), "a\\left(b\\right]");
    // Fixed size, one side only.
    h.app.editor.set_latex("x");
    h.app.delimiters = dialogs::DelimiterChoice { left: 19, right: 9, matched: false, size: 2 };
    h.app.insert_chosen_delimiters();
    assert_eq!(h.latex(), "x\\Bigr\\rangle");

    h.app.editor.set_latex("\\[\\]");
    h.app.matrix = dialogs::MatrixChoice { rows: 1, cols: 3, kind: 1, columns: String::new(), valign: 'c' };
    h.app.insert_chosen_matrix();
    assert_eq!(h.latex(), "\\begin{bmatrix} &  & \\end{bmatrix}");
    h.app.editor.set_latex("\\[\\]");
    h.app.matrix = dialogs::MatrixChoice { rows: 2, cols: 2, kind: 7, columns: "r|l".into(), valign: 'b' };
    h.app.insert_chosen_matrix();
    assert_eq!(h.latex(), "\\begin{array}[b]{r|l} & \\\\  & \\end{array}");
    // The toolbar entries open the dialogs.
    h.app.show_delimiters = false;
    h.app.apply(Action::DelimiterDialog);
    assert!(h.app.show_delimiters);
}

#[test]
fn the_latex_is_copied_with_one_key() {
    let mut h = Harness::new("");
    h.text("x^2");
    h.key(Key::L, Modifiers { shift: true, ..ctrl() });
    assert_eq!(h.clipboard.0.borrow().text.as_deref(), Some("\\[\nx^{2}\n\\]"));
    assert_eq!(h.app.status, "LaTeX copied");
    // No picture was needed for it.
    assert!(h.clipboard.0.borrow().picture.is_none());
}

#[test]
fn an_unknown_command_turns_red_only_when_tex_rejects_it() {
    let mut h = Harness::new("\\[\\notacommand\\]");
    h.frame(Vec::new(), NONE);
    // Not typeset yet: it may be something a package defines.
    assert!(!h.app.canvas.as_ref().expect("canvas").key.3);
    h.settle();
    assert!(h.app.preview.current().is_some());
    assert!(!h.app.canvas.as_ref().expect("canvas").key.3);
    // TeX says it is undefined.
    h.app.editor.set_latex("\\[\\broken\\]");
    h.settle();
    h.frame(Vec::new(), NONE);
    assert!(h.app.canvas.as_ref().expect("canvas").key.3);
}

#[test]
fn colours_reach_the_typesetter() {
    let mut h = Harness::new("x");
    h.settle();
    assert_eq!(h.app.tex_options().color, None);
    h.app.settings.color = Some([200, 30, 30]);
    h.app.settings.background = Some([0, 0, 64]);
    h.frame(Vec::new(), NONE);
    // The formula is typeset again although its LaTeX did not change.
    assert!(h.app.preview.is_pending());
    h.settle();
    assert!(h.app.preview.current().is_some());
    let read = Settings::parse(&h.app.store.load().expect("saved"));
    assert_eq!((read.color, read.background), (Some([200, 30, 30]), Some([0, 0, 64])));
}

#[test]
fn a_picture_can_be_opened_as_an_equation() {
    let dir = std::env::temp_dir().join(format!("miktexit-app-open-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    // Made by one window, with a preamble...
    let mut h = Harness::new("");
    h.app.preamble_draft = NORM.to_string();
    h.app.apply_preamble();
    h.text("\\norm x");
    h.settle();
    let rendered = h.app.preview.current().expect("typeset").clone();
    for format in [Format::Svg, Format::Png, Format::Jpeg, Format::Pdf] {
        let file = dir.join(format!("eq.{}", format.extension()));
        std::fs::write(&file, export(&rendered, format, 2.0).expect("export")).expect("write");
        // ...and opened in another that has none.
        let mut h = Harness::new("a+b");
        h.app.open_file(&file);
        h.settle();
        assert_eq!(h.latex(), "\\norm{x}", "{format:?}");
        assert!(h.app.status.starts_with("Opened eq."), "{}", h.app.status);
        assert!(h.app.preamble_borrowed && h.app.preview.current().is_some());
        // What was on screen can be had back.
        assert_eq!(h.app.history.entries()[0].latex, "\\[\na+b\n\\]");
        h.app.editor.undo();
        assert_eq!(h.latex(), "a+b");
    }
    // LaTeX in a text file opens too; a foreign picture is refused politely.
    let mut h = Harness::new("a+b");
    std::fs::write(dir.join("f.tex"), "$\\frac{1}{2}$\n").expect("write");
    h.app.open_file(&dir.join("f.tex"));
    assert_eq!(h.latex(), "\\frac{1}{2}");
    std::fs::write(dir.join("other.png"), b"\x89PNG\r\n\x1a\n").expect("write");
    h.app.open_file(&dir.join("other.png"));
    assert!(h.app.status.contains("holds no equation"), "{}", h.app.status);
    assert_eq!(h.latex(), "\\frac{1}{2}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_session_writes_the_picture_back_on_done() {
    let dir = std::env::temp_dir().join(format!("miktexit-app-session-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("eq.svg");
    let saved = Arc::new(AtomicBool::new(false));
    let (session, latex) = Session::open(&file, saved.clone()).expect("open");
    assert!(latex.is_empty());

    let mut h = Harness::new("");
    h.app.session = Some(session);
    h.text("x^2");
    // Done straight away: it waits for the typesetter, then writes.
    let ctx = h.ctx.clone();
    h.app.finish_session(&ctx);
    assert!(!saved.load(Ordering::SeqCst));
    h.settle();
    assert!(saved.load(Ordering::SeqCst));
    let bytes = std::fs::read(&file).expect("written");
    assert_eq!(miktexit_embed::source(&bytes).as_deref(), Some("\\[\nx^{2}\n\\]"));

    // A second session on the same file opens on that equation.
    let (_, latex) = Session::open(&file, Arc::default()).expect("reopen");
    assert_eq!(latex, "\\[\nx^{2}\n\\]");
    let h2 = Harness::new(&latex);
    assert_eq!(h2.app.editor.latex(), "\\[\nx^{2}\n\\]");

    // An empty equation cannot be handed back.
    let saved = Arc::new(AtomicBool::new(false));
    let (session, _) = Session::open(&dir.join("empty.png"), saved.clone()).expect("open");
    let mut h = Harness::new("");
    h.app.session = Some(session);
    h.app.finish_session(&ctx);
    h.settle();
    assert!(!saved.load(Ordering::SeqCst) && h.app.status.starts_with("Cannot finish"), "{}", h.app.status);
    let _ = std::fs::remove_dir_all(&dir);
}
