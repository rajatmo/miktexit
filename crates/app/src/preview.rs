//! The typeset preview: has the current formula typeset on a background thread
//! a moment after the last change, and keeps the result or the LaTeX error.

use eframe::egui;
use miktexit_render::{rasterize, Options, Rendered, Typesetter};
use std::sync::Arc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// How long the formula must stay unchanged before it is typeset.
const DEBOUNCE: Duration = Duration::from_millis(350);
/// Screen pixels per TeX point in the preview, before display scaling.
const SCALE: f32 = 2.2;

pub enum PreviewState {
    Idle,
    Working,
    Failed(String),
    Ready {
        texture: egui::TextureHandle,
        /// The formula has changed since this was typeset.
        stale: bool,
    },
}

struct Job {
    latex: String,
    preamble: String,
    pixels_per_point: f32,
}

struct Done {
    latex: String,
    preamble: String,
    result: Result<(Rendered, tiny_skia::Pixmap), String>,
}

pub struct Preview {
    ctx: egui::Context,
    jobs: Sender<Job>,
    results: Receiver<Done>,
    state: PreviewState,
    /// What goes before the document starts: the user's macros.
    preamble: String,
    /// The preamble changed, so the formula must be typeset again.
    again: bool,
    /// The LaTeX last seen, and when it changed.
    seen: String,
    changed_at: Instant,
    /// The LaTeX of the job in flight or last finished.
    submitted: String,
    busy: bool,
    /// The last successful result and the LaTeX it belongs to.
    last: Option<(String, Rendered)>,
}

impl Preview {
    pub fn new(ctx: egui::Context, typesetter: Arc<dyn Typesetter>) -> Self {
        let (jobs, job_rx) = channel::<Job>();
        let (done_tx, results) = channel::<Done>();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            while let Ok(mut job) = job_rx.recv() {
                // Only the newest request matters.
                while let Ok(newer) = job_rx.try_recv() {
                    job = newer;
                }
                let result = typeset(typesetter.as_ref(), &job.latex, &job.preamble, job.pixels_per_point);
                if done_tx.send(Done { latex: job.latex, preamble: job.preamble, result }).is_err() {
                    break;
                }
                repaint.request_repaint();
            }
        });
        Preview {
            ctx,
            jobs,
            results,
            state: PreviewState::Idle,
            preamble: String::new(),
            again: false,
            seen: String::new(),
            changed_at: Instant::now(),
            submitted: String::new(),
            busy: false,
            last: None,
        }
    }

    pub fn state(&self) -> &PreviewState {
        &self.state
    }

    /// True while a result for the current formula is still on its way.
    pub fn is_pending(&self) -> bool {
        !is_blank(&self.seen) && (self.busy || self.again || self.seen != self.submitted)
    }

    /// The typeset result, if it matches the current formula.
    pub fn current(&self) -> Option<&Rendered> {
        self.last.as_ref().filter(|(latex, _)| *latex == self.seen).map(|(_, r)| r)
    }

    /// Sets the preamble formulas are typeset with. The current formula
    /// is typeset again.
    pub fn set_preamble(&mut self, preamble: &str) {
        if preamble == self.preamble {
            return;
        }
        self.preamble = preamble.to_string();
        // Nothing typeset so far belongs to this preamble.
        self.again = true;
        self.last = None;
        self.changed_at = Instant::now();
        if let PreviewState::Ready { stale, .. } = &mut self.state {
            *stale = true;
        }
    }

    /// Call every frame with the current LaTeX.
    pub fn request(&mut self, latex: &str, pixels_per_point: f32) {
        while let Ok(done) = self.results.try_recv() {
            self.busy = false;
            if done.preamble != self.preamble {
                // Typeset with a preamble that has since been replaced.
                continue;
            }
            let current = done.latex == self.seen;
            match done.result {
                Ok((rendered, pixmap)) => {
                    let image = egui::ColorImage::from_rgba_premultiplied(
                        [pixmap.width() as usize, pixmap.height() as usize],
                        pixmap.data(),
                    );
                    let texture = self.ctx.load_texture("preview", image, egui::TextureOptions::LINEAR);
                    self.state = PreviewState::Ready { texture, stale: !current };
                    self.last = Some((done.latex, rendered));
                }
                // An error for text that has since changed is not worth showing.
                Err(e) if current => {
                    self.state = PreviewState::Failed(e);
                    self.last = None;
                }
                Err(_) => {}
            }
        }

        if latex != self.seen {
            self.seen = latex.to_string();
            self.changed_at = Instant::now();
            if let PreviewState::Ready { stale, .. } = &mut self.state {
                *stale = true;
            }
        }
        if (self.seen == self.submitted && !self.again) || self.busy {
            return;
        }
        let waited = self.changed_at.elapsed();
        if waited < DEBOUNCE {
            self.ctx.request_repaint_after(DEBOUNCE - waited);
            return;
        }
        self.again = false;
        if is_blank(&self.seen) {
            self.submitted = self.seen.clone();
            self.state = PreviewState::Idle;
            self.last = None;
            return;
        }
        self.submitted = self.seen.clone();
        self.busy = true;
        if matches!(self.state, PreviewState::Idle | PreviewState::Failed(_)) {
            self.state = PreviewState::Working;
        }
        let _ = self.jobs.send(Job { latex: self.seen.clone(), preamble: self.preamble.clone(), pixels_per_point });
    }
}

fn is_blank(latex: &str) -> bool {
    let body: String = latex.chars().filter(|c| !c.is_whitespace()).collect();
    matches!(body.as_str(), "" | "$$" | "\\[\\]")
}

fn typeset(
    typesetter: &dyn Typesetter,
    latex: &str,
    preamble: &str,
    pixels_per_point: f32,
) -> Result<(Rendered, tiny_skia::Pixmap), String> {
    let options = Options { preamble: preamble.to_string(), ..Options::default() };
    let rendered = typesetter.typeset(latex, &options).map_err(|e| e.to_string())?;
    let pixmap = rasterize(&rendered.svg, SCALE * pixels_per_point).map_err(|e| e.to_string())?;
    Ok((rendered, pixmap))
}
