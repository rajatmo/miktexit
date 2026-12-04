//! Access to an OpenType math font: glyph metrics, the MATH table constants,
//! stretchy glyph construction, and the Unicode math alphabets.

use std::process::Command;
use ttf_parser::{math, Face, GlyphId};

/// Math alphabets selected by `\mathbf`, `\mathbb` and friends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// Italic letters, upright digits and capitals Greek: the math default.
    Normal,
    Roman,
    Bold,
    Italic,
    BoldItalic,
    Sans,
    Typewriter,
    Blackboard,
    Calligraphic,
    Fraktur,
}

impl Variant {
    pub fn from_command(name: &str) -> Option<Variant> {
        Some(match name {
            "mathrm" | "rm" | "operatorname" | "operatorname*" | "mathup" => Variant::Roman,
            "mathbf" | "bf" => Variant::Bold,
            "mathit" | "it" => Variant::Italic,
            "mathnormal" => Variant::Normal,
            "boldsymbol" | "bm" => Variant::BoldItalic,
            "mathsf" | "sf" => Variant::Sans,
            "mathtt" | "tt" => Variant::Typewriter,
            "mathbb" => Variant::Blackboard,
            "mathcal" | "mathscr" | "cal" => Variant::Calligraphic,
            "mathfrak" => Variant::Fraktur,
            _ => return None,
        })
    }
}

fn offset(base: u32, ch: char, first: char) -> char {
    char::from_u32(base + (ch as u32 - first as u32)).unwrap_or(ch)
}

/// Maps a typed character to the code point of its math-alphabet glyph.
pub fn map_char(ch: char, variant: Variant) -> char {
    let upper = ch.is_ascii_uppercase();
    let lower = ch.is_ascii_lowercase();
    let digit = ch.is_ascii_digit();
    let greek_lower = ('α'..='ω').contains(&ch);
    match variant {
        Variant::Normal | Variant::Italic => match ch {
            'h' => 'ℎ',
            _ if upper => offset(0x1D434, ch, 'A'),
            _ if lower => offset(0x1D44E, ch, 'a'),
            _ if greek_lower && variant == Variant::Normal => offset(0x1D6FC, ch, 'α'),
            'ϵ' => '𝜖',
            'ϑ' => '𝜗',
            'ϰ' => '𝜘',
            'ϕ' => '𝜙',
            'ϱ' => '𝜚',
            'ϖ' => '𝜛',
            '∂' => '𝜕',
            _ => ch,
        },
        Variant::Roman => ch,
        Variant::Bold => match ch {
            _ if upper => offset(0x1D400, ch, 'A'),
            _ if lower => offset(0x1D41A, ch, 'a'),
            _ if digit => offset(0x1D7CE, ch, '0'),
            _ if greek_lower => offset(0x1D6C2, ch, 'α'),
            _ if ('Α'..='Ω').contains(&ch) => offset(0x1D6A8, ch, 'Α'),
            _ => ch,
        },
        Variant::BoldItalic => match ch {
            _ if upper => offset(0x1D468, ch, 'A'),
            _ if lower => offset(0x1D482, ch, 'a'),
            _ if digit => offset(0x1D7CE, ch, '0'),
            _ if greek_lower => offset(0x1D736, ch, 'α'),
            _ if ('Α'..='Ω').contains(&ch) => offset(0x1D71C, ch, 'Α'),
            _ => ch,
        },
        Variant::Sans => match ch {
            _ if upper => offset(0x1D5A0, ch, 'A'),
            _ if lower => offset(0x1D5BA, ch, 'a'),
            _ if digit => offset(0x1D7E2, ch, '0'),
            _ => ch,
        },
        Variant::Typewriter => match ch {
            _ if upper => offset(0x1D670, ch, 'A'),
            _ if lower => offset(0x1D68A, ch, 'a'),
            _ if digit => offset(0x1D7F6, ch, '0'),
            _ => ch,
        },
        Variant::Blackboard => match ch {
            'C' => 'ℂ',
            'H' => 'ℍ',
            'N' => 'ℕ',
            'P' => 'ℙ',
            'Q' => 'ℚ',
            'R' => 'ℝ',
            'Z' => 'ℤ',
            _ if upper => offset(0x1D538, ch, 'A'),
            _ if lower => offset(0x1D552, ch, 'a'),
            _ if digit => offset(0x1D7D8, ch, '0'),
            _ => ch,
        },
        Variant::Calligraphic => match ch {
            'B' => 'ℬ',
            'E' => 'ℰ',
            'F' => 'ℱ',
            'H' => 'ℋ',
            'I' => 'ℐ',
            'L' => 'ℒ',
            'M' => 'ℳ',
            'R' => 'ℛ',
            'e' => 'ℯ',
            'g' => 'ℊ',
            'o' => 'ℴ',
            _ if upper => offset(0x1D49C, ch, 'A'),
            _ if lower => offset(0x1D4B6, ch, 'a'),
            _ => ch,
        },
        Variant::Fraktur => match ch {
            'C' => 'ℭ',
            'H' => 'ℌ',
            'I' => 'ℑ',
            'R' => 'ℜ',
            'Z' => 'ℨ',
            _ if upper => offset(0x1D504, ch, 'A'),
            _ if lower => offset(0x1D51E, ch, 'a'),
            _ => ch,
        },
    }
}

/// Metrics of one glyph, in font design units.
#[derive(Debug, Clone, Copy, Default)]
pub struct GlyphMetrics {
    pub id: u16,
    pub advance: f32,
    /// Ink extent above the baseline.
    pub height: f32,
    /// Ink extent below the baseline (positive downwards).
    pub depth: f32,
    pub x_min: f32,
    pub x_max: f32,
    pub italic: f32,
}

/// One glyph of a stretched delimiter, positioned along the stretch axis.
#[derive(Debug, Clone, Copy)]
pub struct Piece {
    pub id: u16,
    /// Offset of the glyph's bounding-box start along the axis.
    pub offset: f32,
}

/// A glyph stretched to (at least) a requested size.
#[derive(Debug, Clone)]
pub struct Stretched {
    pub pieces: Vec<Piece>,
    /// Total extent along the stretch axis.
    pub extent: f32,
}

pub struct MathFont {
    face: Face<'static>,
    data: &'static [u8],
    pub upem: f32,
    /// Fonts asked for the characters the main font lacks, in order.
    fallbacks: Vec<Fallback>,
}

/// A second font. Its glyphs are numbered after those of the fonts before
/// it, so one number still names one glyph.
struct Fallback {
    face: Face<'static>,
    data: &'static [u8],
    /// The number its glyph 0 goes by.
    base: u16,
    /// Its design units in those of the main font.
    scale: f32,
}

/// The math fonts looked for in the TeX installation: the first one found
/// is the main font.
const MAIN_FONTS: [&str; 3] = ["latinmodern-math.otf", "STIXTwoMath-Regular.otf", "texgyrepagella-math.otf"];
/// Fonts with many more symbols, used for what the main font lacks. New
/// Computer Modern comes first because it matches Latin Modern.
const FALLBACK_FONTS: [&str; 2] = ["NewCMMath-Regular.otf", "STIXTwoMath-Regular.otf"];

impl MathFont {
    /// Parses a font. The data is kept for the life of the program.
    pub fn from_bytes(data: Vec<u8>) -> Result<MathFont, String> {
        let data: &'static [u8] = Box::leak(data.into_boxed_slice());
        let face = Face::parse(data, 0).map_err(|e| format!("cannot parse font: {e}"))?;
        if face.tables().math.and_then(|m| m.constants).is_none() {
            return Err("font has no OpenType MATH table".into());
        }
        let upem = face.units_per_em() as f32;
        Ok(MathFont { face, data, upem, fallbacks: Vec::new() })
    }

    /// Adds a font for the characters the fonts so far lack. Does nothing
    /// if it cannot be read or its glyphs cannot be numbered any more.
    pub fn add_fallback(&mut self, data: Vec<u8>) {
        let data: &'static [u8] = Box::leak(data.into_boxed_slice());
        let Ok(face) = Face::parse(data, 0) else { return };
        let used = self.fallbacks.last().map_or(self.face.number_of_glyphs(), |f| f.base + f.face.number_of_glyphs());
        if used.checked_add(face.number_of_glyphs()).is_none() {
            return;
        }
        let scale = self.upem / face.units_per_em() as f32;
        self.fallbacks.push(Fallback { face, data, base: used, scale });
    }

    /// Loads the math fonts from the TeX installation (MiKTeX or TeX Live).
    ///
    /// Asking TeX where the fonts are takes a noticeable fraction of a
    /// second, so the answer is remembered between runs.
    pub fn from_tex() -> Result<MathFont, String> {
        let cache = cache_dir().map(|dir| dir.join("math-fonts.txt"));
        if let Some(paths) = cache.as_ref().and_then(|c| std::fs::read_to_string(c).ok()) {
            if let Some(font) = Self::from_paths(paths.lines()) {
                return Ok(font);
            }
        }
        let mut cmd = Command::new("kpsewhich");
        cmd.args(MAIN_FONTS).args(FALLBACK_FONTS);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let Ok(out) = cmd.output() else {
            return Err(format!("`kpsewhich` was not found on PATH. miktexit needs {TEX}."));
        };
        // One line for each font that was found.
        let found = String::from_utf8_lossy(&out.stdout).to_string();
        let path_of = |name: &str| found.lines().map(str::trim).find(|l| l.replace('\\', "/").ends_with(&format!("/{name}")));
        let Some(main) = MAIN_FONTS.iter().find_map(|n| path_of(n)) else {
            return Err(format!("no OpenType math font found in the TeX installation. {FONT_HINT}"));
        };
        let mut paths = vec![main];
        paths.extend(FALLBACK_FONTS.iter().filter_map(|n| path_of(n)).filter(|p| *p != main));
        let font = Self::from_paths(paths.iter().copied()).ok_or_else(|| format!("{main}: cannot be read as a math font"))?;
        if let Some(c) = &cache {
            if let Some(dir) = c.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(c, paths.join("\n"));
        }
        Ok(font)
    }

    /// The main font from the first path, the rest as fallbacks.
    fn from_paths<'p>(mut paths: impl Iterator<Item = &'p str>) -> Option<MathFont> {
        let mut font = MathFont::from_bytes(std::fs::read(paths.next()?.trim()).ok()?).ok()?;
        for path in paths {
            if let Ok(data) = std::fs::read(path.trim()) {
                font.add_fallback(data);
            }
        }
        Some(font)
    }

    /// The raw font file, for sharing the font with a UI toolkit.
    pub fn data(&self) -> &'static [u8] {
        self.data
    }

    /// The files of the fallback fonts, in the order they are asked.
    pub fn fallback_data(&self) -> Vec<&'static [u8]> {
        self.fallbacks.iter().map(|f| f.data).collect()
    }

    pub fn face(&self) -> &Face<'static> {
        &self.face
    }

    /// The fallback font a glyph number belongs to, if it is not the main
    /// font's, with the glyph's number in that font.
    fn fallback(&self, id: u16) -> Option<(&Fallback, GlyphId)> {
        self.fallbacks.iter().rev().find(|f| id >= f.base).map(|f| (f, GlyphId(id - f.base)))
    }

    /// Feeds a glyph's outline to `builder`. Returns the factor from its
    /// coordinates to the main font's design units, or `None` if the glyph
    /// has no outline.
    pub fn outline(&self, id: u16, builder: &mut dyn ttf_parser::OutlineBuilder) -> Option<f32> {
        match self.fallback(id) {
            Some((f, gid)) => f.face.outline_glyph(gid, builder).map(|_| f.scale),
            None => self.face.outline_glyph(GlyphId(id), builder).map(|_| 1.0),
        }
    }

    fn math(&self) -> math::Table<'static> {
        self.face.tables().math.expect("checked at load")
    }

    pub fn constants(&self) -> math::Constants<'static> {
        self.math().constants.expect("checked at load")
    }

    pub fn glyph_id(&self, ch: char) -> Option<u16> {
        self.face
            .glyph_index(ch)
            .map(|g| g.0)
            .or_else(|| self.fallbacks.iter().find_map(|f| f.face.glyph_index(ch).map(|g| f.base + g.0)))
    }

    pub fn metrics(&self, id: u16) -> GlyphMetrics {
        if let Some((f, gid)) = self.fallback(id) {
            let advance = f.face.glyph_hor_advance(gid).unwrap_or(0) as f32 * f.scale;
            let (height, depth, x_min, x_max) = match f.face.glyph_bounding_box(gid) {
                Some(b) => (b.y_max as f32 * f.scale, -(b.y_min as f32) * f.scale, b.x_min as f32 * f.scale, b.x_max as f32 * f.scale),
                None => (0.0, 0.0, 0.0, advance),
            };
            return GlyphMetrics { id, advance, height, depth, x_min, x_max, italic: 0.0 };
        }
        let gid = GlyphId(id);
        let advance = self.face.glyph_hor_advance(gid).unwrap_or(0) as f32;
        let (height, depth, x_min, x_max) = match self.face.glyph_bounding_box(gid) {
            Some(b) => (b.y_max as f32, -(b.y_min as f32), b.x_min as f32, b.x_max as f32),
            None => (0.0, 0.0, 0.0, advance),
        };
        let italic = self
            .math()
            .glyph_info
            .and_then(|i| i.italic_corrections)
            .and_then(|t| t.get(gid))
            .map_or(0.0, |v| v.value as f32);
        GlyphMetrics { id, advance, height, depth, x_min, x_max, italic }
    }

    /// Horizontal position at which an accent attaches to this glyph.
    pub fn accent_attachment(&self, id: u16) -> Option<f32> {
        if self.fallback(id).is_some() {
            return None;
        }
        self.math()
            .glyph_info
            .and_then(|i| i.top_accent_attachments)
            .and_then(|t| t.get(GlyphId(id)))
            .map(|v| v.value as f32)
    }

    /// The font's display-size version of a large operator.
    pub fn display_operator(&self, id: u16) -> u16 {
        let min = self.constants().display_operator_min_height() as f32;
        let (math, base, gid) = match self.fallback(id) {
            Some((f, gid)) => (f.face.tables().math, f.base, gid),
            None => (Some(self.math()), 0, GlyphId(id)),
        };
        let Some(variants) = math.and_then(|m| m.variants) else { return id };
        let Some(con) = variants.vertical_constructions.get(gid) else { return id };
        let mut best = id;
        for v in con.variants {
            best = base + v.variant_glyph.0;
            let m = self.metrics(best);
            if m.height + m.depth >= min {
                break;
            }
        }
        best
    }

    /// Stretches a glyph to at least `target` design units, vertically or
    /// horizontally, using size variants first and then an assembly of parts.
    pub fn stretch(&self, id: u16, target: f32, vertical: bool) -> Stretched {
        let extent_of = |g: u16| {
            let m = self.metrics(g);
            if vertical {
                m.height + m.depth
            } else {
                m.x_max - m.x_min
            }
        };
        let single = |g: u16| Stretched { pieces: vec![Piece { id: g, offset: 0.0 }], extent: extent_of(g) };

        if self.fallback(id).is_some() {
            return single(id);
        }
        let Some(variants) = self.math().variants else { return single(id) };
        let table = if vertical { variants.vertical_constructions } else { variants.horizontal_constructions };
        let Some(con) = table.get(GlyphId(id)) else { return single(id) };

        if extent_of(id) >= target {
            return single(id);
        }
        let mut largest = id;
        for v in con.variants {
            largest = v.variant_glyph.0;
            if extent_of(largest) >= target {
                return single(largest);
            }
        }
        let Some(assembly) = con.assembly else { return single(largest) };

        let parts: Vec<math::GlyphPart> = assembly.parts.into_iter().collect();
        if parts.is_empty() {
            return single(largest);
        }
        let overlap = variants.min_connector_overlap as f32;
        // Repeat the extender parts until the assembly is long enough.
        let build = |repeats: usize| {
            let mut pieces = Vec::new();
            let mut pos = 0.0f32;
            for part in &parts {
                let n = if part.part_flags.extender() { repeats } else { 1 };
                for _ in 0..n {
                    let start = if pieces.is_empty() { 0.0 } else { pos - overlap };
                    pieces.push(Piece { id: part.glyph_id.0, offset: start });
                    pos = start + extent_of(part.glyph_id.0);
                }
            }
            Stretched { pieces, extent: pos }
        };
        let mut repeats = 0;
        let mut out = build(repeats);
        while out.extent < target && repeats < 200 {
            repeats += 1;
            out = build(repeats);
        }
        out
    }
}

/// The TeX distribution miktexit runs on here.
#[cfg(windows)]
const TEX: &str = "MiKTeX";
#[cfg(not(windows))]
const TEX: &str = "TeX Live (or MiKTeX)";

#[cfg(windows)]
const FONT_HINT: &str = "Install the `lm-math` package in MiKTeX.";
#[cfg(not(windows))]
const FONT_HINT: &str = "Install Latin Modern Math: the `lm-math` package of TeX Live, or `fonts-lmodern` on Debian and Ubuntu.";

/// Where things that can be worked out again are kept between runs.
fn cache_dir() -> Option<std::path::PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    if cfg!(windows) {
        var("LOCALAPPDATA").map(|d| d.join("miktexit"))
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|h| h.join(".cache"))).map(|d| d.join("miktexit"))
    }
}
