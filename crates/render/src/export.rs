//! Converts a typeset formula into the file formats miktexit can produce.
//!
//! Everything is derived from the cropped SVG, so every format has the same
//! bounding box. The exceptions are DVI and TeX, which are LaTeX's own
//! output and input.

use crate::{run, RenderError, Rendered, WorkDir};
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Pdf,
    Svg,
    Png,
    Jpeg,
    Tiff,
    Bmp,
    Eps,
    Dvi,
    Tex,
}

impl Format {
    /// Every format, in the order they are offered.
    pub const ALL: [Format; 9] = [
        Format::Pdf,
        Format::Svg,
        Format::Png,
        Format::Jpeg,
        Format::Tiff,
        Format::Bmp,
        Format::Eps,
        Format::Dvi,
        Format::Tex,
    ];

    pub fn extension(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Svg => "svg",
            Format::Png => "png",
            Format::Jpeg => "jpg",
            Format::Tiff => "tiff",
            Format::Bmp => "bmp",
            Format::Eps => "eps",
            Format::Dvi => "dvi",
            Format::Tex => "tex",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Pdf => "PDF",
            Format::Svg => "SVG",
            Format::Png => "PNG",
            Format::Jpeg => "JPEG",
            Format::Tiff => "TIFF",
            Format::Bmp => "BMP",
            Format::Eps => "EPS",
            Format::Dvi => "DVI",
            Format::Tex => "LaTeX document",
        }
    }

    /// A one-line description of what the format is good for.
    pub fn description(self) -> &'static str {
        match self {
            Format::Pdf => "vector; for LaTeX, Office and print",
            Format::Svg => "vector; for the web, Office and Inkscape",
            Format::Png => "image with transparent background",
            Format::Jpeg => "image on white",
            Format::Tiff => "image with transparent background",
            Format::Bmp => "image on white",
            Format::Eps => "vector; for older publishing tools",
            Format::Dvi => "LaTeX's own output, uncropped",
            Format::Tex => "the complete LaTeX source",
        }
    }

    /// True for vector formats.
    pub fn is_vector(self) -> bool {
        matches!(self, Format::Pdf | Format::Svg | Format::Eps | Format::Dvi)
    }

    pub fn from_extension(ext: &str) -> Option<Format> {
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        Some(match ext.as_str() {
            "pdf" => Format::Pdf,
            "svg" => Format::Svg,
            "png" => Format::Png,
            "jpg" | "jpeg" => Format::Jpeg,
            "tif" | "tiff" => Format::Tiff,
            "bmp" => Format::Bmp,
            "eps" => Format::Eps,
            "dvi" => Format::Dvi,
            "tex" => Format::Tex,
            _ => return None,
        })
    }
}

/// Draws an SVG into pixels at `scale` pixels per TeX point.
pub fn rasterize(svg: &str, scale: f32) -> Result<tiny_skia::Pixmap, RenderError> {
    let convert = |m: String| RenderError::Convert(m);
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).map_err(|e| convert(e.to_string()))?;
    // The tree is measured in CSS pixels, of which a point is 4/3.
    let scale = scale * 0.75;
    let size = tree.size();
    let w = (size.width() * scale).ceil().max(1.0) as u32;
    let h = (size.height() * scale).ceil().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or_else(|| convert("image too large".into()))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Ok(pixmap)
}

/// Straight (not premultiplied) RGBA pixels, optionally on a white background.
pub fn rgba(pixmap: &tiny_skia::Pixmap, on_white: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixmap.data().len());
    for px in pixmap.pixels() {
        if on_white {
            // Premultiplied colour plus what shows through of white.
            let rest = 255 - px.alpha() as u16;
            out.extend([
                (px.red() as u16 + rest).min(255) as u8,
                (px.green() as u16 + rest).min(255) as u8,
                (px.blue() as u16 + rest).min(255) as u8,
                255,
            ]);
        } else {
            let c = px.demultiply();
            out.extend([c.red(), c.green(), c.blue(), c.alpha()]);
        }
    }
    out
}

/// Produces the bytes of `rendered` in `format`. `scale` is pixels per TeX
/// point and only matters for image formats (4.0 is about 290 dpi).
///
/// SVG, PNG and JPEG output carries the formula's LaTeX (see
/// [`crate::source`]), so the picture can be opened again as an equation.
pub fn export(rendered: &Rendered, format: Format, scale: f32) -> Result<Vec<u8>, RenderError> {
    let bytes = export_plain(rendered, format, scale)?;
    Ok(if rendered.formula.is_empty() { bytes } else { crate::source::embed_with_preamble(bytes, format, &rendered.formula, &rendered.preamble) })
}

fn export_plain(rendered: &Rendered, format: Format, scale: f32) -> Result<Vec<u8>, RenderError> {
    let convert = |m: String| RenderError::Convert(m);
    match format {
        Format::Svg => Ok(rendered.svg.clone().into_bytes()),
        Format::Dvi => Ok(rendered.dvi.clone()),
        Format::Tex => Ok(rendered.tex.clone().into_bytes()),
        Format::Pdf => {
            let tree = resvg::usvg::Tree::from_str(&rendered.svg, &resvg::usvg::Options::default())
                .map_err(|e| convert(e.to_string()))?;
            // The SVG library works in CSS pixels (96 per inch); a PDF page
            // is measured in points (72 per inch).
            svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), svg2pdf::PageOptions { dpi: 96.0 })
                .map_err(|e| convert(format!("{e:?}")))
        }
        Format::Eps => {
            // Same crop as the PDF: convert it with MiKTeX's pdftops.
            let pdf = export_plain(rendered, Format::Pdf, scale)?;
            let dir = WorkDir::new()?;
            fs::write(dir.path.join("eq.pdf"), pdf)?;
            let mut cmd = Command::new("pdftops");
            cmd.current_dir(&dir.path).args(["-eps", "eq.pdf", "eq.eps"]);
            let out = run(&mut cmd)
                .map_err(|_| RenderError::Tool(format!("`pdftops` was not found on PATH. {PDFTOPS_HINT}")))?;
            if !out.status.success() {
                return Err(convert(String::from_utf8_lossy(&out.stderr).into_owned()));
            }
            Ok(fs::read(dir.path.join("eq.eps"))?)
        }
        Format::Png => {
            let png = rasterize(&rendered.svg, scale)?.encode_png().map_err(|e| convert(e.to_string()))?;
            Ok(png_with_density(png, scale))
        }
        Format::Jpeg | Format::Tiff | Format::Bmp => {
            let pixmap = rasterize(&rendered.svg, scale)?;
            let (w, h) = (pixmap.width(), pixmap.height());
            let keep_alpha = format == Format::Tiff;
            let pixels = rgba(&pixmap, !keep_alpha);
            let image = image::RgbaImage::from_raw(w, h, pixels).ok_or_else(|| convert("bad image size".into()))?;
            let mut bytes = std::io::Cursor::new(Vec::new());
            let result = match format {
                Format::Jpeg => image::DynamicImage::ImageRgba8(image)
                    .to_rgb8()
                    .write_to(&mut bytes, image::ImageFormat::Jpeg),
                Format::Bmp => image::DynamicImage::ImageRgba8(image)
                    .to_rgb8()
                    .write_to(&mut bytes, image::ImageFormat::Bmp),
                _ => image.write_to(&mut bytes, image::ImageFormat::Tiff),
            };
            result.map_err(|e| convert(e.to_string()))?;
            let mut bytes = bytes.into_inner();
            // Record the resolution so the image has the same physical size
            // as the vector formats when placed in a document.
            let per_metre = (scale * 72.0 / 0.0254).round() as u32;
            let per_inch = (scale * 72.0).round().min(65535.0) as u16;
            match format {
                Format::Bmp if bytes.len() > 46 => {
                    bytes[38..42].copy_from_slice(&per_metre.to_le_bytes());
                    bytes[42..46].copy_from_slice(&per_metre.to_le_bytes());
                }
                Format::Jpeg if bytes.len() > 18 && &bytes[6..11] == b"JFIF\0" => {
                    bytes[13] = 1; // dots per inch
                    bytes[14..16].copy_from_slice(&per_inch.to_be_bytes());
                    bytes[16..18].copy_from_slice(&per_inch.to_be_bytes());
                }
                _ => {}
            }
            Ok(bytes)
        }
    }
}

/// Adds a `pHYs` chunk to a PNG so programs know its physical size.
/// `scale` is pixels per TeX point.
fn png_with_density(png: Vec<u8>, scale: f32) -> Vec<u8> {
    // The chunk goes right after IHDR, which always ends at byte 33.
    const IHDR_END: usize = 33;
    if png.len() < IHDR_END {
        return png;
    }
    let per_metre = (scale * 72.0 / 0.0254).round() as u32;
    let mut chunk = Vec::with_capacity(21);
    chunk.extend_from_slice(&9u32.to_be_bytes());
    chunk.extend_from_slice(b"pHYs");
    chunk.extend_from_slice(&per_metre.to_be_bytes());
    chunk.extend_from_slice(&per_metre.to_be_bytes());
    chunk.push(1); // unit: metre
    let crc = crc32(&chunk[4..]);
    chunk.extend_from_slice(&crc.to_be_bytes());
    let mut out = Vec::with_capacity(png.len() + chunk.len());
    out.extend_from_slice(&png[..IHDR_END]);
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&png[IHDR_END..]);
    out
}

pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Multiplies the size of an SVG (its `width` and `height`) by `factor`,
/// leaving the drawing itself untouched.
pub fn scale_svg(svg: &str, factor: f32) -> String {
    let Some(start) = svg.find("<svg") else { return svg.to_string() };
    let Some(len) = svg[start..].find('>') else { return svg.to_string() };
    let tag = &svg[start..start + len];
    let mut new_tag = tag.to_string();
    for name in ["width", "height"] {
        for quote in ['\'', '"'] {
            let key = format!(" {name}={quote}");
            let Some(at) = new_tag.find(&key) else { continue };
            let from = at + key.len();
            let Some(end) = new_tag[from..].find(quote) else { continue };
            let value = &new_tag[from..from + end];
            let digits = value.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
            let unit = &value[digits.len()..];
            if let Ok(n) = digits.parse::<f32>() {
                let scaled = format!("{}{unit}", n * factor);
                new_tag.replace_range(from..from + end, &scaled);
            }
            break;
        }
    }
    format!("{}{}{}", &svg[..start], new_tag, &svg[start + len..])
}

/// Puts a filled rectangle behind an SVG's drawing, covering its whole
/// area. An SVG without a `viewBox` comes back unchanged.
pub fn with_background(svg: &str, [r, g, b]: [u8; 3]) -> String {
    let Some(start) = svg.find("<svg") else { return svg.to_string() };
    let Some(len) = svg[start..].find('>') else { return svg.to_string() };
    let tag = &svg[start..start + len];
    let view = ['\'', '"'].into_iter().find_map(|quote| {
        let from = tag.find(&format!("viewBox={quote}"))? + "viewBox=".len() + 1;
        let to = tag[from..].find(quote)?;
        let n: Vec<f32> = tag[from..from + to].split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
        (n.len() == 4).then(|| (n[0], n[1], n[2], n[3]))
    });
    let Some((x, y, w, h)) = view else { return svg.to_string() };
    let at = start + len + 1;
    let rect = format!("\n<rect x='{x}' y='{y}' width='{w}' height='{h}' fill='#{r:02x}{g:02x}{b:02x}'/>");
    format!("{}{rect}{}", &svg[..at], &svg[at..])
}

impl Rendered {
    /// The same formula at `factor` times the size. Vector output is
    /// enlarged; DVI and TeX are LaTeX's own files and stay as they are.
    pub fn scaled(&self, factor: f32) -> Rendered {
        Rendered {
            svg: scale_svg(&self.svg, factor),
            dvi: self.dvi.clone(),
            tex: self.tex.clone(),
            formula: self.formula.clone(),
            preamble: self.preamble.clone(),
        }
    }

    /// Width and height of the drawing in points (1/72 inch), read from
    /// the SVG. TeX's own points are converted.
    pub fn size_pt(&self) -> Option<(f32, f32)> {
        Some((svg_length(&self.svg, "width")?, svg_length(&self.svg, "height")?))
    }
}

/// A length attribute of the root `<svg>` element, in points.
fn svg_length(svg: &str, name: &str) -> Option<f32> {
    let start = svg.find("<svg")?;
    let tag = &svg[start..start + svg[start..].find('>')?];
    for quote in ['\'', '"'] {
        let key = format!(" {name}={quote}");
        let Some(at) = tag.find(&key) else { continue };
        let value = &tag[at + key.len()..];
        let value = &value[..value.find(quote)?];
        let digits = value.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
        let n: f32 = digits.parse().ok()?;
        // dvisvgm writes "pt" and means the 72-per-inch point.
        return Some(match &value[digits.len()..] {
            "" | "px" => n * 0.75,
            "in" => n * 72.0,
            "mm" => n * 72.0 / 25.4,
            "cm" => n * 72.0 / 2.54,
            _ => n,
        });
    }
    None
}
#[cfg(windows)]
const PDFTOPS_HINT: &str = "It ships with MiKTeX.";
#[cfg(not(windows))]
const PDFTOPS_HINT: &str = "It is part of Poppler; on Debian and Ubuntu install the `poppler-utils` package.";
