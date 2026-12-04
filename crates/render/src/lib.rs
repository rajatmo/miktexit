//! miktexit-render: typesets formulas with MiKTeX.
//!
//! The pipeline is `latex` (DVI) followed by `dvisvgm`, which crops each page
//! to its ink. Glyphs are converted to outlines so the SVG does not depend
//! on installed fonts.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

/// Packages loaded for every formula. Order matters: amsmath first.
pub const DEFAULT_PACKAGES: &[&str] =
    &["amsmath", "amssymb", "mathtools", "mathrsfs", "cancel", "xcolor", "bm"];

#[derive(Debug)]
pub enum RenderError {
    /// A required program is missing or is not MiKTeX's.
    Tool(String),
    /// LaTeX reported errors; holds the relevant lines of the log.
    Latex(String),
    /// Converting the DVI failed.
    Convert(String),
    Io(std::io::Error),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::Tool(m) => write!(f, "{m}"),
            RenderError::Latex(m) => write!(f, "LaTeX error:\n{m}"),
            RenderError::Convert(m) => write!(f, "conversion failed:\n{m}"),
            RenderError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RenderError {}

impl From<std::io::Error> for RenderError {
    fn from(e: std::io::Error) -> Self {
        RenderError::Io(e)
    }
}

pub mod export;
pub mod source;
pub mod typesetter;
pub use export::{export, rasterize, scale_svg, with_background, Format};
pub use typesetter::{MikTex, Typesetter};

/// One typeset formula.
#[derive(Debug, Clone)]
pub struct Rendered {
    /// Cropped to the ink, glyphs as outlines.
    pub svg: String,
    /// The DVI file LaTeX produced (for the whole run).
    pub dvi: Vec<u8>,
    /// The complete LaTeX document that was typeset.
    pub tex: String,
    /// The formula itself, with its math delimiters, as it was given.
    pub formula: String,
    /// The extra preamble it was typeset with (the user's macros).
    pub preamble: String,
}

/// Settings for a render run.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub packages: Vec<String>,
    /// Extra preamble lines (user macros and the like).
    pub preamble: String,
    /// Margin around the ink, in TeX points.
    pub margin_pt: f32,
    /// Stop at the first LaTeX error instead of producing partial output.
    pub strict: bool,
    /// Colour of the formula as red, green, blue; black when `None`. Needs
    /// the `xcolor` package, which is among the defaults.
    pub color: Option<[u8; 3]>,
    /// Colour behind the formula; transparent when `None`.
    pub background: Option<[u8; 3]>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            packages: DEFAULT_PACKAGES.iter().map(|s| s.to_string()).collect(),
            preamble: String::new(),
            margin_pt: 1.0,
            strict: true,
            color: None,
            background: None,
        }
    }
}

/// Packages of rarer symbols, loaded only for a formula that uses one of
/// them, as LyX does. In this order, and with these options, they load
/// beside amsmath and each other.
const SYMBOL_PACKAGES: &[(&str, &str)] = &[
    ("stmaryrd", "\\usepackage{stmaryrd}"),
    ("wasysym", "\\usepackage[nointegrals]{wasysym}"),
    ("esint", "\\usepackage{esint}"),
    ("mathdots", "\\usepackage{mathdots}"),
    ("gensymb", "\\usepackage{gensymb}"),
    // Not a package: LyX's name for a circumflex in math, which LyX also
    // defines in the documents it writes.
    ("mathcircumflex", "\\providecommand{\\mathcircumflex}{\\mbox{\\^{}}}"),
];

/// The lines loading the symbol packages these formulas need and neither
/// the options nor the preamble load already.
fn symbol_packages(formulas: &[String], opts: &Options) -> Vec<&'static str> {
    let mut needed = std::collections::HashSet::new();
    for formula in formulas {
        // Every control word: a backslash and the letters after it.
        for word in formula.split('\\').skip(1) {
            let name: String = word.chars().take_while(char::is_ascii_alphabetic).collect();
            if let Some(package) = miktexit_core::symbols::lookup(&name).and_then(|s| s.package) {
                needed.insert(package);
            }
        }
    }
    SYMBOL_PACKAGES
        .iter()
        .filter(|(name, _)| {
            needed.contains(name)
                && !opts.packages.iter().any(|p| p == name)
                && !opts.preamble.contains(&format!("{{{name}}}"))
        })
        .map(|(_, line)| *line)
        .collect()
}

/// Builds the LaTeX document: one page per formula. Each formula must carry
/// its own math delimiters (`\[...\]`, `$...$` or an environment).
pub fn document(formulas: &[String], opts: &Options) -> String {
    let mut doc = String::from("\\documentclass{article}\n");
    for p in &opts.packages {
        doc.push_str(&format!("\\usepackage{{{p}}}\n"));
    }
    for line in symbol_packages(formulas, opts) {
        doc.push_str(line);
        doc.push('\n');
    }
    doc.push_str("\\pagestyle{empty}\n\\setlength{\\parindent}{0pt}\n");
    doc.push_str(&opts.preamble);
    doc.push_str("\n\\begin{document}\n");
    if let Some([r, g, b]) = opts.color {
        doc.push_str(&format!("\\color[RGB]{{{r},{g},{b}}}\n"));
    }
    for (i, f) in formulas.iter().enumerate() {
        if i > 0 {
            doc.push_str("\\newpage\n");
        }
        // \mbox{} keeps a page from being dropped if the formula fails.
        doc.push_str(&format!("\\mbox{{}}{f}\n"));
    }
    doc.push_str("\\end{document}\n");
    doc
}

/// The TeX distribution miktexit runs on here.
#[cfg(windows)]
pub const TEX: &str = "MiKTeX";
#[cfg(not(windows))]
pub const TEX: &str = "TeX Live (or MiKTeX)";

#[cfg(windows)]
const DVISVGM_HINT: &str = "It ships with MiKTeX.";
#[cfg(not(windows))]
const DVISVGM_HINT: &str = "It is part of TeX Live; on Debian and Ubuntu install the `dvisvgm` package.";

/// Checks that `latex` on PATH belongs to a supported TeX distribution
/// and returns its banner.
pub fn tex_version() -> Result<String, RenderError> {
    let out = run(Command::new("latex").arg("--version"))
        .map_err(|_| RenderError::Tool(format!("`latex` was not found on PATH. miktexit needs {TEX}.")))?;
    let banner = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").to_string();
    // On Windows only MiKTeX is supported; elsewhere TeX Live is as good.
    if banner.contains("MiKTeX") || (!cfg!(windows) && banner.contains("TeX Live")) {
        Ok(banner)
    } else {
        Err(RenderError::Tool(format!("`latex` on PATH is not from {TEX} (found: {banner})")))
    }
}

/// Typesets one formula and returns its cropped SVG.
pub fn render(formula: &str, opts: &Options) -> Result<Rendered, RenderError> {
    let mut all = render_many(&[formula.to_string()], opts)?;
    all.pop().flatten().ok_or_else(|| RenderError::Convert("no output page".into()))
}

/// Typesets several formulas in a single LaTeX run. The result has one entry
/// per formula; an entry is `None` if that page produced no ink.
pub fn render_many(formulas: &[String], opts: &Options) -> Result<Vec<Option<Rendered>>, RenderError> {
    let dir = WorkDir::new()?;
    let tex = document(formulas, opts);
    fs::write(dir.path.join("eq.tex"), &tex)?;

    let mut latex = Command::new("latex");
    latex.current_dir(&dir.path).args(["-interaction=nonstopmode", "-no-shell-escape"]);
    if opts.strict {
        latex.arg("-halt-on-error");
    }
    latex.arg("eq.tex");
    let out = run(&mut latex)
        .map_err(|_| RenderError::Tool(format!("`latex` was not found on PATH. miktexit needs {TEX}.")))?;

    let log = fs::read_to_string(dir.path.join("eq.log"))
        .unwrap_or_else(|_| String::from_utf8_lossy(&out.stdout).into_owned());
    let dvi = dir.path.join("eq.dvi");
    if (opts.strict && !out.status.success()) || !dvi.exists() {
        return Err(RenderError::Latex(log_errors(&log)));
    }

    let mut dvisvgm = Command::new("dvisvgm");
    dvisvgm.current_dir(&dir.path).args([
        "--no-fonts",
        "--exact-bbox",
        &format!("--bbox={}pt", opts.margin_pt),
        "--page=1-",
        "--output=page-%p.svg",
        "eq.dvi",
    ]);
    let out = run(&mut dvisvgm)
        .map_err(|_| RenderError::Tool(format!("`dvisvgm` was not found on PATH. {DVISVGM_HINT}")))?;
    if !out.status.success() {
        return Err(RenderError::Convert(String::from_utf8_lossy(&out.stderr).into_owned()));
    }

    let dvi_bytes = fs::read(&dvi)?;
    // dvisvgm zero-pads the page number to the width of the page count.
    let mut pages: Vec<Option<Rendered>> = vec![None; formulas.len()];
    for entry in fs::read_dir(&dir.path)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let Some(num) = name.strip_prefix("page-").and_then(|n| n.strip_suffix(".svg")) else { continue };
        if let Ok(n) = num.parse::<usize>() {
            if (1..=pages.len()).contains(&n) {
                pages[n - 1] = Some(Rendered {
                    svg: match opts.background {
                        Some(colour) => export::with_background(&fs::read_to_string(&path)?, colour),
                        None => fs::read_to_string(&path)?,
                    },
                    dvi: dvi_bytes.clone(),
                    tex: tex.clone(),
                    formula: formulas[n - 1].clone(),
                    preamble: opts.preamble.clone(),
                });
            }
        }
    }
    Ok(pages)
}

/// Extracts the error messages (lines starting with `!`) and their context
/// from a LaTeX log.
pub fn log_errors(log: &str) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].starts_with('!') {
            out.push(lines[i].to_string());
            // The `l.<n> ...` line shows where it happened.
            for l in lines.iter().skip(i + 1).take(8) {
                if l.starts_with("l.") {
                    out.push(l.to_string());
                    break;
                }
            }
        }
        i += 1;
    }
    if out.is_empty() {
        lines.iter().rev().take(15).rev().map(|s| s.to_string()).collect::<Vec<_>>().join("\n")
    } else {
        out.join("\n")
    }
}

pub(crate) fn run(cmd: &mut Command) -> std::io::Result<Output> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashes up from a GUI app.
        cmd.creation_flags(0x0800_0000);
    }
    cmd.output()
}

/// A private temporary directory, removed when dropped.
pub(crate) struct WorkDir {
    pub(crate) path: PathBuf,
}

impl WorkDir {
    pub(crate) fn new() -> std::io::Result<Self> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("miktexit-{}-{n}", std::process::id()));
        fs::create_dir_all(&path)?;
        Ok(WorkDir { path })
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Writes an SVG to `path`.
pub fn save_svg(rendered: &Rendered, path: &Path) -> std::io::Result<()> {
    fs::write(path, &rendered.svg)
}
