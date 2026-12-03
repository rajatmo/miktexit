//! An editing session on behalf of another program.
//!
//! `miktexit --edit FILE` opens the equation stored in a picture file and,
//! when the user presses Done, writes the new picture back to the same
//! file. The host learns the outcome from the exit status (see
//! `miktexit_embed::app`).

use miktexit_embed::{preamble, source, Format, Rendered};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct Session {
    file: PathBuf,
    format: Format,
    /// Set once the file has been written; shared with `main`, which turns
    /// it into the exit status.
    saved: Arc<AtomicBool>,
    /// The preamble stored in the picture, if it has one.
    preamble: Option<String>,
}

impl Session {
    /// Starts a session on `file`. Returns it with the LaTeX found in the
    /// file, which is empty for a new or foreign picture.
    pub fn open(file: &Path, saved: Arc<AtomicBool>) -> Result<(Session, String), String> {
        let format = file
            .extension()
            .and_then(|e| e.to_str())
            .and_then(Format::from_extension)
            .ok_or_else(|| format!("{}: the extension does not name a format miktexit writes", file.display()))?;
        let bytes = std::fs::read(file).unwrap_or_default();
        let latex = source(&bytes).unwrap_or_default();
        Ok((Session { file: file.to_path_buf(), format, saved, preamble: preamble(&bytes) }, latex))
    }

    /// The preamble the picture was typeset with, if it carries one.
    pub fn preamble(&self) -> Option<&str> {
        self.preamble.as_deref()
    }

    pub fn file_name(&self) -> String {
        self.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// Writes the finished equation to the session's file. `scale` is
    /// pixels per point for image formats.
    pub fn finish(&self, rendered: &Rendered, scale: f32) -> Result<(), String> {
        let bytes = miktexit_render::export(rendered, self.format, scale).map_err(|e| e.to_string())?;
        std::fs::write(&self.file, bytes).map_err(|e| format!("{}: {e}", self.file.display()))?;
        self.saved.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rendered(formula: &str) -> Rendered {
        Rendered {
            svg: "<svg xmlns='http://www.w3.org/2000/svg' width='20pt' height='10pt' viewBox='0 0 20 10'><rect width='20' height='10'/></svg>".into(),
            dvi: Vec::new(),
            tex: String::new(),
            formula: formula.into(),
            preamble: String::new(),
        }
    }

    #[test]
    fn a_session_reads_and_rewrites_its_file() {
        let dir = std::env::temp_dir().join(format!("miktexit-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        for ext in ["svg", "png"] {
            let file = dir.join(format!("eq.{ext}"));
            let saved = Arc::new(AtomicBool::new(false));
            // A new file: nothing to load, nothing saved yet.
            let (session, latex) = Session::open(&file, saved.clone()).expect("open");
            assert_eq!((latex.as_str(), saved.load(Ordering::SeqCst)), ("", false));
            assert_eq!(session.file_name(), format!("eq.{ext}"));
            session.finish(&rendered("\\[a^2\\]"), 2.0).expect("finish");
            assert!(saved.load(Ordering::SeqCst));
            // Opening it again brings the equation back.
            let (_, latex) = Session::open(&file, Arc::default()).expect("reopen");
            assert_eq!(latex, "\\[a^2\\]");
        }
        assert!(Session::open(&dir.join("eq.docx"), Arc::default()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
