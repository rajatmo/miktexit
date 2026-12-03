//! The app icon.
//!
//! It is drawn in TikZ (`installer/icon/icon.tex`); the picture made from
//! that is built into the program.

use eframe::egui;

/// The icon as a PNG file, 256 pixels square.
pub const ICON_PNG: &[u8] = include_bytes!("../../../../installer/appimage/miktexit.png");

/// The icon of the window and the taskbar.
pub fn window_icon() -> Option<egui::IconData> {
    let pixmap = tiny_skia::Pixmap::decode_png(ICON_PNG).ok()?;
    let rgba = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    Some(egui::IconData { rgba: rgba.collect(), width: pixmap.width(), height: pixmap.height() })
}
