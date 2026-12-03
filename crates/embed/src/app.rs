//! Hands a picture to the miktexit window for editing.
//!
//! The window is a separate program, so a host needs no window toolkit
//! from miktexit and cannot be brought down by it. The contract is one
//! file: the host names a picture file, the user edits, and on **Done**
//! the file is replaced with the new picture.
//!
//! ```text
//! miktexit --edit FILE [--size PT]
//!   exit 0   FILE was written
//!   exit 3   the user closed the window without finishing
//! ```
//!
//! If `FILE` exists and carries LaTeX the window opens on that equation;
//! otherwise it opens empty. The format follows the file's extension.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Exit status of the window when the user gives up.
pub const EXIT_CANCELLED: i32 = 3;

/// How an editing session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The file now holds the edited equation.
    Saved,
    /// The user closed the window; the file is as it was.
    Cancelled,
}

/// The miktexit program: next to the running program, or on PATH.
pub fn locate() -> PathBuf {
    let name = if cfg!(windows) { "miktexit.exe" } else { "miktexit" };
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .filter(|beside| beside.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// The command that edits `file`, for hosts that run processes their own
/// way (asynchronously, say).
pub fn command(program: &Path, file: &Path, font_pt: Option<f32>) -> Command {
    let mut cmd = Command::new(program);
    cmd.arg("--edit").arg(file);
    if let Some(pt) = font_pt {
        cmd.arg("--size").arg(pt.to_string());
    }
    cmd
}

/// Opens `file` in the miktexit window and waits until the user is done.
pub fn edit(program: &Path, file: &Path, font_pt: Option<f32>) -> io::Result<Outcome> {
    let status = command(program, file, font_pt).status()?;
    match status.code() {
        Some(0) => Ok(Outcome::Saved),
        Some(EXIT_CANCELLED) => Ok(Outcome::Cancelled),
        other => Err(io::Error::other(format!("miktexit ended with status {other:?}"))),
    }
}
