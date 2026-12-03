//! Exports one formula in every format and checks each file is what it
//! claims to be. Needs MiKTeX:
//! `cargo test -p miktexit-render -- --ignored --nocapture`

use miktexit_render::{export, render, Format, Options};

#[test]
#[ignore = "needs MiKTeX"]
fn every_format_exports() {
    let rendered = render("\\[\\int_{0}^{\\infty}e^{-x^{2}}\\,dx=\\frac{\\sqrt{\\pi}}{2}\\]", &Options::default())
        .expect("typeset");
    for format in Format::ALL {
        let bytes = export(&rendered, format, 4.0).unwrap_or_else(|e| panic!("{}: {e}", format.label()));
        let starts = |magic: &[u8]| bytes.starts_with(magic);
        let ok = match format {
            Format::Pdf => starts(b"%PDF"),
            Format::Svg => starts(b"<?xml") || starts(b"<svg"),
            Format::Png => starts(b"\x89PNG"),
            Format::Jpeg => starts(b"\xFF\xD8"),
            Format::Tiff => starts(b"II*\0") || starts(b"MM\0*"),
            Format::Bmp => starts(b"BM"),
            Format::Eps => starts(b"%!PS"),
            Format::Dvi => starts(b"\xF7"),
            Format::Tex => starts(b"\\documentclass"),
        };
        println!("{:<15} {:>8} bytes", format.label(), bytes.len());
        assert!(ok, "{} output does not look like {}", format.label(), format.extension());
        assert!(bytes.len() > 100, "{} output is suspiciously small", format.label());
        assert_eq!(Format::from_extension(format.extension()), Some(format));
    }
}

/// The PDF page is cropped to the formula, not a whole sheet of paper.
#[test]
#[ignore = "needs MiKTeX"]
fn pdf_is_cropped_to_the_formula() {
    let rendered = render("\\[E=mc^{2}\\]", &Options::default()).expect("typeset");
    let pdf = export(&rendered, Format::Pdf, 4.0).expect("pdf");
    let text = String::from_utf8_lossy(&pdf);
    let start = text.find("/MediaBox").expect("MediaBox") + "/MediaBox".len();
    let inner = &text[start..];
    let open = inner.find('[').expect("[");
    let close = inner.find(']').expect("]");
    let nums: Vec<f32> = inner[open + 1..close].split_whitespace().filter_map(|n| n.parse().ok()).collect();
    assert_eq!(nums.len(), 4, "MediaBox: {}", &inner[open..=close]);
    let (w, h) = (nums[2] - nums[0], nums[3] - nums[1]);
    println!("PDF page: {w} x {h} pt");
    assert!(w > 30.0 && w < 50.0 && h > 5.0 && h < 16.0, "page is {w} x {h} pt");
}

/// Scaling for slides: vector formats grow, and images record a resolution
/// that gives them the same physical size.
#[test]
#[ignore = "needs MiKTeX"]
fn scaled_output_has_the_requested_size() {
    use miktexit_render::scale_svg;
    let rendered = render("\\[E=mc^{2}\\]", &Options::default()).expect("typeset");
    let size = |svg: &str| -> (f32, f32) {
        let attr = |name: &str| {
            let key = format!("{name}='");
            let from = svg.find(&key).expect("attribute") + key.len();
            let to = svg[from..].find("pt'").expect("pt") + from;
            svg[from..to].parse::<f32>().expect("number")
        };
        (attr("width"), attr("height"))
    };
    let (w, h) = size(&rendered.svg);
    let big = rendered.scaled(3.6);
    let (bw, bh) = size(&big.svg);
    assert!((bw / w - 3.6).abs() < 0.001 && (bh / h - 3.6).abs() < 0.001, "{w}x{h} -> {bw}x{bh}");
    // The drawing is unchanged: only the size attributes differ.
    assert!(!scale_svg(&big.svg, 1.0 / 3.6).is_empty());
    assert!(big.svg.contains("viewBox"));

    // PDF page follows the scaled SVG.
    let pdf = String::from_utf8_lossy(&export(&big, Format::Pdf, 4.0).expect("pdf")).into_owned();
    let from = pdf.find("/MediaBox").expect("MediaBox");
    let inner = &pdf[from..];
    let nums: Vec<f32> = inner[inner.find('[').unwrap() + 1..inner.find(']').unwrap()]
        .split_whitespace()
        .filter_map(|n| n.parse().ok())
        .collect();
    assert!((nums[2] - nums[0] - bw).abs() < 1.5, "PDF width {} vs SVG {bw}", nums[2] - nums[0]);

    // PNG carries its resolution (300 dpi = 11811 pixels per metre).
    let scale = 300.0 / 72.0;
    let png = export(&big, Format::Png, scale).expect("png");
    let at = png.windows(4).position(|w| w == b"pHYs").expect("pHYs chunk");
    let ppm = u32::from_be_bytes([png[at + 4], png[at + 5], png[at + 6], png[at + 7]]);
    assert_eq!(ppm, 11811);
    let px_w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]) as f32;
    let physical_pt = px_w / scale;
    assert!((physical_pt - bw).abs() < 1.0, "PNG is {physical_pt}pt wide, SVG {bw}pt");
    let bmp = export(&big, Format::Bmp, scale).expect("bmp");
    assert_eq!(u32::from_le_bytes([bmp[38], bmp[39], bmp[40], bmp[41]]), 11811);
    let jpg = export(&big, Format::Jpeg, scale).expect("jpeg");
    assert_eq!((jpg[13], u16::from_be_bytes([jpg[14], jpg[15]])), (1, 300));
}

/// A PDF carries its LaTeX and is still a PDF other programs read: the
/// EPS is made from it by `pdftops`, which checks the file's structure.
#[test]
#[ignore = "needs MiKTeX"]
fn a_pdf_keeps_its_source_and_stays_readable() {
    let latex = "\\[E=mc^{2}\\]";
    let options = Options { preamble: "\\newcommand{\\R}{\\mathbb{R}}".into(), ..Options::default() };
    let rendered = render(latex, &options).expect("typeset");
    let pdf = export(&rendered, Format::Pdf, 4.0).expect("pdf");
    assert_eq!(miktexit_render::source::extract(&pdf).as_deref(), Some(latex));
    assert_eq!(miktexit_render::source::extract_preamble(&pdf).as_deref(), Some(options.preamble.as_str()));

    let dir = std::env::temp_dir().join(format!("miktexit-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("eq.pdf"), &pdf).expect("write");
    let out = std::process::Command::new("pdftops")
        .current_dir(&dir)
        .args(["-eps", "eq.pdf", "eq.eps"])
        .output()
        .expect("pdftops runs");
    let complaints = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success() && complaints.trim().is_empty(), "pdftops: {complaints}");
    assert!(std::fs::read(dir.join("eq.eps")).expect("eps").starts_with(b"%!PS"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The formula's colour comes from LaTeX; the background is a rectangle
/// behind the drawing, so every format has it.
#[test]
#[ignore = "needs MiKTeX"]
fn colour_and_background_reach_the_output() {
    let plain = render("\\[x\\]", &Options::default()).expect("typeset");
    let options = Options { color: Some([200, 30, 30]), background: Some([16, 32, 64]), ..Options::default() };
    let coloured = render("\\[x\\]", &options).expect("typeset");
    assert!(coloured.svg.contains("fill='#102040'"), "{}", coloured.svg);
    assert!(coloured.svg.to_lowercase().contains("#c81e1e"), "{}", coloured.svg);
    assert!(!plain.svg.contains("<rect"));
    // Same size with or without: the background fills the crop, it does
    // not enlarge it.
    assert_eq!(plain.size_pt(), coloured.size_pt());

    // An image is opaque and its corner has the background colour.
    let png = export(&coloured, Format::Png, 4.0).expect("png");
    let image = miktexit_render::rasterize(&coloured.svg, 4.0).expect("pixels");
    let corner = image.pixel(0, 0).expect("corner");
    assert_eq!((corner.red(), corner.green(), corner.blue(), corner.alpha()), (16, 32, 64, 255));
    assert!(png.starts_with(b"\x89PNG"));
    // The source survives.
    assert_eq!(miktexit_render::source::extract(&png).as_deref(), Some("\\[x\\]"));
}
