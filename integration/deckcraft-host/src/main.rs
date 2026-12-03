//! Puts a miktexit equation on a DeckCraft slide, saves the deck, opens
//! it again, finds the equation, edits it and saves once more: the whole
//! life of an equation in a host, done the way a host would do it.
//!
//! Run with MiKTeX on PATH: `cargo run --release -- OUT_DIR`

use deckcraft_engine::Session;
use deckcraft_engine::cmd::base64_encode;
use miktexit_embed::{Format, MikTex, Picture, PictureOptions, picture, source};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Instant;

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

/// Font size of equations on a slide, in points.
const SLIDE_PT: f32 = 32.0;

fn typeset(latex: &str) -> Outcome<Picture> {
    // DeckCraft draws PNG pictures; it stores SVG but has no renderer for it.
    let options = PictureOptions { format: Format::Png, font_pt: SLIDE_PT, ..Default::default() };
    Ok(picture(&MikTex, latex, &options)?)
}

/// Inserts the equation centred on the 960 x 540 pt slide and returns the
/// new shape's id.
fn insert(session: &mut Session, made: &Picture) -> Outcome<Value> {
    let (w, h) = (f64::from(made.width_pt), f64::from(made.height_pt));
    let rect = [(960.0 - w) / 2.0, (540.0 - h) / 2.0, w, h];
    let answer = session.execute(
        "insert.picture",
        &json!({"name": "equation.png", "data": base64_encode(&made.bytes), "rect": rect}),
    )?;
    let id = answer["id"].clone();
    // The LaTeX as alt text: readable by people and screen readers, and a
    // second copy of the source besides the one inside the picture.
    session.execute("shape.altText", &json!({"ids": [id], "text": made.latex}))?;
    session.execute("shape.rename", &json!({"id": id, "name": "Equation"}))?;
    Ok(id)
}

/// The equations in the open deck: (shape id, LaTeX found in its picture).
fn equations(session: &mut Session) -> Outcome<Vec<(Value, String)>> {
    let mut found = Vec::new();
    let slide = session.execute("slide.inspect", &json!({"index": 0}))?;
    for shape in slide["shapes"].as_array().into_iter().flatten() {
        let detail = session.execute("shape.inspect", &json!({"id": shape["id"]}))?;
        let Some(media) = detail.pointer("/shape/kind/fill/media").and_then(Value::as_u64) else { continue };
        let doc = session.doc()?;
        let Some(item) = doc.doc.media.iter().find(|m| u64::from(m.id.0) == media) else { continue };
        if let Some(latex) = source(&item.data) {
            found.push((shape["id"].clone(), latex));
        }
    }
    Ok(found)
}

fn file(dir: &Path, name: &str) -> String {
    dir.join(name).to_string_lossy().into_owned()
}

fn main() -> Outcome<()> {
    let dir = std::env::args().nth(1).ok_or("usage: deckcraft-host OUT_DIR")?;
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir)?;
    let first = "\\int_{0}^{\\infty} e^{-x^{2}}\\,dx = \\frac{\\sqrt{\\pi}}{2}";
    let second = "\\begin{align*}\n\\nabla\\cdot\\mathbf{E} &= \\frac{\\rho}{\\varepsilon_0}\\\\\n\\nabla\\times\\mathbf{B} &= \\mu_0\\mathbf{J}\n\\end{align*}";

    // 1. A new deck with an equation on it, saved in both formats.
    let t = Instant::now();
    let made = typeset(first)?;
    println!("typeset: {} bytes PNG, {:.1} x {:.1} pt, {} ms", made.bytes.len(), made.width_pt, made.height_pt, t.elapsed().as_millis());
    let mut session = Session::with_new();
    let id = insert(&mut session, &made)?;
    println!("inserted as shape {id}");
    for name in ["deck.deckcraft", "deck.pptx"] {
        session.execute("file.export", &json!({"path": file(dir, name)}))?;
    }
    session.execute("file.export", &json!({"path": file(dir, "slide-first.png"), "slide": 0, "scale": 2.0}))?;

    // 2. Each saved file, opened afresh, still knows its equation.
    for name in ["deck.deckcraft", "deck.pptx"] {
        let mut reopened = Session::new();
        reopened.execute("file.open", &json!({"path": file(dir, name)}))?;
        let found = equations(&mut reopened)?;
        assert_eq!(found.len(), 1, "{name}: one equation expected");
        assert_eq!(found[0].1, made.latex, "{name}: LaTeX inside the picture");
        let alt = reopened.execute("shape.inspect", &json!({"id": found[0].0}))?;
        assert_eq!(alt.pointer("/shape/descr").and_then(Value::as_str), Some(made.latex.as_str()), "{name}: alt text");
        println!("{name}: equation found again, shape {}", found[0].0);

        // 3. "Edit equation": swap in a new picture, keep the place.
        let again = typeset(second)?;
        let id = found[0].0.clone();
        reopened.execute(
            "picture.change",
            &json!({"ids": [id], "name": "equation.png", "data": base64_encode(&again.bytes)}),
        )?;
        reopened.execute("shape.altText", &json!({"ids": [id], "text": again.latex}))?;
        // `picture.change` keeps the old box, which would stretch the new
        // equation: give it its own size, about the same centre.
        let old = reopened.execute("shape.inspect", &json!({"id": id}))?["box"].clone();
        let side = |key: &str| old[key].as_f64().unwrap_or(0.0);
        let (w, h) = (f64::from(again.width_pt), f64::from(again.height_pt));
        let (x, y) = (side("x") + (side("w") - w) / 2.0, side("y") + (side("h") - h) / 2.0);
        reopened.execute("shape.setBounds", &json!({"ids": [id], "x": x, "y": y, "w": w, "h": h}))?;
        let edited = format!("edited-{name}");
        reopened.execute("file.export", &json!({"path": file(dir, &edited)}))?;

        let mut check = Session::new();
        check.execute("file.open", &json!({"path": file(dir, &edited)}))?;
        let found = equations(&mut check)?;
        assert_eq!(found.len(), 1, "{edited}: one equation expected");
        assert_eq!(found[0].1, again.latex, "{edited}: the new LaTeX");
        println!("{edited}: holds the edited equation");
        if name == "deck.pptx" {
            check.execute("file.export", &json!({"path": file(dir, "slide-edited.png"), "slide": 0, "scale": 2.0}))?;
        }
    }
    println!("ok");
    Ok(())
}
