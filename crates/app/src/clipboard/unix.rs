//! The clipboard on Linux, under Wayland or X11.
//!
//! The data is handed to `wl-copy` (Wayland) or `xclip` (X11), which keep
//! it available after this program has moved on. Each copy offers one
//! type: unlike on Windows there are no fallback forms, so a program that
//! does not take, say, SVG pastes nothing. Formats without a type of their
//! own are copied as a file.

use super::Clipboard;
use miktexit_render::{export, Format, Rendered};
use std::io::Write;
use std::process::{Command, Stdio};

/// Pixels per point for images on the clipboard: 300 dpi.
const IMAGE_SCALE: f32 = 300.0 / 72.0;

const NO_TOOL: &str = "Copying needs wl-clipboard (Wayland) or xclip (X11) installed";

/// The desktop's clipboard.
pub struct SystemClipboard;

/// The helper programs that can be used here, best first.
fn tools() -> Vec<&'static str> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    if wayland {
        vec!["wl-copy", "xclip"]
    } else {
        vec!["xclip", "wl-copy"]
    }
}

/// Puts `data` on the clipboard as `mime`.
fn offer(mime: &str, data: &[u8]) -> Result<(), String> {
    for tool in tools() {
        let mut command = Command::new(tool);
        match tool {
            "wl-copy" => command.args(["--type", mime]),
            _ => command.args(["-selection", "clipboard", "-t", mime, "-i"]),
        };
        // The helper stays behind to serve the data; it must not hold on
        // to our output streams, or waiting for it would never end.
        command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        let Ok(mut child) = command.spawn() else { continue };
        let written = child.stdin.take().map(|mut stdin| stdin.write_all(data));
        let status = child.wait().map_err(|e| format!("clipboard: {e}"))?;
        return match (written, status.success()) {
            (Some(Ok(())), true) => Ok(()),
            _ => Err(format!("clipboard: {tool} failed")),
        };
    }
    Err(NO_TOOL.into())
}

/// Writes the formula to a temporary file and puts that file on the
/// clipboard, as file managers and mail programs expect.
fn offer_file(bytes: &[u8], format: Format) -> Result<(), String> {
    let dir = std::env::temp_dir().join("miktexit-clipboard");
    std::fs::create_dir_all(&dir).map_err(|e| format!("clipboard: {e}"))?;
    let path = dir.join(format!("equation.{}", format.extension()));
    std::fs::write(&path, bytes).map_err(|e| format!("clipboard: {e}"))?;
    offer("text/uri-list", format!("file://{}\r\n", path.display()).as_bytes())
}

impl Clipboard for SystemClipboard {
    fn copy(&mut self, rendered: &Rendered, format: Format) -> Result<String, String> {
        let bytes = export(rendered, format, IMAGE_SCALE).map_err(|e| e.to_string())?;
        match format {
            Format::Svg => offer("image/svg+xml", &bytes)?,
            Format::Png => offer("image/png", &bytes)?,
            Format::Jpeg => offer("image/jpeg", &bytes)?,
            Format::Tiff => offer("image/tiff", &bytes)?,
            Format::Bmp => offer("image/bmp", &bytes)?,
            Format::Pdf | Format::Eps | Format::Dvi => offer_file(&bytes, format)?,
            Format::Tex => offer("text/plain;charset=utf-8", rendered.tex.as_bytes())?,
        }
        Ok(match format {
            Format::Pdf | Format::Eps | Format::Dvi => format!("Copied as {} file", format.label()),
            Format::Tex => "Copied the LaTeX document".into(),
            Format::Svg => "Copied as SVG".into(),
            other => format!("Copied as {} image", other.label()),
        })
    }

    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        offer("text/plain;charset=utf-8", text.as_bytes())
    }

    fn paste_text(&mut self) -> Option<String> {
        for tool in tools() {
            let mut command = Command::new(if tool == "wl-copy" { "wl-paste" } else { tool });
            match tool {
                "wl-copy" => command.arg("--no-newline"),
                _ => command.args(["-selection", "clipboard", "-o"]),
            };
            if let Ok(out) = command.stderr(Stdio::null()).output() {
                return out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miktexit_render::{render, Options};

    fn read(mime: &str) -> Vec<u8> {
        let out = if tools()[0] == "wl-copy" {
            Command::new("wl-paste").args(["--no-newline", "--type", mime]).output()
        } else {
            Command::new("xclip").args(["-selection", "clipboard", "-t", mime, "-o"]).output()
        };
        out.map(|o| o.stdout).unwrap_or_default()
    }

    /// Copies in every format and reads the clipboard back. Overwrites
    /// the clipboard, so it only runs when asked:
    /// `cargo test -p miktexit -- --ignored --nocapture`
    #[test]
    #[ignore = "needs TeX and a desktop session; overwrites the clipboard"]
    fn every_format_reaches_the_clipboard() {
        let rendered = render("\\[E=mc^{2}\\]", &Options::default()).expect("typeset");
        let mut clipboard = SystemClipboard;
        for (format, mime, magic) in [
            (Format::Svg, "image/svg+xml", &b"<?xml"[..]),
            (Format::Png, "image/png", &b"\x89PNG"[..]),
            (Format::Jpeg, "image/jpeg", &b"\xFF\xD8"[..]),
            (Format::Tiff, "image/tiff", &b"II"[..]),
            (Format::Bmp, "image/bmp", &b"BM"[..]),
            (Format::Pdf, "text/uri-list", &b"file:///"[..]),
            (Format::Tex, "text/plain;charset=utf-8", &b"\\documentclass"[..]),
        ] {
            let said = clipboard.copy(&rendered, format).unwrap_or_else(|e| panic!("{format:?}: {e}"));
            let got = read(mime);
            println!("{format:?}: {said}; {} bytes as {mime}", got.len());
            assert!(got.starts_with(magic), "{format:?} came back as {:?}", &got[..got.len().min(12)]);
        }
        // The copied picture can be opened again as an equation.
        clipboard.copy(&rendered, Format::Png).expect("copy");
        assert_eq!(miktexit_render::source::extract(&read("image/png")).as_deref(), Some("\\[E=mc^{2}\\]"));
        clipboard.copy_text("x^2").expect("text");
        assert_eq!(clipboard.paste_text().as_deref(), Some("x^2"));
    }
}
