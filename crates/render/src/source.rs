//! Keeps the LaTeX source inside exported pictures, so a picture placed in
//! another program can be opened again as an equation.
//!
//! | Format | Where the source goes |
//! | --- | --- |
//! | SVG | a `<metadata id="miktexit-source">` element |
//! | PNG | an `iTXt` chunk with the keyword `miktexit-source` |
//! | JPEG | a comment segment starting `miktexit-source` |
//!
//! Other formats carry no source.

use crate::export::crc32;
use crate::Format;

const KEY: &str = "miktexit-source";

/// True if [`embed`] can store a source in this format.
pub fn carries_source(format: Format) -> bool {
    matches!(format, Format::Svg | Format::Png | Format::Jpeg)
}

/// Returns `bytes` with `latex` stored inside. Formats that cannot carry
/// it, and files that are not what `format` says, come back unchanged.
pub fn embed(bytes: Vec<u8>, format: Format, latex: &str) -> Vec<u8> {
    match format {
        Format::Svg => embed_svg(bytes, latex),
        Format::Png => embed_png(bytes, latex),
        Format::Jpeg => embed_jpeg(bytes, latex),
        _ => bytes,
    }
}

/// The LaTeX stored in a picture by [`embed`], whatever its format.
pub fn extract(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        extract_png(bytes)
    } else if bytes.starts_with(b"\xFF\xD8") {
        extract_jpeg(bytes)
    } else {
        extract_svg(std::str::from_utf8(bytes).ok()?)
    }
}

// ---- SVG ------------------------------------------------------------------

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn embed_svg(bytes: Vec<u8>, latex: &str) -> Vec<u8> {
    let Ok(svg) = std::str::from_utf8(&bytes) else { return bytes };
    let Some(start) = svg.find("<svg") else { return bytes };
    let Some(len) = svg[start..].find('>') else { return bytes };
    let at = start + len + 1;
    let element = format!("\n<metadata id=\"{KEY}\">{}</metadata>", escape(latex));
    format!("{}{element}{}", &svg[..at], &svg[at..]).into_bytes()
}

fn extract_svg(svg: &str) -> Option<String> {
    let open = format!("<metadata id=\"{KEY}\">");
    let from = svg.find(&open)? + open.len();
    let len = svg[from..].find("</metadata>")?;
    Some(unescape(&svg[from..from + len]))
}

// ---- PNG ------------------------------------------------------------------

/// Calls `visit` with the type, data and starting offset of each chunk.
fn png_chunks<'a>(png: &'a [u8], mut visit: impl FnMut(&'a [u8], &'a [u8], usize) -> bool) {
    let mut at = 8;
    while at + 12 <= png.len() {
        let len = u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]) as usize;
        let Some(end) = at.checked_add(12 + len).filter(|&e| e <= png.len()) else { return };
        if !visit(&png[at + 4..at + 8], &png[at + 8..at + 8 + len], at) {
            return;
        }
        at = end;
    }
}

fn embed_png(png: Vec<u8>, latex: &str) -> Vec<u8> {
    let mut iend = None;
    png_chunks(&png, |kind, _, at| {
        if kind == b"IEND" {
            iend = Some(at);
        }
        iend.is_none()
    });
    let Some(iend) = iend else { return png };
    // iTXt: keyword, 0, compression flag and method, language, 0,
    // translated keyword, 0, then UTF-8 text.
    let mut body = Vec::with_capacity(latex.len() + KEY.len() + 9);
    body.extend_from_slice(b"iTXt");
    body.extend_from_slice(KEY.as_bytes());
    body.extend_from_slice(&[0, 0, 0, 0, 0]);
    body.extend_from_slice(latex.as_bytes());
    let mut out = Vec::with_capacity(png.len() + body.len() + 8);
    out.extend_from_slice(&png[..iend]);
    out.extend_from_slice(&((body.len() - 4) as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
    out.extend_from_slice(&png[iend..]);
    out
}

fn extract_png(png: &[u8]) -> Option<String> {
    let mut found = None;
    png_chunks(png, |kind, data, _| {
        if kind == b"iTXt" && data.starts_with(KEY.as_bytes()) && data.get(KEY.len()) == Some(&0) {
            // Skip the two compression bytes, then the two empty strings.
            let rest = &data[KEY.len() + 3..];
            let mut parts = rest.splitn(3, |&b| b == 0);
            let text = parts.nth(2).unwrap_or(&[]);
            found = String::from_utf8(text.to_vec()).ok();
        }
        found.is_none()
    });
    found
}

// ---- JPEG -----------------------------------------------------------------

/// The longest source a single JPEG comment can hold.
const JPEG_LIMIT: usize = 65_533 - KEY.len() - 1;

fn embed_jpeg(jpeg: Vec<u8>, latex: &str) -> Vec<u8> {
    if !jpeg.starts_with(b"\xFF\xD8") || latex.len() > JPEG_LIMIT {
        return jpeg;
    }
    // After the start marker and the JFIF header, if there is one.
    let mut at = 2;
    if jpeg.len() > 6 && jpeg[2] == 0xFF && jpeg[3] == 0xE0 {
        at += 2 + u16::from_be_bytes([jpeg[4], jpeg[5]]) as usize;
    }
    if at > jpeg.len() {
        return jpeg;
    }
    let len = (2 + KEY.len() + 1 + latex.len()) as u16;
    let mut out = Vec::with_capacity(jpeg.len() + len as usize + 2);
    out.extend_from_slice(&jpeg[..at]);
    out.extend_from_slice(&[0xFF, 0xFE]);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(KEY.as_bytes());
    out.push(0);
    out.extend_from_slice(latex.as_bytes());
    out.extend_from_slice(&jpeg[at..]);
    out
}

fn extract_jpeg(jpeg: &[u8]) -> Option<String> {
    let mut at = 2;
    while at + 4 <= jpeg.len() && jpeg[at] == 0xFF {
        let marker = jpeg[at + 1];
        // Start of scan: the headers are over.
        if marker == 0xDA {
            return None;
        }
        let len = u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]) as usize;
        let data = jpeg.get(at + 4..at + 2 + len)?;
        if marker == 0xFE && data.starts_with(KEY.as_bytes()) && data.get(KEY.len()) == Some(&0) {
            return String::from_utf8(data[KEY.len() + 1..].to_vec()).ok();
        }
        at += 2 + len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATEX: &str = "\\[\n\\frac{a}{b}<c\\ \\&\\ \\text{déjà} > 0\n\\]";

    fn png() -> Vec<u8> {
        tiny_skia::Pixmap::new(3, 2).expect("size").encode_png().expect("png")
    }

    #[test]
    fn svg_keeps_its_source() {
        let svg = "<?xml version='1.0'?>\n<svg width='10pt' height='5pt'><g/></svg>".as_bytes().to_vec();
        let with = embed(svg.clone(), Format::Svg, LATEX);
        assert_eq!(extract(&with).as_deref(), Some(LATEX));
        assert_eq!(extract(&svg), None);
        // Still an SVG the renderer accepts, with the same size.
        let text = String::from_utf8(with).expect("utf-8");
        assert!(text.contains("<svg width='10pt' height='5pt'>\n<metadata"));
    }

    #[test]
    fn png_keeps_its_source_and_stays_valid() {
        let plain = png();
        let with = embed(plain.clone(), Format::Png, LATEX);
        assert_eq!(extract(&with).as_deref(), Some(LATEX));
        assert_eq!(extract(&plain), None);
        // The decoder still reads it, pixel for pixel.
        let decoded = tiny_skia::Pixmap::decode_png(&with).expect("valid png");
        assert_eq!((decoded.width(), decoded.height()), (3, 2));
        // Every chunk's checksum is right.
        let mut kinds = Vec::new();
        png_chunks(&with, |kind, data, at| {
            let crc = u32::from_be_bytes(with[at + 8 + data.len()..at + 12 + data.len()].try_into().expect("4"));
            assert_eq!(crc, crc32(&with[at + 4..at + 8 + data.len()]));
            kinds.push(kind.to_vec());
            true
        });
        assert_eq!(kinds.last().map(Vec::as_slice), Some(&b"IEND"[..]));
    }

    #[test]
    fn jpeg_keeps_its_source() {
        let image = image::RgbImage::from_pixel(4, 4, image::Rgb([255, 255, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Jpeg).expect("jpeg");
        let plain = bytes.into_inner();
        let with = embed(plain.clone(), Format::Jpeg, LATEX);
        assert_eq!(extract(&with).as_deref(), Some(LATEX));
        assert_eq!(extract(&plain), None);
        let decoded = image::load_from_memory(&with).expect("valid jpeg");
        assert_eq!((decoded.width(), decoded.height()), (4, 4));
    }

    #[test]
    fn other_formats_and_wrong_files_are_left_alone() {
        assert_eq!(embed(b"%PDF-1.7".to_vec(), Format::Pdf, LATEX), b"%PDF-1.7");
        assert_eq!(embed(b"not a png".to_vec(), Format::Png, LATEX), b"not a png");
        assert_eq!(embed(b"not a jpeg".to_vec(), Format::Jpeg, LATEX), b"not a jpeg");
        assert_eq!(extract(b""), None);
        assert_eq!(extract(b"\x89PNG\r\n\x1a\n\0\0"), None);
        assert_eq!(extract(b"\xFF\xD8\xFF"), None);
        assert!(carries_source(Format::Svg) && !carries_source(Format::Pdf));
    }
}
