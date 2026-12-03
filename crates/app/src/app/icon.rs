//! The app icon.

use super::ACCENT;
use eframe::egui;
use miktexit_core::parse_formula;
use miktexit_layout::raster::{self, Palette};
use miktexit_layout::{Engine, MathFont};

/// The icon drawn `size` pixels square: a capital sigma on a disc of the
/// accent colour.
fn draw(font: &MathFont, size: u32) -> tiny_skia::Pixmap {
    let s = size as f32;
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("icon size");
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(ACCENT.r(), ACCENT.g(), ACCENT.b(), 255);
    paint.anti_alias = true;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.push_circle(s / 2.0, s / 2.0, s * 30.0 / 64.0);
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
    }
    let layout = Engine::new(font, s * 34.0 / 64.0).layout(&parse_formula("$\\Sigma$").value);
    let white = Palette { normal: [255, 255, 255, 255], dim: [255, 255, 255, 255], unknown: [255, 255, 255, 255] };
    let (x, y) = ((s - layout.w) / 2.0, (s + layout.h - layout.d) / 2.0);
    raster::draw(&mut pixmap, &layout, font, x, y, &white);
    pixmap
}

/// The icon of the window and the taskbar.
pub fn window_icon(font: &MathFont) -> egui::IconData {
    const SIZE: u32 = 64;
    let pixmap = draw(font, SIZE);
    let rgba = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    egui::IconData { rgba: rgba.collect(), width: SIZE, height: SIZE }
}

/// The icon as a PNG file, for the installer's `.ico` (see `installer/`).
pub fn icon_png(font: &MathFont, size: u32) -> Result<Vec<u8>, String> {
    draw(font, size.clamp(16, 1024)).encode_png().map_err(|e| e.to_string())
}
