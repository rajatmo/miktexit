//! Puts a typeset formula on the Windows clipboard.
//!
//! Each format is offered in the form applications expect, together with
//! fallbacks, so one copy can be pasted into different kinds of program:
//! vector SVG where supported, a transparent PNG next, a plain bitmap last.
//! Formats with no clipboard representation of their own are copied as a
//! file, which pastes into Explorer, mail and office programs.

use clipboard_win::{formats, options, raw, Clipboard as SysClipboard};
use miktexit_render::{export, Format, Rendered};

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

/// The Windows clipboard.
pub struct SystemClipboard;

impl Clipboard for SystemClipboard {
    fn copy(&mut self, rendered: &Rendered, format: Format) -> Result<String, String> {
        copy(rendered, format)
    }

    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        let _clipboard = SysClipboard::new_attempts(10).map_err(sys)?;
        raw::set_string(text).map_err(sys)
    }

    fn paste_text(&mut self) -> Option<String> {
        clipboard_win::get_clipboard_string().ok()
    }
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

/// Pixels per point for images on the clipboard: 300 dpi.
const IMAGE_SCALE: f32 = 300.0 / 72.0;

fn sys(e: impl std::fmt::Display) -> String {
    format!("clipboard: {e}")
}

fn set(name: &str, data: &[u8]) -> Result<(), String> {
    let id = raw::register_format(name).ok_or("cannot register clipboard format")?;
    raw::set_without_clear(id.get(), data).map_err(sys)
}

/// A device-independent bitmap is a BMP file without its 14-byte header.
fn set_bitmap(rendered: &Rendered) -> Result<(), String> {
    let bmp = export(rendered, Format::Bmp, IMAGE_SCALE).map_err(|e| e.to_string())?;
    raw::set_without_clear(formats::CF_DIB, &bmp[14..]).map_err(sys)
}

fn set_png(rendered: &Rendered) -> Result<(), String> {
    let png = export(rendered, Format::Png, IMAGE_SCALE).map_err(|e| e.to_string())?;
    set("PNG", &png)
}

/// Writes the formula to a temporary file and puts that file on the
/// clipboard.
fn set_file(bytes: &[u8], format: Format) -> Result<(), String> {
    let dir = std::env::temp_dir().join("miktexit-clipboard");
    std::fs::create_dir_all(&dir).map_err(sys)?;
    let path = dir.join(format!("equation.{}", format.extension()));
    std::fs::write(&path, bytes).map_err(sys)?;
    raw::set_file_list_with(&[path.to_string_lossy()], options::NoClear).map_err(sys)
}

fn copy(rendered: &Rendered, format: Format) -> Result<String, String> {
    let _clipboard = SysClipboard::new_attempts(10).map_err(sys)?;
    raw::empty().map_err(sys)?;
    let bytes = export(rendered, format, IMAGE_SCALE).map_err(|e| e.to_string())?;
    match format {
        Format::Svg => {
            set("image/svg+xml", &bytes)?;
            set_png(rendered)?;
            set_bitmap(rendered)?;
        }
        Format::Png => {
            set("PNG", &bytes)?;
            set_bitmap(rendered)?;
        }
        Format::Jpeg => {
            set("JFIF", &bytes)?;
            set_bitmap(rendered)?;
        }
        Format::Tiff => {
            raw::set_without_clear(formats::CF_TIFF, &bytes).map_err(sys)?;
            set_bitmap(rendered)?;
        }
        Format::Bmp => raw::set_without_clear(formats::CF_DIB, &bytes[14..]).map_err(sys)?,
        Format::Pdf => {
            set("Portable Document Format", &bytes)?;
            set_file(&bytes, format)?;
        }
        Format::Eps => {
            set("Encapsulated PostScript", &bytes)?;
            set_file(&bytes, format)?;
        }
        Format::Dvi => set_file(&bytes, format)?,
        Format::Tex => {
            raw::set_string_with(&rendered.tex, options::NoClear).map_err(sys)?;
            set_file(&bytes, format)?;
        }
    }
    Ok(match format {
        Format::Svg => "Copied as SVG (with PNG and bitmap fallbacks)".into(),
        Format::Pdf | Format::Eps | Format::Dvi => format!("Copied as {} file", format.label()),
        Format::Tex => "Copied the LaTeX document".into(),
        other => format!("Copied as {} image", other.label()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use miktexit_render::{render, Options};

    /// Copies in every format and checks what ends up on the clipboard.
    /// Overwrites the clipboard, so it only runs when asked:
    /// `cargo test -p miktexit -- --ignored --nocapture`
    #[test]
    #[ignore = "needs MiKTeX and overwrites the clipboard"]
    fn every_format_reaches_the_clipboard() {
        let rendered = render("\\[E=mc^{2}\\]", &Options::default()).expect("typeset");
        let available = |name: &str| {
            let _c = SysClipboard::new_attempts(10).expect("open");
            raw::register_format(name).is_some_and(|id| raw::is_format_avail(id.get()))
        };
        let builtin = |id: u32| {
            let _c = SysClipboard::new_attempts(10).expect("open");
            raw::is_format_avail(id)
        };
        for format in Format::ALL {
            let message = copy(&rendered, format).unwrap_or_else(|e| panic!("{}: {e}", format.label()));
            println!("{:<15} {message}", format.label());
            match format {
                Format::Svg => {
                    assert!(available("image/svg+xml") && available("PNG") && builtin(formats::CF_DIB));
                }
                Format::Png => assert!(available("PNG") && builtin(formats::CF_DIB)),
                Format::Jpeg => assert!(available("JFIF") && builtin(formats::CF_DIB)),
                Format::Tiff => assert!(builtin(formats::CF_TIFF) && builtin(formats::CF_DIB)),
                Format::Bmp => assert!(builtin(formats::CF_DIB)),
                Format::Pdf => assert!(available("Portable Document Format") && builtin(formats::CF_HDROP)),
                Format::Eps | Format::Dvi => assert!(builtin(formats::CF_HDROP)),
                Format::Tex => assert!(builtin(formats::CF_UNICODETEXT) && builtin(formats::CF_HDROP)),
            }
        }
        // Leave the default (SVG) on the clipboard.
        copy(&rendered, Format::Svg).expect("svg");
    }
}
