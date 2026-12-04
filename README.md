# miktexit

A LaTeXiT-style equation editor for Windows and Linux, written in Rust on top of MiKTeX (Windows) or TeX Live (Linux).

Build an equation in a WYSIWYG editor or type its LaTeX, and get it typeset by your real TeX installation. The editor and the LaTeX source beneath it always show the same equation.

![Typing the quadratic formula: the editor, its LaTeX and the typeset result side by side](docs/demo/demo.gif)

The animation is made by running the real program: `python docs/demo/make-gif.py`.

The window opens with the editor in the middle, the History on the left and the typeset preview on the right. The three side panels are ticked in the View menu and remembered; Symbols starts closed:

| Panel | What it is |
| --- | --- |
| Symbols | Searchable symbol palette with a row of recently used ones |
| History (Ctrl+H) | Equations you copied, saved or replaced; click one to bring it back |
| Typeset preview | The result as TeX typesets it, and the LaTeX log on an error |

The design decisions are in [docs/ui-plan.md](docs/ui-plan.md), the code structure in [docs/architecture.md](docs/architecture.md).

## Using it from another program

Exported PDF, SVG, PNG and JPEG pictures carry their LaTeX, so they can be opened again as equations. Other programs can use miktexit in three ways, described in [docs/integration.md](docs/integration.md):

```powershell
miktexit-cli render "E=mc^2" --out eq.png --size 32
```

```powershell
miktexit --edit eq.png
```

or by linking the `miktexit-embed` crate. `integration/deckcraft-host` tests the library against the DeckCraft presentation program.

## Requirements

On Windows:

- Windows 10 or 11
- [MiKTeX](https://miktex.org) on PATH, with the `lm-math` package (no other TeX distribution is supported on Windows)
- Optional: the `newcomputermodern` and `stix2-otf` packages, for drawing rarer symbols in the editor (see Symbols below)

On Linux:

- TeX Live (MiKTeX also works) with `latex`, `dvisvgm`, `kpsewhich` and the Latin Modern Math font on PATH
- `wl-clipboard` (Wayland) or `xclip` (X11) for copying; `poppler-utils` for EPS output

On Debian and Ubuntu that is:

```sh
sudo apt install texlive-latex-extra texlive-fonts-recommended dvisvgm fonts-lmodern wl-clipboard xclip poppler-utils
```

`texlive-science` adds the stmaryrd symbols, and `texlive-fonts-extra` the two optional fonts named above.

- Rust, to build

## Run

```powershell
cargo run -p miktexit
```

```powershell
cargo run -p miktexit -- "\frac{a}{b}"
```

## Installer

```powershell
powershell -File installer\build.ps1
```

builds `dist\miktexit-<version>-x64.msi` with WiX 5 (the script's header says how to get WiX). The installer:

- installs `miktexit.exe`, `miktexit-cli.exe` and this README for all users, in `Program Files\miktexit` unless another folder is chosen, so it asks for administrator rights
- adds a Start menu entry
- adds the folder to the system PATH and records it in `HKLM\Software\miktexit\InstallDir`, so other programs find it; `msiexec /i miktexit-<version>-x64.msi ADDLOCAL=Main` leaves both out
- replaces an older version when a newer one is installed, and can be uninstalled from Windows' list of installed apps

It does not install MiKTeX. The version comes from `Cargo.toml`; the licence page is left out until the licence is final.

On Linux the release is an AppImage:

```sh
sh installer/appimage/build.sh
```

builds `dist/miktexit-<version>-x86_64.AppImage` (the script's header says where to get `appimagetool`). It holds the two programs and does not bundle TeX. Run it to open the editor; `--cli` as the first argument runs `miktexit-cli`:

```sh
./miktexit-0.4.0-x86_64.AppImage --cli render 'E=mc^2' --out eq.png
```

An AppImage is a single file, so nothing adds it to the applications menu. It can do that itself, and undo it:

```sh
./miktexit-0.4.0-x86_64.AppImage --install-desktop-entry
```

```sh
./miktexit-0.4.0-x86_64.AppImage --remove-desktop-entry
```

Both are built by GitHub Actions on every push, and published as a release when a tag `v<version>` is pushed. The MSI is signed there when the repository has the secrets `SIGNING_PFX_BASE64` and `SIGNING_PASSWORD`.

The icon is drawn in TikZ, in `installer/icon/icon.tex`; `python installer/icon/build.py` remakes the icon files from it.

### Differences on Linux

- A copy offers one type only (SVG, PNG and so on), without the PNG and bitmap fallbacks Windows gets, so a program that does not take that type pastes nothing. PDF, EPS and DVI are copied as a file.
- Preferences are in `~/.config/miktexit` and the history in `~/.local/share/miktexit`.

## Using the editor

The keys follow LyX's math editor, and the aim is full parity with it: [docs/lyx-parity.md](docs/lyx-parity.md) lists what matches and what is still open. F1 in the app lists all keys.

| To do this | Type |
| --- | --- |
| A command or symbol | `\` then its name; Tab completes, Space inserts (`\alpha`, `\frac`, `\sqrt`, `\pmatrix`, `\text`) |
| Superscript, subscript | `^`, `_` |
| A structure by shortcut | Alt+M, then a key: F fraction, S root, U sum, I integral, `(` delimiters, G then a letter for Greek |
| Leave the current structure | Space or Right |
| Move between numerator and denominator, or scripts | Up, Down |
| Move by a word: a run of symbols, or a whole structure | Ctrl+Left, Ctrl+Right |
| Next cell of a fraction or matrix | Tab |
| A space; press Space after it to widen it | Ctrl+Space |
| Wrap something in a fraction, root or delimiters | Select it, then insert the structure |
| Break the line at the cursor; a one-line formula becomes an align | Ctrl+Enter |
| A TeX group `{…}` | `\{`; a `{` typed alone is the visible brace |
| A font: calligraphic, underline, typewriter; more after Alt+C | Ctrl+E, Ctrl+U, Ctrl+Shift+P |
| Equation numbers on or off | Alt+M, N |
| Remove a structure but keep the cell the cursor is in | Backspace at the front of that cell |
| Math inside `\text` | Ctrl+M |

After Alt+M the app shows what each following key does. Backspace on a whole structure selects it first and deletes it on the second press. Editing the LaTeX pane updates the editor, and the other way round. LaTeX the editor does not understand is kept as it is, and shown in red once TeX has rejected it; a command that a package in the preamble defines is drawn as its name.

### Symbols

The editor knows the 663 symbol names of LyX's math editor that have a Unicode character, among them those of amssymb, mathtools, esint, wasysym and stmaryrd; the Symbols panel has a section for each of the last two. The packages stmaryrd, wasysym, esint, mathdots and gensymb are loaded only for an equation that uses one of their symbols, so nothing has to be added to the preamble.

Latin Modern Math, the editor's font, has about two thirds of these signs. The rest are drawn from New Computer Modern Math or STIX Two Math if TeX has them, and as their name if not; the typeset result is right either way. The fonts are looked for once: after installing them, delete `math-fonts.txt` in `%LOCALAPPDATA%\miktexit` (`~/.cache/miktexit` on Linux).

## Preamble and macros

**Formula › Preamble and macros** holds LaTeX that goes before the document starts: your own macros and extra packages. It is used for every equation and remembered.

```latex
\newcommand{\R}{\mathbb{R}}
\newcommand{\norm}[1]{\left\lVert #1\right\rVert}
\DeclareMathOperator*{\argmax}{arg\,max}
```

- The editor reads the definitions. A macro with arguments becomes a structure with a cell for each (`\norm` then Space puts the cursor inside the bars), it is drawn as what it expands to, and it is offered when completing a command name.
- Understood: `\newcommand`, `\renewcommand`, `\providecommand`, `\def` (also with text between its parameters, as in `\def\ip(#1,#2){…}`, used as `\ip(a,b)`), `\let`, `\DeclareMathOperator` and `\DeclarePairedDelimiter`. Everything else is passed to LaTeX untouched.
- Exported PDF, SVG, PNG and JPEG pictures carry the preamble along with the equation.
- `miktexit --preamble FILE` uses a preamble for that window only.

## Copy and save

| | Default | Shortcut | Other formats |
| --- | --- | --- | --- |
| Copy | SVG | Ctrl+Shift+C | PDF, PNG, JPEG, TIFF, BMP, EPS, DVI, LaTeX document |
| Save | PDF | Ctrl+S | SVG, PNG, JPEG, TIFF, BMP, EPS, DVI, LaTeX document |

- **Copy LaTeX** (Ctrl+Shift+L) copies the LaTeX of the whole equation, with its delimiters.
- On Windows the typeset result can be dragged from the preview into another program. Other formats… › Dragging out gives chooses the file type (SVG by default).
- A copy carries fallbacks: SVG also puts a PNG and a bitmap on the clipboard, so it pastes into programs that do not take SVG.
- PDF, EPS and DVI are copied as a file, which pastes into Explorer, mail and office programs.
- Every format is cropped to the equation. In the save dialog the file type follows the extension.
- **Colour** and **Background**, beside the size, set the colour of the equation and of what is behind it. Off means black on transparent. They apply to every format and are remembered; the editor itself keeps the window's colours.
- Copies and saves are enlarged from LaTeX's 10 pt to the **Size** set above the result (36 pt by default, which suits slides). Images are 300 dpi and record that, so they come out the same physical size as the vector formats.

### Opening an equation again

PDF, SVG, PNG and JPEG files made by miktexit hold their LaTeX and preamble. To get the equation back:

- **File › Open…** (Ctrl+O), or
- drop the file on the window, or
- name it on the command line: `miktexit eq.pdf`.

The equation that was on screen goes to the history, and Ctrl+Z brings it back. A `.tex` or `.txt` file holding a formula opens the same way. The colours a picture was made with are not stored in it.

The typesetting uses the `article` class and crops to the ink with `dvisvgm`. The `standalone` class is not used: it crops inline and `\[...\]` formulas tightly, but leaves `align` and similar environments at full line width.

## Layout

| Crate | Purpose |
| --- | --- |
| `crates/core` | Formula model, LaTeX parser and writer, editing commands, undo. No dependencies. |
| `crates/layout` | On-screen layout from the math font's OpenType MATH table, and drawing |
| `crates/render` | TeX pipeline: `latex`, then `dvisvgm`, cropped to the ink |
| `crates/embed` | The interface for other programs: picture from LaTeX, LaTeX from picture, editing sessions |
| `crates/cli` | `miktexit-cli`, the same interface as a command |
| `crates/app` | The window |
| `installer` | The Windows installer (WiX) and the Linux AppImage, with the scripts that build them |
| `integration/deckcraft-host` | A stand-in host that puts equations into DeckCraft decks |
| `lyx-prototype` | The earlier version: stock LyX with a miktexit configuration |
| `docs/lyx-study` | Notes on how LyX's math editor behaves, used as the reference for polish |

## Tests

```powershell
cargo test --workspace
```

The tests that need TeX are skipped by default:

```powershell
cargo test --workspace -- --include-ignored --nocapture
```

- **Round trip**: every equation in `crates/core/tests/corpus.tex` is parsed and written back; the tree and the text must be stable.
- **MiKTeX round trip**: each corpus equation is typeset from its original source and from the editor's output; the two results must be identical.
- **Editing**: keystroke scripts in, LaTeX out (`crates/core/tests/editing.rs`).
- **Layout**: every cursor position has a caret; on-screen size is compared with MiKTeX's.

The window can be driven for testing: `--keys "<script>"` types into the editor and `--screenshot file.png` saves a picture of the window and exits.

## Not done yet

- Full parity with LyX's equation editor: see [docs/lyx-parity.md](docs/lyx-parity.md) for the open items
- New environments defined in the preamble; commands that come from a package are typeset correctly but drawn as their name in the editor
- Dragging the result out on Linux; EMF export
- C interface for programs not written in Rust; plug-ins for particular office suites
- A signed installer: the build signs when given a certificate (see `installer/build.ps1`), but there is no certificate yet

## Licence

Provisional: `MIT OR Apache-2.0`, to be finalised. Note that LyX's source was studied to write `docs/lyx-study`; the Rust code is written from those behaviour notes and is not a translation of LyX. `lyx-prototype` contains menu definitions adapted from LyX, which is GPL.
