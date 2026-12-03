//! The host-facing API, with a stand-in typesetter (no MiKTeX needed) and
//! with the real one.

use miktexit_embed::{
    check, formula, keeps_source, picture, source, Error, Format, MikTex, PictureOptions, Rendered, Style, TexOptions,
};

/// Answers every formula with the same 40 x 12 pt drawing.
fn fake(latex: &str, options: &TexOptions) -> Result<Rendered, Error> {
    if latex.contains("\\broken") {
        return Err(Error::Latex("! Undefined control sequence.".into()));
    }
    Ok(Rendered {
        svg: "<svg version='1.1' xmlns='http://www.w3.org/2000/svg' width='40pt' height='12pt' viewBox='0 0 40 12'>\
              <rect width='40' height='12'/></svg>"
            .into(),
        dvi: Vec::new(),
        tex: String::new(),
        formula: latex.into(),
        preamble: options.preamble.clone(),
    })
}

#[test]
fn delimiters_are_added_only_when_missing() {
    assert_eq!(formula(" x^2 ", Style::Display), "\\[x^2\\]");
    assert_eq!(formula("x^2", Style::Inline), "$x^2$");
    for own in ["$x$", "\\[x\\]", "\\(x\\)", "\\begin{align*}a&=b\\end{align*}"] {
        assert_eq!(formula(own, Style::Inline), own);
    }
}

#[test]
fn a_picture_has_a_size_and_its_source() {
    for format in [Format::Svg, Format::Png, Format::Jpeg] {
        let options = PictureOptions { format, font_pt: 30.0, dpi: 144.0, ..Default::default() };
        let made = picture(&fake, "a+b", &options).expect("picture");
        // Three times LaTeX's 10 pt.
        assert_eq!((made.width_pt, made.height_pt), (120.0, 36.0), "{format:?}");
        assert_eq!(made.latex, "\\[a+b\\]");
        assert!(keeps_source(format));
        assert_eq!(source(&made.bytes).as_deref(), Some("\\[a+b\\]"), "{format:?}");
    }
    // Images are drawn at the asked resolution: 120 pt at 144 dpi.
    let png = picture(&fake, "a", &PictureOptions { format: Format::Png, font_pt: 30.0, dpi: 144.0, ..Default::default() })
        .expect("png");
    assert_eq!(&png.bytes[16..24], &[0, 0, 0, 240, 0, 0, 0, 72]);
    // PDF is made, but cannot be reopened.
    let pdf = picture(&fake, "a", &PictureOptions { format: Format::Pdf, ..Default::default() }).expect("pdf");
    assert!(pdf.bytes.starts_with(b"%PDF") && source(&pdf.bytes).is_none() && !keeps_source(Format::Pdf));
}

#[test]
fn errors_come_back_as_values() {
    let err = picture(&fake, "\\broken", &PictureOptions::default()).expect_err("fails");
    assert!(err.to_string().contains("Undefined control sequence"));
    assert!(check("\\frac{a}{b}").is_empty());
    assert!(!check("\\frac{a").is_empty());
    assert_eq!(source(b"just some bytes"), None);
}

#[test]
#[ignore = "needs MiKTeX"]
fn miktex_round_trip() {
    let latex = "\\begin{align*}\na&=b+c\\\\\n\\int_0^1 x\\,dx&=\\tfrac12\n\\end{align*}";
    for format in [Format::Svg, Format::Png] {
        let options = PictureOptions { format, font_pt: 24.0, ..Default::default() };
        let made = picture(&MikTex, latex, &options).expect("typeset");
        println!("{format:?}: {} bytes, {:.1} x {:.1} pt", made.bytes.len(), made.width_pt, made.height_pt);
        assert!(made.width_pt > 100.0 && made.width_pt < 400.0 && made.height_pt > 40.0);
        assert_eq!(source(&made.bytes).as_deref(), Some(latex));
    }
}
