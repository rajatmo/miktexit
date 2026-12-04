//! Draws a [`Layout`] into an RGBA pixel buffer.

use crate::engine::{Ink, Item, Layout};
use crate::font::MathFont;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
use ttf_parser::OutlineBuilder;

/// Colours used for drawing, as RGBA.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub normal: [u8; 4],
    pub dim: [u8; 4],
    pub unknown: [u8; 4],
}

impl Palette {
    pub const LIGHT: Palette =
        Palette { normal: [20, 20, 28, 255], dim: [150, 160, 175, 255], unknown: [190, 40, 40, 255] };
    pub const DARK: Palette =
        Palette { normal: [232, 232, 238, 255], dim: [120, 130, 145, 255], unknown: [255, 120, 110, 255] };

    /// The same colours, with commands the editor does not know drawn
    /// quietly instead of in red. They may well be defined by a package
    /// the preamble loads, which only TeX can tell.
    pub fn trusting(self) -> Palette {
        let dark = self.normal[0] > 128;
        Palette { unknown: if dark { [120, 190, 215, 255] } else { [30, 110, 140, 255] }, ..self }
    }

    fn color(&self, ink: Ink) -> Color {
        let c = match ink {
            Ink::Normal => self.normal,
            Ink::Dim => self.dim,
            Ink::Unknown => self.unknown,
        };
        Color::from_rgba8(c[0], c[1], c[2], c[3])
    }
}

/// Turns glyph outlines (y up, design units) into a path in pixels (y down).
struct Outline {
    builder: PathBuilder,
    scale: f32,
    x: f32,
    y: f32,
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.builder.move_to(self.x + x * self.scale, self.y - y * self.scale);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.builder.line_to(self.x + x * self.scale, self.y - y * self.scale);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.builder.quad_to(
            self.x + x1 * self.scale,
            self.y - y1 * self.scale,
            self.x + x * self.scale,
            self.y - y * self.scale,
        );
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.builder.cubic_to(
            self.x + x1 * self.scale,
            self.y - y1 * self.scale,
            self.x + x2 * self.scale,
            self.y - y2 * self.scale,
            self.x + x * self.scale,
            self.y - y * self.scale,
        );
    }
    fn close(&mut self) {
        self.builder.close();
    }
}

/// Draws `layout` onto `pixmap` with its origin (left edge, baseline) at
/// (`ox`, `oy`) pixels.
pub fn draw(pixmap: &mut Pixmap, layout: &Layout, font: &MathFont, ox: f32, oy: f32, palette: &Palette) {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    for item in &layout.items {
        match *item {
            Item::Glyph { id, x, y, size, ink } => {
                // A glyph of a fallback font has its own scale, known only
                // once it is found, so the outline is scaled afterwards.
                let mut outline = Outline { builder: PathBuilder::new(), scale: 1.0, x: 0.0, y: 0.0 };
                let Some(factor) = font.outline(id, &mut outline) else { continue };
                let scale = size / font.upem * factor;
                let place = Transform::from_scale(scale, scale).post_translate(ox + x, oy + y);
                if let Some(path) = outline.builder.finish().and_then(|p| p.transform(place)) {
                    paint.set_color(palette.color(ink));
                    pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
                }
            }
            Item::Rect { x, y, w, h, ink } => {
                // Keep hairlines visible at small sizes.
                let h = h.max(1.0);
                if let Some(rect) = tiny_skia::Rect::from_xywh(ox + x, oy + y, w.max(0.1), h) {
                    paint.set_color(palette.color(ink));
                    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
                }
            }
            Item::Line { x1, y1, x2, y2, width, ink } => {
                let mut pb = PathBuilder::new();
                pb.move_to(ox + x1, oy + y1);
                pb.line_to(ox + x2, oy + y2);
                if let Some(path) = pb.finish() {
                    paint.set_color(palette.color(ink));
                    let stroke = Stroke { width, ..Stroke::default() };
                    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                }
            }
            Item::Frame { x, y, w, h, ink } => {
                if let Some(rect) = tiny_skia::Rect::from_xywh(ox + x, oy + y, w.max(0.1), h.max(0.1)) {
                    let path = PathBuilder::from_rect(rect);
                    paint.set_color(palette.color(ink));
                    let stroke = Stroke { width: 1.0, ..Stroke::default() };
                    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                }
            }
        }
    }
}

/// Renders a layout to a new pixmap with `margin` pixels around it.
/// Returns the pixmap and the pixel position of the layout's origin.
pub fn render(layout: &Layout, font: &MathFont, margin: f32, palette: &Palette, background: Option<[u8; 4]>) -> (Pixmap, f32, f32) {
    let w = (layout.w + 2.0 * margin).ceil().max(1.0) as u32;
    let h = (layout.h + layout.d + 2.0 * margin).ceil().max(1.0) as u32;
    let mut pixmap = Pixmap::new(w, h).expect("non-zero size");
    if let Some(bg) = background {
        pixmap.fill(Color::from_rgba8(bg[0], bg[1], bg[2], bg[3]));
    }
    let (ox, oy) = (margin, margin + layout.h);
    draw(&mut pixmap, layout, font, ox, oy, palette);
    (pixmap, ox, oy)
}
