//! miktexit-embed: equations for a host application.
//!
//! A host (a presentation or word-processing program) needs three things,
//! and this crate is only those three:
//!
//! 1. [`picture`]: LaTeX in, a cropped picture out, with its size in
//!    points so it can be placed without measuring.
//! 2. [`source`]: the LaTeX back out of a picture made by miktexit, so
//!    the host can offer "edit equation" on it later.
//! 3. [`app::edit`]: hand a picture file to the miktexit window and wait
//!    for the user to finish.
//!
//! ```no_run
//! use miktexit_embed::{picture, source, MikTex, PictureOptions};
//!
//! let made = picture(&MikTex, "E=mc^2", &PictureOptions::default())?;
//! // place made.bytes at made.width_pt x made.height_pt ...
//! assert_eq!(source(&made.bytes).as_deref(), Some("\\[E=mc^2\\]"));
//! # Ok::<(), miktexit_embed::Error>(())
//! ```
//!
//! Typesetting goes through the [`Typesetter`] trait. [`MikTex`] is the
//! real one; a host can pass its own to cache, queue or fake the work.
//! No window toolkit is linked.

pub mod app;

pub use miktexit_render::{Format, MikTex, Options as TexOptions, RenderError as Error, Rendered, Typesetter};

/// LaTeX typesets formulas for 10 pt text.
pub const TEX_FONT_PT: f32 = 10.0;

/// How a formula without math delimiters of its own is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    /// On its own line, `\[...\]`.
    #[default]
    Display,
    /// In running text, `$...$`.
    Inline,
}

/// What kind of picture to make.
#[derive(Debug, Clone)]
pub struct PictureOptions {
    pub format: Format,
    /// Used when the LaTeX has no `$`, `\[` or environment around it.
    pub style: Style,
    /// Font size the equation should have where it is placed, in points.
    pub font_pt: f32,
    /// Resolution of image formats. Vector formats ignore it.
    pub dpi: f32,
    /// Packages, preamble and margin for the LaTeX run.
    pub tex: TexOptions,
}

impl Default for PictureOptions {
    fn default() -> Self {
        PictureOptions {
            format: Format::Svg,
            style: Style::default(),
            font_pt: TEX_FONT_PT,
            dpi: 300.0,
            tex: TexOptions::default(),
        }
    }
}

/// A typeset equation ready to place.
#[derive(Debug, Clone)]
pub struct Picture {
    pub bytes: Vec<u8>,
    pub format: Format,
    /// Size at which to place the picture, in points (1/72 inch).
    pub width_pt: f32,
    pub height_pt: f32,
    /// The formula as it was typeset, delimiters included. [`source`]
    /// returns the same text from `bytes` when the format can carry it.
    pub latex: String,
}

/// True if the LaTeX already says how it is to be set.
pub fn has_delimiters(latex: &str) -> bool {
    let t = latex.trim_start();
    ["$", "\\[", "\\(", "\\begin{"].iter().any(|d| t.starts_with(d))
}

/// The formula with math delimiters: its own if it has them, otherwise
/// those of `style`.
pub fn formula(latex: &str, style: Style) -> String {
    let body = latex.trim();
    if has_delimiters(body) {
        return body.to_string();
    }
    match style {
        Style::Display => format!("\\[{body}\\]"),
        Style::Inline => format!("${body}$"),
    }
}

/// Things the editor would not understand in this LaTeX, in words. An
/// empty list means the formula can be edited structurally; TeX may still
/// reject it.
pub fn check(latex: &str) -> Vec<String> {
    miktexit_core::parse_formula(&formula(latex, Style::Display)).warnings
}

/// Typesets `latex` and returns it as a picture.
pub fn picture(typesetter: &dyn Typesetter, latex: &str, options: &PictureOptions) -> Result<Picture, Error> {
    let latex = formula(latex, options.style);
    let factor = (options.font_pt / TEX_FONT_PT).max(0.01);
    let rendered = typesetter.typeset(&latex, &options.tex)?.scaled(factor);
    let (width_pt, height_pt) =
        rendered.size_pt().ok_or_else(|| Error::Convert("the typeset drawing has no size".into()))?;
    // Images are drawn at `dpi`; the factor is already in the drawing.
    let bytes = miktexit_render::export(&rendered, options.format, options.dpi / 72.0)?;
    Ok(Picture { bytes, format: options.format, width_pt, height_pt, latex })
}

/// The LaTeX inside a picture made by miktexit (SVG, PNG or JPEG), or
/// `None` if the bytes carry none.
pub fn source(bytes: &[u8]) -> Option<String> {
    miktexit_render::source::extract(bytes)
}

/// The preamble a picture's formula was typeset with (the user's macros
/// and packages), if the picture carries one. Pass it as
/// [`TexOptions::preamble`] to typeset the formula again.
pub fn preamble(bytes: &[u8]) -> Option<String> {
    miktexit_render::source::extract_preamble(bytes)
}

/// True if pictures in this format can be opened again as equations.
pub fn keeps_source(format: Format) -> bool {
    miktexit_render::source::carries_source(format)
}
