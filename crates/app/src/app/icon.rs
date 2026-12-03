//! The window icon.

use super::ACCENT;
use eframe::egui;
use miktexit_core::parse_formula;
use miktexit_layout::raster::{self, Palette};
use miktexit_layout::{Engine, MathFont};

/// The app icon: a capital sigma on a disc of the accent colour.
pub fn window_icon(font: &MathFont) -> egui::IconData {
    const SIZE: u32 = 64;
    let mut pixmap = tiny_skia::Pixmap::new(SIZE, SIZE).expect("icon size");
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(ACCENT.r(), ACCENT.g(), ACCENT.b(), 255);
    paint.anti_alias = true;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.push_circle(32.0, 32.0, 30.0);
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
    }
    let layout = Engine::new(font, 34.0).layout(&parse_formula("$\\Sigma$").value);
    let white = Palette { normal: [255, 255, 255, 255], dim: [255, 255, 255, 255], unknown: [255, 255, 255, 255] };
    let (x, y) = ((SIZE as f32 - layout.w) / 2.0, (SIZE as f32 + layout.h - layout.d) / 2.0);
    raster::draw(&mut pixmap, &layout, font, x, y, &white);
    let rgba = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    egui::IconData { rgba: rgba.collect(), width: SIZE, height: SIZE }
}
