# Using miktexit from another program

There are three ways in, from least to most coupling. All were exercised; the last against [DeckCraft](https://github.com/storytold/deckcraft), a presentation program in Rust.

| Way in | What the host needs | Good for |
| --- | --- | --- |
| Command line: `miktexit-cli` | to start a process | any language; scripts |
| Editing session: `miktexit --edit FILE` | to start a process and wait | "insert equation" and "edit equation" with the real editor |
| Library: `miktexit-embed` | to be written in Rust | typesetting without a process per equation boundary; own caching |

In every case TeX must be on PATH on the user's machine: MiKTeX on Windows, TeX Live or MiKTeX on Linux.

## What the host gets

- A picture cropped to the equation, in PDF, SVG, PNG, JPEG, TIFF, BMP or EPS.
- Its size in points, so it can be placed without decoding it.
- The LaTeX stored inside PDF, SVG, PNG and JPEG pictures. Any copy of the picture can be opened again as an equation; the host does not have to keep the source anywhere.
- The preamble the equation was typeset with (the user's macros and packages), stored in the same place when there is one. An editing session on the picture uses it, so a picture made on one machine can be edited on another where those macros are not set up.

## Command line

```powershell
miktexit-cli render "E=mc^2" --out eq.png --size 32 --json
```

prints

```json
{"file":"eq.png","format":"png","width_pt":126.10072,"height_pt":34.707993,"latex":"\\[E=mc^2\\]"}
```

```powershell
miktexit-cli source eq.png
```

prints `\[E=mc^2\]`. `--preamble FILE` on `render` typesets with a preamble of the host's choosing, `--color RRGGBB` and `--background RRGGBB` set the colours (black on transparent otherwise), and `miktexit-cli preamble eq.png` prints the one stored in a picture. Exit status: 0 done, 1 bad usage or file error, 2 LaTeX error (the log lines are on standard error), 4 nothing found. `miktexit-cli help` lists the rest.

## Editing session

```powershell
miktexit --edit eq.png --size 32
```

The window opens on the equation stored in `eq.png` (empty if the file is new or carries none), shows a **Done** button, and on Done writes the new picture to the same file.

| Exit status | Meaning |
| --- | --- |
| 0 | The file was written |
| 3 | The user closed the window; the file is untouched |
| 1 | The file's extension is not a format miktexit writes |

`--size` overrides the user's export size for this session only and leaves their preferences alone. The preamble is chosen in this order, also for this session only: `--preamble FILE` if given, else the one stored in the picture, else the user's own.

## Library

```rust
use miktexit_embed::{picture, source, app, Format, MikTex, PictureOptions};

let options = PictureOptions { format: Format::Png, font_pt: 32.0, ..Default::default() };
let made = picture(&MikTex, "E=mc^2", &options)?;      // made.bytes, made.width_pt, made.height_pt
let latex = source(&made.bytes);                        // Some("\\[E=mc^2\\]")
let outcome = app::edit(&app::locate(), "eq.png".as_ref(), Some(32.0))?;   // Saved or Cancelled
```

`picture` takes any `Typesetter`, so a host can wrap `MikTex` to cache, queue or run it off the UI thread. The crate links no window toolkit.

## The DeckCraft test

`integration/deckcraft-host` is a stand-in host of about 120 lines. It links DeckCraft's engine and `miktexit-embed`, and:

1. typesets an equation as PNG at 32 pt and inserts it on a slide at the size miktexit reports, with the LaTeX as alt text;
2. saves the deck as `.deckcraft` and as `.pptx`;
3. opens each file afresh, finds the equation by reading the LaTeX out of the stored picture;
4. replaces it with a different equation, saves, and checks the new file.

To run it, clone DeckCraft beside this repository as `deckcraft-src`, then:

```powershell
cargo run --release --manifest-path integration/deckcraft-host/Cargo.toml -- out
```

### Result

All four steps pass for both file formats. DeckCraft's own renderer draws the slide correctly.

| Measure | Value |
| --- | --- |
| Host code written | about 120 lines, none of it in DeckCraft |
| Changes needed in DeckCraft | none |
| Changes needed in miktexit | none after the API in this document existed |
| First build of the host (DeckCraft engine plus miktexit) | 2 min 6 s |
| Crates `miktexit-embed` adds to the host | 123 of 367 |
| One equation, LaTeX to PNG | about 0.7 s |

### What made it easy

- DeckCraft takes pictures as bytes through one command (`insert.picture`), with a rectangle in points. miktexit reports points.
- DeckCraft stores picture bytes untouched in both file formats, so the LaTeX inside the PNG survives a save and reopen, including through `.pptx`.
- Alt text gives a second, human-readable copy of the LaTeX.

### What a real integration still has to deal with

- **DeckCraft does not draw SVG.** It accepts and stores SVG pictures but has no renderer for them, so equations have to go in as PNG and are not vector on the slide. 300 dpi PNG is sharp when projected; it is not when a slide is enlarged for print.
- **Replacing a picture keeps the old box.** `picture.change` leaves the shape's size alone, which stretches an equation whose shape changed. The host must follow it with `shape.setBounds`, as the test does.
- **DeckCraft's rules keep MiKTeX outside its core.** Its engine must build for WebAssembly and be pure Rust, and its guidelines ask for dependencies from its own organisation and licences from an approved list. `miktexit-embed` starts processes, so it cannot be linked into the engine itself. The fit is the editing session started from DeckCraft's UI layer, or the command line driven through DeckCraft's automation interface; neither puts miktexit code inside DeckCraft.
- **A host outside DeckCraft's workspace must copy its dependency overrides** (two lines in the test's `Cargo.toml`), or the build fails on a patched PDF crate.
- **Version overlap.** The host ends up with two copies of tiny-skia (0.11 and 0.12), png and kurbo. Harmless, but it lengthens the build; moving miktexit to tiny-skia 0.12 and making PDF export an optional feature of `miktexit-embed` would trim it.
- **Clipboard paste into DeckCraft loses the LaTeX.** DeckCraft decodes a pasted image to pixels and re-encodes it, so only inserted files and bytes stay editable.

### Not tested

- DeckCraft's command-line and MCP routes. They run the same commands as the library route, but were not built and run here.
- The editing session started from inside DeckCraft's window: that needs a menu entry in DeckCraft, which is a change to their code.
- Other hosts (LibreOffice, OnlyOffice, PowerPoint).
