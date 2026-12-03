//! Hooks for driving the real window from scripts: a self-screenshot and
//! a start-up timer. OS screen capture cannot see the GL window, so the
//! app takes the picture itself.

use eframe::egui;
use std::time::Instant;

#[derive(Default)]
pub struct TestAids {
    /// `--screenshot FILE`: save the window as a PNG once it has settled,
    /// then close.
    pub screenshot: Option<String>,
    /// `--bench-start`: record the time to the first frames, then close.
    pub bench: bool,
    frames: u32,
}

impl TestAids {
    /// Call once per frame. `busy` is true while typesetting is under way.
    pub fn frame(&mut self, ctx: &egui::Context, started: Instant, busy: bool) {
        self.frames += 1;
        if self.bench {
            if self.frames == 2 {
                // GUI programs have no console; leave the number in a file.
                let ms = started.elapsed().as_millis();
                let _ = std::fs::write(std::env::temp_dir().join("miktexit-start-ms.txt"), ms.to_string());
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
            return;
        }
        let Some(path) = self.screenshot.clone() else { return };
        ctx.request_repaint();
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let [w, h] = image.size;
            if let Some(mut pixmap) = tiny_skia::Pixmap::new(w as u32, h as u32) {
                for (dst, src) in pixmap.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(image.pixels.iter()) {
                    dst.copy_from_slice(&src.to_array());
                }
                if let Err(e) = pixmap.save_png(&path) {
                    eprintln!("screenshot: {e}");
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let settled = !busy && self.frames > 90;
        if settled || self.frames > 1500 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
    }
}
