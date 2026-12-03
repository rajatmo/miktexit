# Architecture

Six crates, each with one job. Arrows point at what a crate depends on.

```
miktexit (window) ──► miktexit-embed ──► miktexit-render ──► MiKTeX (latex, dvisvgm)
      │                     │
      ├──► miktexit-layout ─┴──► miktexit-core
miktexit-cli ──► miktexit-embed
```

| Crate | Job | Depends on |
| --- | --- | --- |
| `core` | Formula tree, LaTeX parser and writer, editing commands, undo | nothing |
| `layout` | Position glyphs from the math font; hit testing; drawing to pixels | `core`, ttf-parser, tiny-skia |
| `render` | Have a formula typeset; derive every file format from the result; keep the LaTeX inside pictures | resvg, svg2pdf, image |
| `embed` | The interface for other programs: picture from LaTeX, LaTeX from picture, start an editing session | `core`, `render` |
| `cli` | The same interface as a command | `embed` |
| `app` | The window | all of the above, egui |

## How the principles are applied

**One responsibility per unit.** The window was one 2,400-line file. It is now `crates/app/src/app/` with a file per concern, the largest about 320 lines:

| File | Concern |
| --- | --- |
| `mod.rs` | The window's state, its services, and the order in which a frame is put together |
| `actions.rs` | What the window does to the equation: tools, copy, save, history, finishing a session |
| `canvas.rs` | Drawing the formula, caret and selection; the mouse; popups beside the cursor |
| `input.rs` | The keyboard |
| `menus.rs`, `toolbar.rs`, `panels.rs`, `chrome.rs` | Each part of the window around the editor |
| `tools.rs` | The toolbar's contents as data |
| `test_aids.rs` | Self-screenshot and start-up timing |

Beside it: `settings.rs` (preferences as data, with a text form), `history.rs`, `clipboard.rs`, `preview.rs` (background typesetting), `session.rs` (editing for a host), `keys.rs` (LyX key bindings) and `main.rs` (command line only).

**Open for extension.** A new host integration, typesetter or storage place is a new implementation of an existing trait, not an edit to the window. Toolbar entries are rows in a table. New file formats are still a `match` in `render::export`: nine formats did not justify a registry.

**Substitutable implementations, small interfaces.** Each trait asks for only what its user needs:

| Trait | Methods | Real implementation | Stand-in |
| --- | --- | --- | --- |
| `render::Typesetter` | `typeset` | `MikTex` | any closure; tests use a fixed drawing |
| `app::Clipboard` | `copy`, `copy_text`, `paste_text` | `SystemClipboard` | `MemoryClipboard` |
| `app::SettingsStore` | `load`, `save` | `FileStore` | `MemoryStore` |

**Dependencies point at abstractions.** `App::new` receives a `Services` value holding the typesetter, clipboard, history and settings store. Three ready-made sets exist: `Services::system()` for normal use, `Services::look_only()` for scripted runs that must not change the user's files, and `Services::detached(..)` for tests. Because of this the window tests no longer start MiKTeX for every keystroke, never touch the real clipboard or preferences, and can check that Ctrl+Shift+C really copies.

## The preamble

One piece of text, three users, each taking only what it needs:

| User | What it takes |
| --- | --- |
| `core::macros::Macros::parse` | The macro definitions: name, number of arguments, body. Nothing else in the preamble is looked at. |
| `core` parser and editor | `Macros`, to turn `\norm{x}` into a structure and to complete names |
| `layout::Engine::with_macros` | `Macros`, to draw a macro as its body. The arguments keep their place in the formula, so the cursor goes into them where the body shows them; rows that exist only in the expansion are not offered to the cursor. |
| `render::Options::preamble` | The whole text, handed to LaTeX |
| `render::source` | The whole text, stored in the picture in front of the formula |

`core` still has no dependencies and does no I/O: it is given the text.

## The two largest modules

`core::editor` and `layout::engine` were single files of about 1,500 lines each. Each is now a folder with one file per concern; the type and its shared helpers stay in `mod.rs`.

| `core/src/editor/` | Concern |
| --- | --- |
| `mod.rs` | The editor's state, reading it, undo, replacing the formula, and which cell a movement enters |
| `typing.rs`, `insert.rs` | Characters; commands, symbols and matrices by name, and completion |
| `movement.rs`, `deleting.rs`, `clipboard.rs` | The cursor and selection; Backspace and Delete; copy, cut, paste |
| `grids.rs`, `lyx.rs`, `keys.rs` | Rows and columns; operations behind LyX shortcuts; key scripts for tests |

| `layout/src/engine/` | Concern |
| --- | --- |
| `mod.rs` | The result types, the box under construction, units, spacing between atoms |
| `leaves.rs`, `rows.rs`, `nodes.rs` | Glyphs and stretchy glyphs; a row with its cursor positions and scripts; one node |
| `command.rs`, `grids.rs`, `macros.rs` | Commands with arguments; matrices and alignments with their rules; the user's macros |

## Known debts

- The window's parts are separate files but still methods on one `App` type that share its fields; they are not yet independent widgets.
- `render::export` decides formats with a `match`.
