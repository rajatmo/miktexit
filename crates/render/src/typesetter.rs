//! The seam between miktexit and the TeX installation.
//!
//! Everything that needs a formula typeset asks a [`Typesetter`], so the
//! window, the command line and host applications do not depend on MiKTeX
//! being the thing that answers. Tests substitute their own.

use crate::{render, Options, RenderError, Rendered};

/// Turns one formula, with its math delimiters, into a cropped drawing.
pub trait Typesetter: Send + Sync {
    fn typeset(&self, formula: &str, options: &Options) -> Result<Rendered, RenderError>;
}

/// The MiKTeX installation on PATH.
#[derive(Debug, Clone, Copy, Default)]
pub struct MikTex;

impl Typesetter for MikTex {
    fn typeset(&self, formula: &str, options: &Options) -> Result<Rendered, RenderError> {
        render(formula, options)
    }
}

impl<F> Typesetter for F
where
    F: Fn(&str, &Options) -> Result<Rendered, RenderError> + Send + Sync,
{
    fn typeset(&self, formula: &str, options: &Options) -> Result<Rendered, RenderError> {
        self(formula, options)
    }
}
