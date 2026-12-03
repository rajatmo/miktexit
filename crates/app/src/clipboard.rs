//! Copying a typeset formula to the clipboard.
//!
//! The window asks for a [`Clipboard`]; which one it gets depends on the
//! system (see `windows.rs` and `unix.rs`) or, in tests, is a
//! [`MemoryClipboard`].

use miktexit_render::{Format, Rendered};

#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use unix::SystemClipboard;
#[cfg(windows)]
pub use windows::SystemClipboard;

/// What the window needs from a clipboard. The system one is
/// [`SystemClipboard`]; tests use [`MemoryClipboard`].
pub trait Clipboard {
    /// Copies `rendered` in `format`. Returns a short description of what
    /// is now on the clipboard.
    fn copy(&mut self, rendered: &Rendered, format: Format) -> Result<String, String>;
    fn copy_text(&mut self, text: &str) -> Result<(), String>;
    /// Text currently on the clipboard, if any.
    fn paste_text(&mut self) -> Option<String>;
}

/// What a [`MemoryClipboard`] holds.
#[cfg(test)]
#[derive(Default)]
pub struct Held {
    pub text: Option<String>,
    /// The last picture copied: its format, the formula it shows, and
    /// its SVG (which records the size).
    pub picture: Option<(Format, String, String)>,
}

/// A clipboard that lives in the program, so tests can copy and paste
/// without disturbing the real one. Clones share what is held.
#[cfg(test)]
#[derive(Default, Clone)]
pub struct MemoryClipboard(pub std::rc::Rc<std::cell::RefCell<Held>>);

#[cfg(test)]
impl Clipboard for MemoryClipboard {
    fn copy(&mut self, rendered: &Rendered, format: Format) -> Result<String, String> {
        self.0.borrow_mut().picture = Some((format, rendered.formula.clone(), rendered.svg.clone()));
        Ok(format!("Copied as {}", format.label()))
    }

    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        self.0.borrow_mut().text = Some(text.to_string());
        Ok(())
    }

    fn paste_text(&mut self) -> Option<String> {
        self.0.borrow().text.clone()
    }
}
