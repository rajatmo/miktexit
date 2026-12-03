# LyX study 04 - Macros, instant preview, completion, text-in-math, special constructs, packages, palettes, menus, dialogs

Scope: how LyX's math editor ("mathed") implements user macros, the "instant preview" LaTeX round-trip, command completion, text mode inside formulas, the long tail of special constructs, LaTeX package derivation, and the surrounding UI (palettes, context menus, delimiter and matrix dialogs). Written as a behavioural reference for an independent Rust implementation of a LaTeXiT-like single-equation editor on MiKTeX.

Conventions: source locations are given as `file:function` relative to the LyX tree (`src/...`, `lib/...`). "Cell" means an editable sub-formula of a construct (LyX `MathData`). "Hull" means the outermost formula container (`InsetMathHull`). "LFUN" is a LyX command name (for example `math-insert`). Nothing here is copied LyX code; a few one-line fragments pin down exact output formats.

---

## 1. Math macros end to end

### 1.1 The three objects

| Object | Source | Role |
|---|---|---|
| Macro definition ("template") | `InsetMathMacroTemplate.cpp` | A document-level inset holding the name, the argument count (0-9), the number of leading optional arguments with their default values, the TeX definition, and an optional separate "LyX display" definition. |
| Macro data / tables | `MacroTable.cpp` (`MacroData`, `MacroTable`, `MacroContext`) | A snapshot of one definition (definition string, parsed definition, display string, numargs, optionals, defaults, redefinition flag, type) plus two lookup scopes: the process-wide table of built-in macros read from `lib/symbols`, and a per-buffer, position-dependent lookup (`MacroContext::get` -> `Buffer::getMacro(name, pos)`). |
| Macro instance | `InsetMathMacro.cpp` | The use of `\name` inside a formula. Owns one cell per argument, and a cached expansion used for drawing. |

A definition is visible only to instances that come **after** it in the document (the lookup takes the instance position), and a later definition of the same name shadows an earlier one. `InsetMathMacroTemplate::updateToContext` sets a "redefinition" flag when the name already resolves at the template position; that flag changes how the definition is written.

Built-in "macros" also exist: every `\def\name{...}` line of `lib/symbols` becomes a global `MacroData` (for example `\int` is defined as `\intop\nolimits`). Those definitions are used **only for on-screen drawing**; LaTeX output writes just `\name` and relies on a package. See section 6.

### 1.2 The definition inset

Cells (`InsetMathMacroTemplate` constructor, `createLook`): cell 0 is the name, then one cell per optional argument holding its default value, then the TeX definition cell, then the "LyX" display cell. On screen it is drawn as a row of labelled boxes:

`[Name] [optional: [default1][default2]] {#1}{#2}... := [TeX: definition] [LyX: display]`

- The name box, the defaults, and the two definition boxes are editable; the `{#n}` argument placeholders between them are generated decorations. Arguments that were just added or are about to be removed are tinted (two dedicated colours), so the user sees pending arity changes.
- Inside the definition cells the user types `\#` followed by a digit 1-9 to create an argument placeholder (`InsetMathNest::interpretChar`, the `\#` branch; `InsetMathMacroArgument.cpp` draws it as `#n`).
- Name validity (`validName`): non-empty; if longer than one character, ASCII letters or `*` only. `fixNameAndCheckIfValid` strips other characters.
- Arity is **derived from the definition**: when the cursor leaves the template (`notifyCursorLeaves` -> `commitEditChanges`) the highest `#n` found in the TeX definition becomes the new argument count (`maxArgumentInDefinition`, `changeArity`), and any missing `#k` below it is appended to the definition (or to the display cell if non-empty) by `insertMissingArguments`, so no argument is ever silently unused.
- Explicit arity commands (`doDispatch`; toolbar "mathmacrotemplate", menu "Macro Definition", context menu `context-math-macro-definition`):

| Command | Effect |
|---|---|
| `math-macro-add-param [n]` | Insert a parameter (at the end by default); existing `#k` with k >= position are renumbered; every already-folded instance later in the document gets an empty argument cell inserted at that index. |
| `math-macro-remove-param [n]` | Remove a parameter; its `#n` occurrences are deleted from the definition, higher ones renumbered; instances lose that cell. |
| `math-macro-append-greedy-param` | Append a parameter **without** fixing instances: on the next update each instance "eats" the atom that follows it as the new last argument. |
| `math-macro-remove-greedy-param` | Remove the last parameter without fixing instances: each instance "spits" its last argument back into the surrounding formula. |
| `math-macro-make-optional` / `-make-nonoptional` | Move the boundary between optional and mandatory arguments by one (first mandatory becomes optional, or last optional becomes mandatory). The default value is remembered in a side array so toggling back restores it. |
| `math-macro-add-optional-param`, `math-macro-remove-optional-param` | Insert a new optional argument after the existing optionals / remove the last optional. |
| `math-macro-add-greedy-optional-param` | Only when all current arguments are optional: add an optional argument in front, greedy. |

  Maximum 9 arguments. Optional arguments are always the leading ones (xargs-style), not just the first.
- After any arity/optional change, `fixMacroInstances` walks forward through the document until the next definition of the same name, patches each folded instance, and (if instant preview is on) re-queues a preview for every hull that contained a patched instance, then starts the loader.
- Creation: `math-macro <name> [nargs] [def]` (`Text.cpp`, `LFUN_MATH_MACRO`) inserts a template in the text, enters it and selects the name so typing replaces it. The menu entry uses the placeholder name `newmacroname` and type `newcommand`.

### 1.3 How a definition is written

`InsetMathMacroTemplate::writeMath(os, overwriteRedefinition)` has two formats:

| Target | No optional arguments | With optional arguments |
|---|---|---|
| LaTeX export / preview | a line break, then `\global\long\def\name#1#2{definition}%` | `\newcommandx\name[n][usedefault, addprefix=\global, 1=default1, 2=default2]{definition}%` (or `\renewcommandx` when flagged as a redefinition). A default containing `]` or `,` is wrapped in braces. Requires the `xargs` package (`validate`). |
| LyX file | `\newcommand{\name}[n]{definition}` (or `\renewcommand`), followed on the next line by `{display}` when a display definition exists | same, with one `[default]` group per optional argument |

Key consequences: (a) plain macros are emitted as global `\def`, so redefinition never errors; (b) the LyX display definition never reaches LaTeX; (c) an empty definition writes nothing.

### 1.4 The instance and its display modes

`InsetMathMacro::DisplayMode`:

| Mode | Meaning | Drawn as |
|---|---|---|
| `DISPLAY_INIT` | Freshly parsed/pasted instance not yet bound to a definition. | `\name` in the TeX-code font |
| `DISPLAY_INTERACTIVE_INIT` | Same, but created by the user typing `\name`; makes argument collection non-greedy. | `\name` |
| `DISPLAY_UNFOLDED` | The user asked to see the raw command; the name itself becomes editable cell 0. | `\` followed by the editable name |
| `DISPLAY_NORMAL` | Folded: bound to a definition, one cell per argument, drawn through its expansion. | the expanded definition |

Resolution happens in `MathData::updateMacros`, which runs over every cell during the buffer/metrics update:

1. For every macro atom (skipping the one whose unfolded name the cursor is currently editing) call `updateMacro(context)`: look the name up; if the data differs from the instance's private backup copy, store the new copy and mark "needs update". The backup copy exists because the live pointer can dangle when metrics are skipped (for example while the hull shows a preview image).
2. Compute the desired mode (`computeDisplayMode`): folded if the user has not unfolded it, a definition was found, and that definition is not currently "locked" (see recursion below); otherwise unfolded.
3. If the instance was folded and its arity/optional count no longer matches, or it must unfold: `detachMacroParameters` puts the argument cells back into the surrounding formula as ordinary atoms. Rules: trailing empty arguments are dropped when the macro is the last atom of its cell; an optional argument becomes `[ ... ]` (braced inside if it contains `]`), and empty optionals after the last non-empty one are dropped; a mandatory argument that is a single plain atom is inserted bare, anything else as a `{...}` brace atom. The cursor is carefully relocated into the corresponding detached material.
4. If the instance is (now) folded and arity/optionals mismatch: `attachMacroParameters` consumes atoms that follow the macro.
   - Optionals (`collectOptionalParameters`): only when not typed interactively; while the next atom is the character `[`, find the matching `]` (nesting counted) and take the content (unwrapping a single brace atom); stop at the first non-`[`. Missing optionals become empty cells.
   - Mandatory (`collectParameters`): take up to `min(numargs, appetite)` following atoms; a brace atom is unwrapped; a plain atom is taken as is. If the **last** argument is an atom carrying scripts (as in `\foo{a}b^2`), only the nucleus is taken and the script inset is afterwards wrapped around the whole macro, matching TeX's tokenisation.
   - "Appetite" is 9 normally, 0 for an interactively typed macro (it must not swallow what already follows), and 1 when the user had a selection at the time of typing `\name` (the selection becomes argument 1).
   - If the macro was just typed, has arguments, and the cursor sits right behind it, the cursor is moved **into the first argument cell** so typing continues inside the macro.
5. `updateRepresentation`: rebuild the expansion if needed (next subsection) and record the nesting depth.

Fold/unfold commands: `math-macro-unfold` (Ctrl+Shift+*) and `math-macro-fold` (Ctrl+Shift+_) in `InsetMathNest::doDispatch` find the nearest enclosing/adjacent macro and toggle `nextFoldMode_`. When the cursor leaves an unfolded macro whose name was edited, the instance is replaced by whatever the new name parses to (`InsetMathMacro::notifyCursorLeaves`) - so "unfold, retype, leave" is the rename gesture.

### 1.5 Expansion for display, and editing arguments in place

`MacroData::expand(values, to)` parses the display definition if present, else the TeX definition, and substitutes each `#n` by `values[n-1]`. `InsetMathMacro::updateRepresentation` passes as values not copies of the arguments but one **argument proxy** per cell (`InsetArgumentProxy`): a tiny atom that refers back to (macro instance, argument index). Therefore:

- The expansion is a normal formula tree in which each `#n` position is a proxy. When the row is laid out (`addToMathRow`), the macro contributes BEGIN/END markers around its expansion and each proxy contributes BEGIN/END markers around **the real argument cell**. The argument cell is thus drawn at the place the definition puts it, with the definition's fonts and styles, and because it is the real cell, the caret, selection and mouse hit-testing work directly inside the expanded rendering. That is LyX's "edit arguments in place".
- An argument that appears twice in the definition is drawn twice; both are the same cell.
- An empty argument is drawn as a small coloured box so it can be clicked, but only at nesting level 1 (arguments of macros used inside other macros' definitions are not editable and get no box).
- An empty **optional** argument shows its default value (parsed from the template's default string) whenever the macro is not being edited; while edited the real (empty) cell is shown.
- While the cursor is inside the macro (`editMode`: the instance is on the cursor's path and no deeper folded macro is), the non-argument parts are painted in a blended "macro" colour and the argument cells in normal colour, so the user can tell skeleton from content. Three preference styles exist (`lyxrc.macro_edit_style`): inline with a box around the macro (default), inline without box, and a legacy "list" style that replaces the rendering by `Macro \name: definition` followed by one `#n: cell` line per argument.
- Recursion guards: the definition is "locked" while its own expansion is being measured, and unlocked while an argument cell is measured (an argument may legitimately use the same macro). A locked definition forces any instance met during that time to unfold, which is how `\foo` inside the definition of `\foo` avoids infinite expansion. `updateRepresentation` additionally refuses re-entrant calls and does not recursively update nested macros if expansion changed nothing or the display text contains the macro's own name.
- Classification: the macro's math class (for spacing while not linearised, word movement, `\limits` eligibility) is taken from the `lib/symbols` entry if any, else guessed from the expansion (`mathClass`, `allowsLimitsChange`, `defaultLimits`). A user macro is always assumed to be math-mode; only built-in ones can be text-mode (`currentMode`).

### 1.6 Writing an instance to LaTeX

`InsetMathMacro::writeMath`:

- Not folded: `\name`, plus a pending space if the name is alphabetic.
- Folded: `\protect` first when in a fragile context; then `\name`; then optional arguments up to and including the **last non-empty** one, each as `[arg]` - or `[{arg}]` when the argument ends with a big-delimiter command, starts with a script on an empty nucleus, or contains a macro that itself has optionals (all three are re-parsing hazards); then each mandatory argument as `{arg}` - except that a single ASCII character is written bare (preceded by a space if it is the first thing after the name).
- If no argument was written, a pending space is set, and when the macro has optionals the writer is told to brace a following `[` so it is not mistaken for an optional argument.
- A trailing `\limits`/`\nolimits` is added when the user set one.
- Characters of the name that the output encoding cannot represent are reported (warning dialog on export; a boxed `?` in previews).

So LaTeX output **never contains the expansion**: the instance is written as a call, and the definition must be supplied separately (in the document body where the template sits, or - for previews - prepended to the snippet, section 2.3).

### 1.7 Essential versus document-only, for a single-equation editor

| Part | Verdict | Reason |
|---|---|---|
| A table of user macros (name, numargs, optionals + defaults, TeX body) | Essential, but as an **app/session-level preamble library**, not a document inset | LaTeXiT users keep `\newcommand`s in a preamble; the editor must at least know arity so arguments parse into cells. |
| Arity-driven argument attachment (brace unwrapping, `[..]` optionals, trailing-script rule) | Essential (parser side) | Needed whenever LaTeX containing a known macro is loaded or pasted. |
| Writing instances as calls and prepending only the *used* definitions (transitively) to the compiled snippet | Essential | It is what makes the real-LaTeX render correct. |
| Expansion-based WYSIWYG display with argument proxies, default display for empty optionals, in-place editing | High value, can be phase 2 | Phase 1 can draw a macro as `\name{arg}{arg}` with editable cells (LyX's INIT/unfolded look plus argument boxes). |
| Separate "LyX display" definition | Defer | Only useful when the TeX body is not renderable by the editor. |
| Fold/unfold and rename-by-unfold | Cheap and useful | It is also the fallback when a macro cannot be expanded. |
| Position-dependent scoping, redefinition tracking, `fixMacroInstances` over the document, greedy add/remove, `\global\long\def` vs `\newcommandx` duality, child-document macros | Document-only | A single equation has one flat macro scope; changing a definition can simply re-parse the one equation. |
| Recursion locking | Essential if expansion is implemented | Otherwise self-referential definitions hang the layout. |

---

## 2. The instant-preview pipeline

Instant preview replaces the editor's own rendering of a formula by a bitmap typeset with real LaTeX whenever the cursor is **not** inside that formula.

### 2.1 Settings

| Setting (default) | Source | Meaning |
|---|---|---|
| `preview` (off) | `LyXRC.h`; `RenderPreview::previewMath/previewText` | on / "no math" (previews only for non-math insets) / off |
| `preview_scale_factor` (1.0) | `LyXRC.h` | user multiplier for preview size |
| `preview_hashed_labels` (false) | `PreviewLoader::Impl::dumpPreamble` | show `(#)` instead of real equation numbers so renumbering does not invalidate images |

### 2.2 When a preview is requested, shown, hidden

| Event | Source | Action |
|---|---|---|
| Document loaded / buffer view created / preferences changed / paste with previews | `Buffer::updatePreviews` (called from `Buffer.cpp`, `BufferView.cpp`, `LyXRC.cpp`, `Text.cpp`) | Every inset is asked to `addPreview`; a hull calls `preparePreview`; then the loader is started once for the whole batch. |
| Cursor leaves a formula | `InsetMathHull::notifyCursorLeaves` | `reloadPreview(old cursor)`: build the snippet, queue it, start the loader immediately. A redraw of the paragraph (or everything, if the cursor moved to another paragraph) is requested. |
| Cursor enters a formula | `notifyCursorEnters`, `edit` | No LaTeX work; the hull simply stops reporting "preview state", so the native rendering is used; a metrics update is forced because image and native sizes differ. |
| A mouse selection that started in the formula ends | `notifyMouseSelectionDone` | `reloadPreview` at the selection anchor. |
| The equation number of a row changes during the document update | `InsetMathHull::updateBuffer` | `preparePreview` (queued; picked up by the next loader start). |
| A macro definition changes arity/optionals | `InsetMathMacroTemplate.cpp:fixMacroInstances` | Re-prepare each affected hull and start the loader. |
| Zoom, DPI, or foreground/background colour changes | `PreviewLoader::Impl::preview` | Detected lazily on the next lookup; a single-shot **1000 ms** timer is (re)started; while it runs, or while a regeneration is in flight, every lookup answers "no image". On expiry `refreshPreviews` drops the entire cache and re-queues everything via `Buffer::updatePreviews` (rescheduling itself by another second if a generation is still running). |

There is no typing-idle trigger: nothing is compiled while the cursor is inside the formula. Latency is governed only by the external process.

Whether the image is shown is decided per view by `InsetMathHull::previewState`: not being edited in this view, math preview enabled, not a regexp hull, and the loader's cache holds an image for the hull's current snippet which has actually loaded. `metrics()` records the decision (`preview_in_metrics_`) so `draw()` uses the same one even if the cache changes in between. If no image is available the hull is simply drawn natively - a hull does **not** show a "loading" placeholder (the `RenderPreview` placeholder box with "Preview loading / ready / failed" text is used by other inset types).

With an image: the hull's size is the image size plus a 1-pixel (zoom-scaled) gap on the left, plus the usual display margins (6 zoomed pixels above and below) for display formulas. A click on a previewed formula enters it at the front rather than hit-testing cells (`editXY`), because cell positions are unknown while the image is shown.

### 2.3 The snippet

`InsetMathHull::preparePreview` builds one string:

1. **Macro definitions.** List all macro names visible in the buffer; walk the hull's cells (`usedMacros`) and for each macro instance whose name is in that list: recurse into its arguments, remove the name from the list (so each definition is emitted once), emit its definition via `MacroData::write(overwriteRedefinition = true)` (so always the "new", never the "renew" form), trimmed of surrounding blank lines and CRs and terminated by one newline, then recurse into the definition body to pick up macros it uses. The walk descends through scripts, fractions, grids and (for other nests) the first cell. The collected definitions are concatenated in set (sorted) order.
2. **Font context** of the surrounding text: `\textbf{` ... `}` if bold; `{\color{name}` ... `}` if the text has a colour; a size command such as `\large` plus newline if the text size is not normal.
3. **The formula** written by `latexString` -> `writeMath` with the stream in "preview" mode (`TeXMathStream::wsPreview`), i.e. including its own delimiters or environment (`$...$`, `\[...\]`, `\begin{align}...`), trimmed of newlines. In preview mode each numbered row additionally emits `\global\def\theequation{N}` with the number LyX computed, so the image shows the document's real number; labels are written as `\label{...}`.

The whole string, trimmed, is the **cache key** (`RenderPreview::addPreview`). Consequences: identical formulas share one image; any change to the formula, a used macro, the surrounding font/colour/size, or the equation number yields a new key; no explicit invalidation of a single formula is needed. Stale entries are not evicted except by the zoom/colour flush, explicit removal, or buffer close.

### 2.4 Batching and the generated LaTeX file

`PreviewLoader::Impl` keeps three structures: `cache_` (snippet -> image), `pending_` (snippets waiting), `in_progress_` (process id -> batch). `add()` ignores a snippet that is already cached, pending or in progress. `startLoading()`:

1. Returns if nothing is pending, no converter from the pseudo-format `lyxpreview` to a loadable bitmap format is configured, or the buffer is not fully loaded yet.
2. Takes **all** pending snippets as one batch. Creates a unique file `lyxpreviewXXXXXX.tex` in the buffer's temporary directory; snippet *i* (1-based) is promised the image `<base><i>.png` and the batch the metrics file `<base>.metrics`.
3. Writes the file in the document's encoding:
   - `\batchmode`
   - the **document's own complete preamble** (class, fonts, packages derived from the *whole* document's features, user preamble), produced by the normal exporter in preamble-only mode with a "for preview" flag;
   - `\def\lyxlock{}`; optionally `\renewcommand{\theequation}{\#}`;
   - `\usepackage[active,delayed,showlabels,lyx]{preview}`;
   - `\begin{document}`, then for each snippet `\begin{preview}` / snippet / `\end{preview}` followed by a blank line, then `\end{document}`. A snippet containing a character the encoding cannot represent is replaced by an empty preview environment.
4. Builds the command: the converter script (`lyxpreview2bitmap.py --png`, from `lib/configure.py`), the file name, `--dpi N`, `--fg RRGGBB --bg "transparent"` (colours omitted when exporting), and `--latex=pdflatex|xelatex|lualatex|dvilualatex` when the document needs a non-DVI engine (default is plain `latex` producing DVI).
5. Runs it as a forked process with a completion callback (or synchronously when the image is needed for export), and records the batch under its pid. Several batches can be in flight at once; each `startLoading` makes a new one.

`--dpi` is `Buffer::fontScalingFactor()` = 0.01 x screen DPI x current zoom percent x `preview_scale_factor` x display pixel ratio (so 96 dpi at 150 % zoom on a 1x screen gives 144). The foreground is the editor's text colour (`PreviewLoader::foregroundColor`).

preview.sty options: `active` makes only preview environments ship out, one per page; `delayed` defers activation to `\begin{document}`; `showlabels` prints label names next to equations; `lyx` makes preview.sty write parseable lines to the log - `Preview: Fontsize ...`, `Preview: Magnification ...`, and per page `Preview: Snippet <n> <ascent> <descent> <width>` (plus `Preview: Tightpage ...` when `tightpage` is active).

### 2.5 The converter script (`lib/scripts/lyxpreview2bitmap.py`, `lyxpreview_tools.py`, `legacy_lyxpreview2ppm.py`)

Fast path (DVI + dvipng):

1. `fix_latex_file`: add `\PassOptionsToPackage{draft}{microtype}` after `\documentclass` (DVI mode), and change a repeated `\newcommandx` of the same macro name into `\renewcommandx` (several snippets may each carry the same definition; `\global\long\def` repeats are harmless).
2. Run LaTeX once. Rerun only if the log shows unresolved citation/reference warnings or "Temporary extra page". A non-zero exit status is **not fatal**: `check_latex_log` scans the log for lines starting with `! ` and attributes each error to the next `Preview: Snippet N` line, giving a list of failed pages.
3. If no DVI but a PDF exists, switch to the legacy path. If neither exists, fail.
4. `find_ps_pages`: dump the DVI with `dv2dt` and mark pages that contain PostScript specials (PSTricks, TikZ...) or included PDF/PNG/JPG files; hyperref-style specials count as "needs pdflatex". If every page is marked, use the legacy path for the whole file; otherwise build a `-pp` page-range argument that excludes them.
5. Resolution = dpi x (10 / document font size) x (1000 / magnification), read from the two `Preview:` log lines (`extract_resolution`). This normalises so that a 10 pt document at `--dpi 100` renders at 100 dpi.
6. Run `dvipng -Ttight -depth -height -D <res> -fg "rgb r g b" -bg "Transparent" [-pp ...] file.dvi`, producing `file1.png`, `file2.png`, ...
7. `extract_metrics_info` parses dvipng's stdout: for each page marker `[N` it reads the following `depth=D height=H` and computes the **ascent fraction** `H / (H + D)`. Special cases: `H < 0` means an empty image, recorded as -1 ("do not display"); `H + D` near zero gives 0.5.
8. Pages set aside in step 4 are copied into a second `.tex` (`filter_pages`, which also repairs `\renewcommandx`/`\newcommandx` for first occurrences) and sent through the legacy path; their metrics and renamed bitmaps are merged back (`join_metrics_and_rename`).
9. Pages listed as failed in step 2 get their metric overwritten by -1.
10. `write_metrics_info` writes one line per page: `Snippet <n> <fraction>`.

Legacy path (`legacy_conversion_step1..3`), used for PDF-producing engines and specials:

- The `.tex` is edited: `color` is loaded and `lyxfg` (and `lyxbg` unless transparent) defined; Latin Modern is loaded when the document uses Computer Modern; the preview option list gets `tightpage` appended; `\color{lyxfg}` is added to the start of every preview environment, and a background fill when not transparent.
- DVI: `dvips -i` then Ghostscript; PDF: `pdftocairo -png -transp -r <res>` if available (PNG output), else Ghostscript (`-dNOPAUSE -dBATCH -dSAFER -sDEVICE=... -dTextAlphaBits=4 -dGraphicsAlphaBits=4 -r<res>`; alpha bits are reduced at high resolution).
- Metrics come from the log (`legacy_extract_metrics_info`): each `Preview: Snippet n a d w` gives ascent `a` and descent `d`; the `Preview: Tightpage` line's margins are added/subtracted; fraction = `a / (a + d)`; both zero means empty (-1).
- Pages that still fail are retried through pdflatex (`legacy_conversion_pdflatex`).

External programs needed on the fast path: `latex`, `dvipng`, `dv2dt` (missing either of the last two silently selects the legacy path, which needs `dvips` + Ghostscript or `pdftocairo`).

### 2.6 Loading results and baseline alignment

`PreviewLoader::Impl::finishedGenerating(pid, status)`:

- Positive status: the batch is dropped. Its snippets are now neither cached, pending nor in progress (status `NotFound`), so those formulas just keep their native rendering.
- Otherwise `setAscentFractions` reads the metrics file (default 0.5 for every snippet if the file is missing or malformed; it verifies the `Snippet` keyword and the running index). For each snippet whose fraction is >= 0 and whose image file is readable, a `PreviewImage` (snippet, file, fraction) is cached. Then all work areas are scheduled for redraw (one redraw for the whole batch).

`PreviewImage` (`PreviewImage.cpp`) wraps an asynchronous image loader; the first call to `image()` starts loading. When loading reaches "ready" the bitmap file is deleted (the pixels live in memory) and a signal makes owners repaint; on any load error the snippet is removed from the cache.

**Baseline**: `PreviewImage::dim()` returns width = image width, ascent = round(fraction x image height), descent = image height - ascent. The hull uses these as its own dimensions, and `RenderPreview::draw` paints the image with its top at `baseline_y - ascent`. Because dvipng's `-depth -height` report the TeX box's height and depth in pixels of the tight-cropped page, the image's reference point lands exactly on the text baseline. No pixel scanning or marker glyph is involved - the baseline comes purely from TeX box metrics.

### 2.7 How errors surface

| Failure | What the user sees |
|---|---|
| A snippet has a TeX error | Its page is flagged; metric -1; no image cached; the formula stays in native rendering forever (until edited). No message. |
| Whole run fails (no DVI/PDF, tool missing, script exit > 0) | Entire batch dropped; all its formulas stay native. Diagnostics only in the debug log. |
| Image is produced but tiny (width and height both <= 10 px) | `InsetMathHull`: `previewTooSmall` - the image is drawn inside a 2-pixel frame on the **error background colour**, signalling "LaTeX produced essentially nothing". |
| Un-encodable character in snippet | Empty preview environment -> empty page -> metric -1 -> native rendering; a line on stderr. Un-encodable macro name: boxed `?` inside the image. |
| Other inset types | Placeholder frame with "Preview loading" / "Preview ready" / "Preview failed" (`RenderPreview.cpp:statusMessage`). |

So for math, LyX's error model is "silently fall back to the editor's own rendering". The actual LaTeX message is never shown; users must do a full document export to see it.

### 2.8 Design notes for a MiKTeX "typeset on leave" feature

- Reusable ideas: key the cache by the complete snippet text (including the macro preamble, colour and size); normalise resolution by font size; take the baseline from TeX's box depth rather than from the bitmap; decide image-versus-native once per layout pass; debounce global invalidation (zoom/theme) by about one second; compile nothing while the caret is inside.
- Simpler than LyX for one equation: no batching, no page filtering, no dv2dt. One `.tex` with a fixed small class (`article` or `standalone`), the derived package list (section 6), the user preamble, and one `preview` environment. `latex` + `dvipng -Ttight -depth -height` is the fastest route on MiKTeX; `pdflatex`/`xelatex` plus a PDF rasteriser is the route when fonts or specials need it, taking depth from preview.sty's `Preview: Snippet` log line (with `tightpage`) or from a `\wd/\ht/\dp` measurement written with `\typeout`.
- Better than LyX: surface the first `! ...` line and its `l.<n>` context from the log next to the formula; show a "typesetting..." indicator; keep the last good image dimmed while recompiling; optionally also compile after an idle delay; cancel a running compile when the snippet changes. MiKTeX specific: the first use of a package can trigger on-the-fly installation, so allow a long timeout and report that state.

---

## 3. Completion

### 3.1 When completion is available

Completion exists only while a command name is being typed:

- **Macro mode** (`Cursor::inMacroMode`): typing `\` inserts a temporary "unknown command" atom holding `\`; subsequent ASCII letters are appended to it (`InsetMathNest::interpretChar`); it is active while it sits immediately before the cursor and is not finalised. `completionSupported` and `inlineCompletionSupported` are simply "in macro mode"; the prefix is the atom's text including the backslash (`completionPrefix`).
- **Unfolded macro**: when the cursor is at the end of the name of an unfolded macro instance (`InsetMathMacro::completionSupported`), with prefix `\` + name.

A `*` is appended to the name instead of terminating it only if `name*` is a known command or macro.

### 3.2 Candidate list

`MathCompletionList` (in `InsetMathNest.cpp`):

- **Locals**: every user macro visible at the cursor position, with a leading backslash, sorted.
- **Globals** (built once per process, sorted): all non-hidden global macros from `lib/symbols` `\def` lines; a hard-coded list of roughly ninety commands that are implemented as dedicated constructs and are therefore not in the symbol table (boxes, `\kern`, the extensible arrows, `\split`/`\gathered`/`\aligned`/`\alignedat`/`\cases`/`\substack`/`\array`/`\subarray`/`\tabular`, roots, `\sideset`, `\stackrel`, binomials and fractions of all kinds, `\over`/`\atop`/`\choose`/`\brace`/`\brack`, `\boldsymbol`/`\bm`, colour commands, phantoms/smash/laps, the cancel family, `\ensuremath`, ...); and every non-hidden entry of the symbol table that is not a macro.
- Order: all locals first, then all globals; each group in plain code-point order (uppercase before lowercase). The list reports itself as unsorted, so the popup performs a linear, **case-sensitive prefix filter** and keeps this order. There is no frequency ranking; a "favourites" mechanism exists in the source but is disabled.
- Each entry has an icon: the same image used on the palettes for that command, if any (`MathCompletionList::icon`). The popup is a two-column list (text, icon).

### 3.3 Inline and popup behaviour (`GuiCompleter.cpp`)

| Preference (default) | Meaning |
|---|---|
| `completion_inline_math` (true), `completion_inline_delay` (0.2 s) | Show the greyed remainder of the best candidate after the cursor. |
| `completion_popup_math` (true), `completion_popup_delay` (2.0 s) | Open the candidate list automatically. |
| `completion_popup_after_complete` (true) | Open the list immediately after a Tab that could not finish uniquely. |
| `completion_inline_dots` (-1 = off) | Truncate long inline remainders with an ellipsis. |

- After each inserted character (`updateVisibility` with start = true), single-shot timers are started for the inline hint and the popup if not already visible. Any cursor movement that was not an insertion hides both.
- The inline hint is the currently selected candidate minus the prefix; the part that is common to all remaining candidates (`longestUniqueCompletion`) is distinguished from the rest so the renderer can show how far Tab will go. When the prefix changes, the previously selected candidate is kept selected if it still matches (`updatePrefix`, `last_selection_`).
- **Tab** (bound to `completion-accept` before `cell-forward` in `lib/bind/site.bind`; logic in `GuiCompleter::tab`):
  1. If nothing is showing and the completion is not unique: show the inline hint (and the popup at once if there are several candidates); if inline is unsupported show the popup.
  2. If the completion is unique, or the selected candidate is no longer than the prefix: insert the remainder and **finish**.
  3. Otherwise insert one more character of the selected candidate, then extend to the longest unambiguous prefix, and open the popup if still ambiguous.
- Choosing an entry in the popup (Enter or click) inserts the remainder and finishes. Moving the highlight updates the inline hint live. Escape hides both.
- **Finishing** in macro mode (`InsetMathNest::insertCompletion` with finished = true) dispatches a space keypress, which is the normal "terminate the command name" key: `Cursor::macroModeClose` replaces the temporary atom by the real construct, puts any text that was selected when `\` was typed into its first cell, and the cursor enters the first cell if the construct has one. For an unfolded macro, finishing just moves the cursor out behind the instance.
- Undo: characters typed in macro mode do not create undo steps, so one undo removes the whole partially typed command.

### 3.4 What `macroModeClose` does (the commit step)

In order (`Cursor.cpp:macroModeClose`): remove the temporary atom; if the name is just `\` or the close was a cancel, stop; give `interpretString` a chance (`\limits`/`\nolimits` applied to the previous operator, multi-character big delimiters such as `\bigl\langle`); refuse silently if `math-insert \name` is disabled in this context; create a user-macro instance if a user macro of that name is visible, otherwise ask the factory; if the surrounding cell is text mode and the new atom is math-only, wrap it in `\ensuremath{}`; if the cell is math mode and the atom is text-only (and not a font/box/size/intertext command or a user macro), wrap it in `\text{}`; otherwise insert it plainly.

---

## 4. Text mode inside math

### 4.1 The mode model

Every nest reports a mode for its cells (`currentMode`): MATH, TEXT, or UNDECIDED (inherit). The LaTeX writer tracks the mode it is in and inserts `\ensuremath{...}` or `\lyxmathsym{...}`/`\text{...}` wrappers where a construct needs the other mode (`MathFactory.cpp:ensureMath/ensureMode`, the `MathEnsurer` and `ModeSpecifier` helpers used at the top of most `writeMath` functions).

Constructs whose cell is TEXT mode:

| Construct | LaTeX | Notes |
|---|---|---|
| Text font insets (`InsetMathFont` with `textmode` in `lib/symbols`) | `\text \textnormal \textrm \textsf \texttt \textbf \textmd \textit \textsl \textsc \textup \emph \noun \textipa` | 1 cell. Need `amstext` (provided by amsmath). `\textipa` needs `tipa`. |
| Chemistry (`forcetext`) | `\ce \cf` | 1 cell, mode locked to text (`lockedMode`); needs `mhchem`. |
| Boxes (`InsetMathBox`, `InsetMathFBox`, `InsetMathMakebox`) | `\mbox{}`, `\fbox{}`, `\framebox[w][pos]{}`, `\makebox[w][pos]{}` | `\framebox`/`\makebox` have 3 cells (width, position, content); the two optionals are written only when non-empty. |
| Text size (`InsetMathTextsize`) | `{\tiny ...}` ... `{\Huge ...}` | 1 cell. |
| Old-style fonts (`InsetMathFontOld`) | `{\rm ...}`, `{\bf ...}`, `{\it ...}`, `{\cal ...}`, `{\tt ...}` | 1 cell; mode follows context. |
| Intertext | `\intertext{}`, `\shortintertext{}` | Only between rows of multi-line AMS environments; see 6.4. |
| `\underbar` decoration | `\underbar{}` | Text mode; `\uline/\uuline/\uwave` inherit the outer mode. |

Math-mode font insets (`\mathrm \mathbf \mathit \mathsf \mathtt \mathcal \mathbb \mathfrak \mathscr \mathds \mathnormal \frak`) keep MATH mode: letters are just drawn in another font, spaces are still not typed. `\boxed{}` is a math-mode box (amsmath). `\ensuremath{}` (`InsetMathEnsureMath`, a 1x1 grid) is the inverse island: math inside text.

### 4.2 Every way to enter text mode

1. **`math-mode` command** (Ctrl+M, or Alt+M M) while inside a formula (`InsetMathNest::doDispatch`, `LFUN_MATH_MODE`): in math mode it inserts `\text{}` and moves into it; in text mode it inserts `\ensuremath{}` and moves into it. The current selection is moved inside the new inset. `math-mode on` is ignored if already in math mode. The input-method state is toggled so IME composition is available in text.
2. **Typing the command**: `\text`, `\mbox`, `\textrm`, ... followed by space.
3. **Text palette / Fonts palette** (section 7) and the **Edit > Math > Text Properties** menu (`math-font-style textrm` etc.).
4. **Text-style shortcuts are mode-sensitive** (`LFUN_FONT_*` in `InsetMathNest::doDispatch`): bold gives `\textbf` in text mode and `\mathbf` in math mode; likewise sans (`\textsf`/`\mathsf`), roman (`\textrm`/`\mathrm`), typewriter (`\texttt`/`\mathtt`), italic (`\textit`/`\mathit`); emphasis gives `\emph` in text but `\mathcal` in math; noun gives `\textsc` in text but `\mathbb` in math; "default font" gives `\textnormal`; Fraktur always `\mathfrak`; bold-symbol gives `\boldsymbol` in math. With a selection the selection is wrapped (cell by cell if it spans several cells, `handleNest`); invoking the same font again while directly inside that font inset is special-cased (`handleFont`).
5. **Automatic wrapping of text-only characters**: typing, in math mode, a Unicode character flagged as text-only in the encodings table creates a `\text{}` around it, or appends to an immediately preceding `\text{}` (`interpretChar`). Likewise committing a text-only command (for example `\AA`, `\textdegree`) wraps it in `\text{}`.
6. **Automatic wrapping the other way**: committing a math-only command while in a text cell wraps it in `\ensuremath{}` (section 3.4).

### 4.3 How typing differs (`InsetMathNest::interpretChar`)

| Key | Math mode | Text mode (or undecided) |
|---|---|---|
| Space | Never inserts a visible space. In order: if a selection exists, just deselect; if the previous atom is a spacing atom, cycle it to the next width (section 5.2); otherwise step out of the current nest to the right; if already at the very end of the outermost cell, leave the formula. | Inserts a real space character, but not two in a row (refused when the neighbour on either side is already a space). |
| Enter | Ignored in a cell (the hull turns it into a new row, section 5.4). | Inserts a newline character. |
| `^` and `_` | Create or enter a superscript/subscript on the previous atom; a selection becomes the script content. | `^` inserts `\textasciicircum`; `_` inserts an escaped underscore. |
| `~` | Inserts `\sim`. | Inserts `\textasciitilde`. |
| `{ } & $ # % _` | Inserted as the escaped special character (`InsetMathSpecialChar`, written `\{`, `\&`, ...). `{` typed directly after `\` creates a brace group around the saved selection. | Same escaped characters. |
| `\` | Starts command-name entry in both modes. `\\` gives `\backslash` in math and `\textbackslash` in text. `\^` in math gives `\mathcircumflex`. `\%` creates a comment atom. `\{` creates a brace atom. | |
| Letters, digits | One character atom each; drawn italic (letters) by the math font rules. | One character atom each; drawn in the text font (upright). |
| Auto-correction | Runs before anything else when enabled in preferences (`lyxrc.autocorrection_math`; rules from `lib/autocorrect`). | Same. |

Related small constructs:

- **Special characters** (`InsetMathSpecialChar.cpp`): `{ } & $ # % _` plus the named `\mathcircumflex`, `\textasciicircum`, `\textasciitilde`, `\textbackslash`. Written as backslash + name (+ pending space for multi-letter names). `\mathcircumflex` is not standard LaTeX: a definition is injected into the preamble (`\newcommand{\mathcircumflex}[0]{\mbox{\^{}}}`).
- **Comment** (`InsetMathComment.cpp`): one cell, written as `%` + content + newline. Created by `\%`.

---

## 5. Catalogue of special constructs

### 5.1 Table

"Pkg" is the feature each construct requests in `validate()`; "-" means LaTeX kernel. Cell order is the internal order; LaTeX order is shown in the form column.

| Construct (source `InsetMath*.cpp`) | LaTeX form | Cells | Pkg | Editing notes |
|---|---|---|---|---|
| Font | `\mathbf{..}` etc. | 1 | amssymb for `\mathbb`/`\mathfrak`; mathrsfs for `\mathscr` (unless unicode-math); dsfont for `\mathds`; amstext for `\text*`; tipa; mhchem | Mode from the symbol table (4.1). Writer closes a pending mode wrapper before a font command that would otherwise nest pointlessly. |
| FontOld | `{\bf ..}` | 1 | - | Legacy; parse and display only. |
| Box | `\mbox{..}`; also `\tag{..}`, `\tag*{..}` use the same class | 1 | amsmath for tag | Text mode. |
| FBox | `\fbox{..}` | 1 | - | Text mode, framed. |
| Makebox | `\framebox[w][p]{..}`, `\makebox[w][p]{..}` | 3 | - | Optional cells shown as bracketed fields in front. |
| Boxed | `\boxed{..}` | 1 | amsmath | Math mode, framed. |
| EnsureMath | `\ensuremath{..}` | 1 | - | Math island in text. |
| SpecialChar | `\{ \} \& \$ \# \% \_` ... | 0 | mathcircumflex snippet for that one | 4.3 |
| Comment | `%..` newline | 1 | - | 4.3 |
| Space | see 5.2 | 0 | amsmath for `\negmedspace`, `\negthickspace` | Space key cycles; click opens settings dialog; own context menu. |
| Big | `\bigl(`, `\Biggr\rangle`, ... | 0 | whatever the delimiter symbol needs (e.g. stmaryrd for `\llbracket`) | 5.3 |
| Phantom | `\phantom{} \vphantom{} \hphantom{} \smash{} \smash[t]{} \smash[b]{} \mathclap{} \mathllap{} \mathrlap{}` | 1 | amsmath for `\smash[t/b]`; mathtools for the three laps | Content is visible while editing, with arrow markers indicating which dimension is kept. Toolbar names `smasht`/`smashb` are LyX-only aliases. `\protect` in fragile contexts. |
| Color | `\textcolor{c}{..}` (new style) or `{\color{c} ..}` (old style); `\normalcolor` | 1 | color/xcolor chosen from the colour name | Old-style switches reset math-class spacing, so the writer wraps first/last atoms in `\mathrel{}`/`\mathbin{}`... to preserve spacing. |
| Cancel | `\cancel{} \bcancel{} \xcancel{}` | 1 | cancel | Strike lines drawn over the content. |
| Cancelto | `\cancelto{value}{expr}` | 2 (0 = expr, 1 = value) | cancel | Up/down moves between expression and value. |
| Sideset | `\sideset{_{bl}^{tl}}{_{br}^{tr}}{nucleus}` | 3 to 5 | amsmath | Cell 0 is the nucleus. Variants: `sideset` (scripts on both sides, 5 cells), `sidesetr` (script pair right, single free cell left), `sidesetl` (mirror), `sidesetn` (one free cell each side). The last three names exist only for the palette. Custom left/right/up/down traversal. |
| Substack | `\substack{a\\b}` | grid, 1 column x n rows | amsmath | Column add/delete, vertical lines and left/right alignment disabled. Enter adds a row. |
| Cases | `\begin{cases} a & b \\ ... \end{cases}` | grid, 2 columns x n rows, left-aligned | amsmath | Column count fixed; no vertical lines. |
| Split (also aligned, alignedat, gathered, lgathered, rgathered, inner align) | `\begin{split}..\end{split}` etc. | grid | amsmath; mathtools for l/rgathered | Optional `[t]`/`[b]` vertical alignment (not for split); `alignedat` writes its `{n}` argument as (columns+1)/2; gathered cannot gain columns; alignment per column not changeable. Menu inserts aligned/alignedat/split and immediately appends a column so there are two. If the first cell begins with `[`, an empty `[]` is emitted to protect it. |
| AMSArray | `\begin{matrix}`, `pmatrix`, `bmatrix`, `Bmatrix`, `vmatrix`, `Vmatrix`, `smallmatrix`; also `CD` | grid m x n | amsmath (amscd for CD) | Fences drawn by the editor to match. No alignment or line controls. |
| Array (`InsetMathArray`) | `\begin{array}[v]{cols}` | grid m x n | - (amsmath only in special cases) | Full column alignment string, vertical alignment, horizontal and vertical rules via tabular-feature commands. |
| Matrix (`InsetMathMatrix`) | - | - | - | Not a user construct: a fenced-array wrapper created only when sending formulas to computer algebra systems. |
| XArrow | `\xrightarrow[below]{above}` and 14 siblings (`xleftarrow`, `xRightarrow`, `xLeftarrow`, `xleftrightarrow`, `xLeftrightarrow`, `xhookrightarrow`, `xhookleftarrow`, `xrightharpoonup/down`, `xleftharpoonup/down`, `xrightleftharpoons`, `xleftrightharpoons`, `xmapsto`) | 2 (0 = above, 1 = below) | amsmath for the first two, mathtools for the rest | The optional below cell is written only when non-empty. Arrow stretches to the wider cell. |
| Stackrel | `\stackrel[below]{above}{base}` | 2 or 3 (0 = base, 1 = above, 2 = below) | `stackrel` package only for the 3-cell form | `stackrelthree` is the palette name of the 3-cell variant. Cursor enters the base first. |
| Overset / Underset | `\overset{top}{base}`, `\underset{bottom}{base}` | 2 (0 = base, 1 = annotation) | amsmath (and `aligned-overset` when first in an aligned cell, via `InsetMathGrid`) | Cursor enters the base first. |
| Dots | `\ldots \cdots \vdots \ddots \iddots`; AMS semantic `\dotsb \dotsc \dotsi \dotsm \dotso`; `\dots` | 0 | amsmath for the semantic ones; mathdots for `\iddots` | Drawn as three dots along the appropriate direction. |
| Lim, ExFunc, ExInt, Diff | - | - | - | Not user constructs: recognised structures (limit, function application, definite integral/sum, derivative) built by `MathExtern.cpp` only for Maple/Maxima/Mathematica/Octave export. Not written to LaTeX. |
| Ref | `\ref{label}`, `\eqref`, `\pageref`, `\vref`, `\vpageref`, `\prettyref`, formatted, `\nameref`, cleveref/zref variants | 3 (label + 2 option cells) | amsmath for eqref; varioref, prettyref, refstyle, cleveref, zref-*, nameref as needed | Own context menu; Ctrl+click jumps to the label. Document-only. |
| Textsize | `{\small ..}` etc. | 1 | - | Text mode (4.1). |
| Size | `{\displaystyle ..}`, `\textstyle`, `\scriptstyle`, `\scriptscriptstyle` | 1 | - | Inserted by `math-size`; wraps the selection; changes the layout style of its content. |
| Class | `\mathbin{} \mathrel{} \mathop{} \mathord{} \mathpunct{} \mathopen{} \mathclose{} \mathinner{}` | 1 | - | Overrides the spacing class of its content; `\mathop` accepts `\limits`/`\nolimits`. |
| Kern | `\kern<len>`, `\mkern<len>` | 0 | - | Invisible horizontal shift; used mostly inside symbol definitions. Parsed, not offered in the UI. |

### 5.2 Spaces and how they cycle

`InsetMathSpace.cpp` has a table of 22 kinds. `incSpace` advances cyclically to the next entry that is visible and whose on-screen width differs from the current one (custom-length entries always qualify). Starting from the default thin space this yields:

`\,` -> `\:` -> `\;` -> `\quad` -> `\qquad` -> `\hfill` -> `\hspace*{1em}` -> `\hspace{1em}` -> `\ ` (normal space) -> `\!` -> `\negmedspace` -> `\negthickspace` -> back to `\,`

(The long names `\thinspace`, `\medspace`, `\thickspace`, `\negthinspace`, `\enskip`, `\enspace`, the protected space `~` and `\hspace*{\fill}` exist and are parsed/selectable from the menu, but are skipped by the cycle because they have the same width as a neighbour. A custom length defaults to 1 em when first reached.)

Gestures: `math-space` (Ctrl+Space, or Alt+M Space) inserts a thin space; pressing Space right after a spacing atom cycles it; clicking a space opens its settings dialog; right-click shows the space context menu (section 8). Positive spaces are drawn as a small bracket, negative ones in a different colour. LaTeX: backslash + name, `{length}` appended for the custom kinds, a pending blank after alphabetic names.

### 5.3 Big delimiters

`InsetMathBig.cpp`: a single atom combining a size command and a delimiter, with no content cell and no pairing - `\bigl( ... \bigr)` is two independent atoms. Size commands: `big bigl bigm bigr`, `Big...`, `bigg...`, `Bigg...` (and hidden `biggg`/`Biggg` families for Lucida). Valid delimiters (`isBigInsetDelim`): `( ) [ ] \{ \} \lbrace \rbrace | / \slash \| \vert \Vert ' < > \\ \backslash \langle \rangle \lceil \rceil \lfloor \rfloor \llbracket \rrbracket \downarrow \Downarrow \uparrow \Uparrow \updownarrow \Updownarrow` and the empty delimiter.

Typing: after `\bigl` (still in command-entry mode) the next character, if a valid one-character delimiter, completes the atom directly (`interpretChar`); multi-character delimiters are handled when the following command is committed (`interpretString`). The `math-bigdelim` command inserts left and right atoms around the selection (section 9.1).

### 5.4 Hull behaviour relevant to a single-equation editor

`InsetMathHull.cpp`:

- Types: none, simple (inline `$..$`), equation (`\[..\]` or numbered `equation`), eqnarray, align, alignat, xalignat, xxalignat, flalign, gather, multline, plus an internal regexp type.
- **Display versus inline** is a pure function of the type: none/simple/regexp are inline; everything else is display (own line, vertical margins, centred or indented, DISPLAY style instead of TEXT style in `metrics`). `math-display` (Ctrl+Shift+M) toggles simple <-> equation.
- **`math-mutate <type>`** (`mutate`) walks a chain `none <-> simple <-> equation <-> eqnarray <-> align-family <-> gather/multline`, using eqnarray as the hub: equation -> eqnarray splits at the first relation into three columns; equation -> align splits into two; multi-row -> single row glues all cells; align-family <-> gather/multline changes the column count. Numbering and labels are preserved where the target supports them; xxalignat forces unnumbered. The cursor is kept at the same row/column when it still exists.
- **Enter** in a simple or equation hull mutates it to align (or eqnarray when amsmath is set to "never") and adds a row - the "just press Enter to get a multi-line formula" convenience.
- **Numbering**: `math-number-toggle` flips all rows (multline: only the last row); `math-number-line-toggle` flips the current row; un-numbering deletes the row's label. `label-insert` opens the label dialog with a default prefix `eq:`. Rows write `\label{..}` and `\nonumber` / `\notag` (not for multline).
- AMS-ness (`ams()`): the align/gather/multline families always need amsmath; other types need it only if some row uses `\notag`.

For a LaTeXiT-like tool the relevant subset is: inline / display / align (multi-row) switching, no numbering, no labels.

---

## 6. Package and preamble derivation

### 6.1 Mechanism

1. **Collection.** Before export (and for each preview preamble) LyX runs `validate(LaTeXFeatures&)` over the whole document tree. Each construct calls `features.require("name")`; nests then validate their cells. Symbols and decorations require whatever their `lib/symbols` entry names in the last column (`InsetMathSymbol::validate`, `InsetMathDecoration::validate`, `InsetMathBig::validate` via `validate_math_word`). Macro instances require the symbol-table requirement of a built-in macro, and validate a user macro's *definition* as well as its arguments, guarding against recursion with a set of active names (`InsetMathMacro::validate`).
2. **The `requires` column of `lib/symbols`.** A feature name, a comma-separated list (all needed, e.g. `wasysym,amstext,lyxmathsym`), or alternatives separated by `|` (any one, e.g. `esint|amsmath`). The pseudo-value `hiddensymbol` means "no requirement, and do not offer in completion". When a symbol is declared with a font and no explicit requirement, the font implies one: msa/msb -> amssymb, wasy -> wasysym, mathscr -> mathrsfs, mathds -> dsfont (`MathFactory.cpp:initSymbols`). Symbols placed inside `iffont ... else ... endif` blocks must carry the same requirement in both branches so output never depends on installed screen fonts.
3. **Alternatives.** `LaTeXFeatures::resolveAlternatives`: for `a|b`, if one alternative is already required by something else use it; otherwise require the first one that is installed; otherwise the first.
4. **Per-document switches.** Eleven packages have a three-state setting - auto / always / never (`BufferParams::auto_packages`, `use_package`): aligned-overset, amsmath, amssymb, cancel, esint, mathdots, mathtools, mhchem, stackrel, stmaryrd, undertilde.
   - auto: load only if required by content (the default);
   - always: `BufferParams::validate` requires it unconditionally;
   - never: the `\usepackage` line is suppressed even though the feature is required (`LaTeXFeatures::getPackages`, `loadAMSPackages`). Content is not rewritten, so the user must supply the commands another way. "Never" for amsmath also changes editor behaviour: Enter in an equation creates an eqnarray instead of align.
5. **Emission** (`LaTeXFeatures::getPackages`, `loadAMSPackages`, `getMacros`): a package is written only if `mustProvide(name)` = required and not already provided by the document class or the selected fonts (`isProvided`; e.g. a math font package that itself provides amssymb symbols). Simple features are a plain `\usepackage{name}`; the order of the rest is fixed by known interactions (6.3). Some features are not packages but preamble snippets (`lyxmathsym`, `mathcircumflex`, `binom`).

### 6.2 Feature table (math-related)

| Triggered by | Feature / package |
|---|---|
| align, alignat, flalign, gather, multline hulls; `\notag`; `\boxed`; `\tag`; cases; split/aligned/alignedat/gathered; substack; sideset; overset/underset; matrix environments; `\dfrac \tfrac \cfrac`; `\dbinom \tbinom`; `\smash[t]`/`\smash[b]`; `\negmedspace`/`\negthickspace`; `\xleftarrow`/`\xrightarrow`; `\dotsb` etc.; `\eqref`; 15 symbol-table entries | amsmath |
| `\binom` | internal `binom` feature: nothing if amsmath is loaded, otherwise a fallback definition via `\choose` |
| `\text` and all `\textxx` font commands in math | amstext (not loaded separately when amsmath is) |
| `\boldsymbol` / `\bm` | amsbsy (covered by amsmath) / bm |
| `\mathbb`, `\mathfrak`, every msa/msb-font symbol (the "extended" palettes) | amssymb |
| `\mathscr` | mathrsfs (skipped under unicode-math) |
| `\mathds` | dsfont |
| `\cancel \bcancel \xcancel \cancelto` | cancel |
| `\mathclap \mathllap \mathrlap`; extensible arrows other than the two amsmath ones; `\lgathered`/`\rgathered`; `\shortintertext`; the colon relations (`\coloneqq`, `\vcentcolon`, `\dblcolon` ...) | mathtools |
| 3-argument `\stackrel` | stackrel |
| `\overset`/`\underset` first in an aligned cell | aligned-overset |
| `\iddots` | mathdots |
| `\utilde` | undertilde |
| about 100 symbols (`\llbracket`, `\boxbar`, `\varoplus`, `\mapsfrom`, `\bigsqcap` ...) | stmaryrd |
| wasy-font symbols (astronomy, music, `\varint`, `\varoint` ...) | wasysym (many also need amstext + the `lyxmathsym` wrapper because they are text-mode glyphs) |
| `\oint`-style special integrals, the `*op` limit variants (22 entries + 12 defs) | esint |
| `\int \iint \iiint \iiiint` | `esint|amsmath` (either) |
| `\nicefrac`, `\unitfrac`, unit constructs | units |
| `\ce`, `\cf` | mhchem (loaded with `version=3`) |
| `\textipa` | tipa |
| colours | color or xcolor |
| macro definitions with optional arguments | xargs |
| CD diagrams, xymatrix, Feynman diagrams | amscd, xy, feyn |
| reference styles | varioref, prettyref, refstyle, cleveref, zref-*, nameref |
| `\mathcircumflex`; text-mode symbols used in math | injected definitions (`mathcircumflex`, `lyxmathsym`) |

### 6.3 Conflicts and ordering (`LaTeXFeatures::getPackages`)

- The AMS block (amsmath, then amsbsy/amstext only if amsmath is absent, amsthm, amssymb) is emitted first, and is skipped entirely with non-TeX fonts (unicode-math) or newtxmath, which provide the symbols themselves.
- cancel, accents, mathdots, yhmath, stmaryrd, stackrel, aligned-overset, undertilde are emitted **after** amsmath (several patch amsmath internals).
- mhchem is emitted before esint and before anything that redefines amsmath commands, because mhchem itself loads amsmath.
- **Integrals: esint versus amsmath versus wasysym.** All three define `\iint` and friends with different glyphs. Rules: (a) the four plain multiple integrals carry the alternative requirement `esint|amsmath`, so they are satisfied by whichever is already needed, preferring esint when installed; (b) no integral other than `\varint`/`\varoint` requires wasysym, deliberately, because wasysym's integrals do not match the standard ones; (c) wasysym is loaded only if integrals are not in play (`esint` not required) or esint is allowed - because esint, loaded last, redefines every integral consistently; (d) esint is emitted after amsmath, mhchem and wasysym so its definitions win.
- On screen, when the esint font is unavailable the same commands are emulated from other fonts and kerns, with identical requirements, so the editor display never changes the LaTeX output.

### 6.4 `lib/math_conflicts` - what it really is

This file is **not** about package conflicts. It lists, per hull type, commands that must not be used there: `\intertext` and `\shortintertext` are listed under `[simple]`, `[equation]`, `[eqnarray]` and `[multline]` (rules also apply to starred variants). It is read by `MathFactory.cpp:initConflictList` and consulted by `InsetMathHull::insetAllowed`, which disables inserting those constructs in the listed environments (so the corresponding `math-insert` is greyed out and typing the command is refused by `macroModeClose`). For a single-equation editor this generalises to a small "construct x environment" validity table.

### 6.5 Recommendation for the Rust editor

Keep one static table `command -> requirement expression` (single, all-of, any-of), compute the union over the formula tree including the bodies of used macros, resolve any-of against what is already required, and emit packages in a fixed order: amsmath, amssymb, mathtools, cancel, stmaryrd, mathdots, stackrel, undertilde, mhchem, wasysym (only without integrals or with esint), esint last. Expose the result as an editable "auto preamble" with per-package auto/always/never, and let a user preamble override it. For a LaTeXiT-like tool, always loading amsmath + amssymb is a reasonable default.

---

## 7. Palette organisation (`lib/ui/stdtoolbars.inc`)

### 7.1 Structure

Two toolbars, both "auto" by default (shown while the cursor is in a formula) with on/off/auto choices:

**Toolbar `math`** (main strip): toggle display mode | subscript, superscript, square root, n-th root, fraction, sum, integral, product | `( )`, `[ ]`, `{ }` delimiters around the selection, Delimiters dialog | Matrix dialog, cases, append row, append column, delete row, delete column | toggle for the math-panels toolbar.

**Toolbar `math_panels`**: six text popup menus followed by fourteen icon palettes, in this order: Math spacings (`space`), Styles & classes (`style`), Fractions (`frac-square`), Functions (`functions`), Fonts (`font`), Text (`math-texts`), Frame decorations (`latex_deco`), Big operators (`latex_varsz`), Miscellaneous (`latex_misc`), Greek (`latex_greek`), Arrows (`latex_arrow`), Arrows (extended) (`latex_ams_arrows`), Operators (`latex_bop`), Operators (extended) (`latex_ams_ops`), Relations (`latex_brel`), Relations (extended) (`latex_ams_rel`), Negative relations (extended) (`latex_ams_nrel`), Dots (`latex_dots`), Delimiters (fixed size) (`latex_delim`), Miscellaneous (extended) (`latex_ams_misc`). A `sqrt-square` list (sqrt, root) is defined but not attached.

Mechanics: every entry is `math-insert <command>` (or `math-size` for the four styles). Icons are image files named after the command; tooltips are the command name; an entry is greyed out only when the construct is not allowed in the current environment (`InsetMathHull::getStatus` -> `insetAllowed`, section 6.4) or the mode is wrong - a package set to "never" does not disable its palette entries. Both toolbars are declared `auto,math,bottom` in `lib/ui/default.ui`. Icon palettes are grids that can be torn off into floating windows. With a selection, a construct with cells wraps the selection (first cell), which makes the decoration, font and fraction palettes act as "apply to selection". A third toolbar, `mathmacrotemplate`, appears only inside a macro definition and holds the nine arity commands of section 1.2.

"Extended" in a palette title means "needs packages beyond the kernel" (amssymb, stmaryrd, wasysym, mathtools) - a useful split for a UI that wants to show which entries cost a package.

### 7.2 Entries

Entries are listed in file order, which is the on-screen grid order. Names are LaTeX command names exactly as passed to `math-insert`; a few are LyX-only aliases (`\smasht`, `\smashb`, `\sidesetr`, `\sidesetl`, `\sidesetn`, `\stackrelthree`, `\cfracleft`, `\cfracright`, `\unitone`, `\unittwo`, `\unitfracthree`, and the `...op` integral variants meaning "with limits above and below"). Entries with two tokens insert a font command with content (for example `\mathbb N`).

#### `latex_greek` - "Greek" (51 entries)

`\alpha \beta \gamma \delta \epsilon \varepsilon \zeta \eta \theta \vartheta \iota \kappa \lambda \mu \nu \xi \pi \varpi \rho \varrho \sigma \varsigma \tau \upsilon \phi \varphi \chi \psi \omega \Gamma \Delta \Theta \Lambda \Xi \Pi \Sigma \Upsilon \Phi \Psi \Omega \varGamma \varDelta \varTheta \varLambda \varXi \varPi \varSigma \varUpsilon \varPhi \varPsi \varOmega`

#### `latex_bop` - "Operators" (33 entries)

`\pm \cap \diamond \oplus \mp \cup \bigtriangleup \ominus \times \uplus \bigtriangledown \otimes \div \sqcap \triangleright \oslash \cdot \sqcup \triangleleft \odot \star \ast \vee \amalg \bigcirc \setminus \wedge \dagger \circ \bullet \wr \ddagger \smallint`

#### `latex_ams_ops` - "Operators (extended)" (68 entries)

`\dotplus \smallsetminus \Cap \Cup \barwedge \veebar \doublebarwedge \boxminus \boxtimes \boxdot \boxplus \boxast \boxbar \boxslash \boxbslash \boxcircle \boxbox \boxempty \divideontimes \ltimes \rtimes \leftthreetimes \rightthreetimes \curlywedge \curlyvee \circleddash \circledast \circledcirc \centerdot \intercal \implies \impliedby \bigcurlyvee \bigcurlywedge \bigsqcap \bigbox \bigparallel \biginterleave \bignplus \nplus \Yup \Ydown \Yleft \Yright \obar \obslash \ocircle \olessthan \ogreaterthan \ovee \owedge \varcurlyvee \varcurlywedge \vartimes \varotimes \varoast \varobar \varodot \varoslash \varobslash \varocircle \varoplus \varominus \varovee \varowedge \varolessthan \varogreaterthan \varbigcirc`

#### `latex_brel` - "Relations" (40 entries)

`\leq \geq \equiv \models \prec \succ \sim \perp \preceq \succeq \simeq \mid \ll \gg \asymp \parallel \subset \supset \approx \smile \subseteq \supseteq \cong \frown \sqsubseteq \sqsupseteq \doteq \neq \in \ni \propto \notin \vdash \dashv \bowtie \iff \not \land \lor \lnot`

#### `latex_ams_rel` - "Relations (extended)" (115 entries)

`\leqq \geqq \leqslant \geqslant \eqslantless \eqslantgtr \eqsim \lesssim \gtrsim \apprge \apprle \lessapprox \gtrapprox \approxeq \triangleq \lessdot \gtrdot \lll \ggg \lessgtr \gtrless \lesseqgtr \gtreqless \lesseqqgtr \gtreqqless \eqcirc \circeq \thicksim \thickapprox \backsim \backsimeq \subseteqq \supseteqq \Subset \Supset \sqsubset \sqsupset \preccurlyeq \succcurlyeq \curlyeqprec \curlyeqsucc \precsim \succsim \precapprox \succapprox \vartriangleleft \vartriangleright \trianglelefteq \trianglerighteq \bumpeq \Bumpeq \doteqdot \risingdotseq \fallingdotseq \vDash \Vvdash \Vdash \shortmid \shortparallel \smallsmile \smallfrown \blacktriangleleft \blacktriangleright \because \therefore \wasytherefore \backepsilon \varpropto \between \pitchfork \trianglelefteqslant \trianglerighteqslant \inplus \niplus \subsetplus \supsetplus \subsetpluseq \supsetpluseq \minuso \baro \sslash \bbslash \moo \merge \invneg \lbag \rbag \interleave \leftslice \rightslice \oblong \talloblong \fatsemi \fatslash \fatbslash \ldotp \cdotp \colon \dblcolon \vcentcolon \colonapprox \Colonapprox \coloneq \Coloneq \coloneqq \Coloneqq \colonsim \Colonsim \eqcolon \Eqcolon \eqqcolon \Eqqcolon \wasypropto \logof \Join`

#### `latex_ams_nrel` - "Negative Relations (extended)" (56 entries)

`\nless \ngtr \nleq \ngeq \nleqslant \ngeqslant \nleqq \ngeqq \lneq \gneq \lneqq \gneqq \lvertneqq \gvertneqq \lnsim \gnsim \lnapprox \gnapprox \nprec \nsucc \npreceq \nsucceq \precneqq \succneqq \precnsim \succnsim \precnapprox \succnapprox \subsetneq \supsetneq \subsetneqq \supsetneqq \nsubseteq \nsubseteqq \nsupseteq \nsupseteqq \nvdash \nvDash \nVDash \nVdash \varsubsetneq \varsupsetneq \varsubsetneqq \varsupsetneqq \ntriangleleft \ntriangleright \ntrianglelefteq \ntrianglerighteq \ncong \nsim \nmid \nshortmid \nparallel \nshortparallel \ntrianglelefteqslant \ntrianglerighteqslant`

#### `latex_arrow` - "Arrows" (31 entries)

`\leftarrow \rightarrow \downarrow \uparrow \updownarrow \leftrightarrow \Leftarrow \Rightarrow \Downarrow \Uparrow \Updownarrow \Leftrightarrow \Longleftrightarrow \Longleftarrow \Longrightarrow \longleftrightarrow \longleftarrow \longrightarrow \leftharpoondown \rightharpoondown \mapsto \longmapsto \nwarrow \nearrow \leftharpoonup \rightharpoonup \hookleftarrow \hookrightarrow \swarrow \searrow \rightleftharpoons`

#### `latex_ams_arrows` - "Arrows (extended)" (61 entries)

`\dashleftarrow \dashrightarrow \leftleftarrows \leftrightarrows \rightrightarrows \rightleftarrows \Lleftarrow \Rrightarrow \twoheadleftarrow \twoheadrightarrow \leftarrowtail \rightarrowtail \looparrowleft \looparrowright \curvearrowleft \curvearrowright \circlearrowleft \circlearrowright \Lsh \Rsh \upuparrows \downdownarrows \upharpoonleft \upharpoonright \downharpoonleft \downharpoonright \leftrightharpoons \rightleftharpoons \rightsquigarrow \leftrightsquigarrow \nleftarrow \nrightarrow \nleftrightarrow \nLeftarrow \nRightarrow \nLeftrightarrow \multimap \shortleftarrow \shortrightarrow \shortuparrow \shortdownarrow \leftrightarroweq \curlyveedownarrow \curlyveeuparrow \nnwarrow \nnearrow \sswarrow \ssearrow \curlywedgeuparrow \curlywedgedownarrow \leftrightarrowtriangle \leftarrowtriangle \rightarrowtriangle \Mapsto \mapsfrom \Mapsfrom \Longmapsto \longmapsfrom \Longmapsfrom \xleftarrow \xrightarrow`

#### `latex_varsz` - "Big Operators" (49 entries)

`\intop \int \iint \iintop \iiint \iiintop \iiiint \iiiintop \dotsint \dotsintop \idotsint \oint \ointop \oiint \oiintop \ointctrclockwiseop \ointctrclockwise \ointclockwiseop \ointclockwise \sqint \sqintop \sqiint \sqiintop \fint \fintop \landupint \landupintop \landdownint \landdownintop \varint \varoint \varoiint \varoiintop \varointclockwise \varointclockwiseop \varointctrclockwise \varointctrclockwiseop \sum \prod \coprod \bigsqcup \bigotimes \bigodot \bigoplus \bigcap \bigcup \biguplus \bigvee \bigwedge`

#### `latex_misc` - "Miscellaneous" (50 entries)

`\nabla \partial \infty \prime \ell \emptyset \exists \forall \imath \jmath \Re \Im \aleph \wp \hbar \angle \top \bot \Vert \neg \flat \natural \sharp \surd \lhook \rhook \triangle \diamondsuit \heartsuit \clubsuit \spadesuit \textrm \AA \textrm \O \mathcircumflex \_ \textdegree \mathdollar \mathparagraph \mathsection \mathrm T \mathbb N \mathbb Z \mathbb Q \mathbb R \mathbb C \mathbb H \mathcal F \mathcal L \mathcal H \mathcal O`

#### `latex_ams_misc` - "Miscellaneous (extended)" (130 entries)

`\digamma \varkappa \beth \daleth \gimel \ulcorner \urcorner \llcorner \lrcorner \hbar \hslash \vartriangle \triangledown \square \Square \CheckedBox \XBox \lozenge \wasylozenge \circledR \circledS \measuredangle \varangle \nexists \mho \Finv \Game \Bbbk \backprime \varnothing \blacktriangle \blacktriangledown \blacksquare \blacklozenge \bigstar \sphericalangle \complement \eth \diagup \diagdown \lightning \varcopyright \Bowtie \diameter \invdiameter \bell \hexagon \varhexagon \pentagon \octagon \smiley \blacksmiley \frownie \sun \leadsto \Circle \Leftcircle \Rightcircle \CIRCLE \LEFTCIRCLE \RIGHTCIRCLE \LEFTcircle \RIGHTcircle \leftturn \rightturn \AC \HF \VHF \photon \gluon \permil \cent \yen \hexstar \varhexstar \davidsstar \maltese \kreuz \ataribox \XBox \checked \checkmark \eighthnote \quarternote \halfnote \fullnote \twonotes \female \male \vernal \ascnode \descnode \fullmoon \newmoon \leftmoon \rightmoon \astrosun \mercury \venus \earth \mars \jupiter \saturn \uranus \neptune \pluto \aries \taurus \gemini \cancer \leo \virgo \libra \scorpio \sagittarius \capricornus \aquarius \pisces \APLbox \APLcomment \APLdown \APLdownarrowbox \APLinput \APLinv \APLleftarrowbox \APLlog \APLrightarrowbox \APLstar \APLup \APLuparrowbox`

#### `latex_dots` - "Dots" (5 entries)

`\ldots \cdots \vdots \ddots \iddots`

#### `latex_delim` - "Delimiters (fixed size)" (17 entries)

`\brokenvert \lfloor \rfloor \lceil \rceil \llbracket \rrbracket \llfloor \rrfloor \llceil \rrceil \Lbag \Rbag \llparenthesis \rrparenthesis \binampersand \bindnasrepma`

#### `latex_deco` - "Frame Decorations" (38 entries)

`\hat \tilde \bar \grave \dot \check \widehat \widetilde \utilde \vec \acute \ddot \dddot \ddddot \breve \mathring \overline \overbrace \overleftarrow \overrightarrow \overleftrightarrow \underline \underbrace \underleftarrow \underrightarrow \underleftrightarrow \cancel \bcancel \xcancel \cancelto \sideset \sidesetr \sidesetl \sidesetn \overset \underset \stackrel \stackrelthree`

#### `functions` - "Functions" (33 entries)

`\arccos \arcsin \arctan \arg \bmod \cos \cosh \cot \coth \csc \deg \det \dim \exp \gcd \hom \inf \ker \lg \lim \liminf \limsup \ln \log \max \min \sec \sin \sinh \sup \tan \tanh \Pr`

#### `space` - "Spacings" (15 entries)

`\, \: \; \quad \qquad \! \phantom \hphantom \vphantom \smash \smasht \smashb \mathllap \mathclap \mathrlap`

#### `style` - "Styles & Classes" (8 entries)

`\displaystyle \textstyle \scriptstyle \scriptscriptstyle \mathrel \mathbin \mathop \mathord`

#### `frac-square` - "Fractions" (14 entries)

`\frac \nicefrac \unitone \unittwo \unitfrac \unitfracthree \tfrac \dfrac \cfrac \cfracleft \cfracright \binom \tbinom \dbinom`

#### `font` - "Fonts" (11 entries)

`\mathrm \mathbf \boldsymbol \mathsf \mathit \mathtt \mathbb \mathds \mathfrak \mathcal \mathscr`

#### `math-texts` - "Text" (8 entries)

`\mbox \fbox \framebox \text \textrm \textnormal \intertext \shortintertext`

#### `sqrt-square` - "Roots" (2 entries)

`\sqrt \root`

Notes on composition:

- Greek: 29 lowercase including variants, 11 upright capitals, 11 italic capitals (`\var...`).
- Big operators: integrals come in pairs (side limits and `...op` stacked limits) - 37 integral entries - followed by 12 n-ary operators.
- Miscellaneous ends with ten "number set / script letter" shortcuts.
- Miscellaneous (extended) is a catch-all: AMS letters and shapes, then wasysym geometry, faces, electrical, currency, music, gender, astronomy and zodiac, then APL symbols.
- `\XBox` appears twice and `\hbar` appears in two palettes in the source.

---

## 8. Context menus inside a formula (`lib/ui/stdcontext.inc`)

Which menu appears is decided by the innermost object's `contextMenuName()`: the hull returns `context-math`; a space atom `context-mathspace`; a macro definition `context-math-macro-definition`; references `context-mathref`. No other math construct has its own menu - right-clicking anywhere else in a formula gives the hull menu. "Optional" entries are hidden when their command is disabled.

**`context-math`** (the formula menu):

1. Formula type: Inline Formula; Displayed Formula; Eqnarray Environment; AMS Environment > (align, alignat, flalign, gather, multline).
2. Numbering and labels (optional): Number Whole Formula; Number This Line; Equation Label...; Copy as Reference.
3. Clipboard (optional): Cut; Copy; Paste; Paste Recent >.
4. Insert > (`insert_math_context`): Array Environment (2x2); Cases Environment; Aligned Environment; AlignedAt Environment; Gathered Environment; Split Environment | Delimiters...; Matrix...; Macro.
5. Grid: Split Cell; Rows & Columns > (align left/center/right; valign top/middle/bottom; add/delete/copy row, move row up/down; the same for columns - `edit_tabular_features`); Add Line Above; Add Line Below; Delete Line Above; Delete Line Below | Add Line to Left; Add Line to Right; Delete Line to Left; Delete Line to Right.
6. Toolbars: Show Math Toolbar; Show Math-Panels Toolbar; Show Table Toolbar.
7. Use Computer Algebra System > Octave; Maxima; Mathematica | Maple (Simplify, Factor, Evalm, Evalf).

**`context-mathspace`**: Thin Space; Medium Space; Thick Space; Negative Thin Space; Negative Medium Space; Negative Thick Space; Half Quad Space (Enskip); Quad Space; Double Quad Space; Custom Length (sets `\hspace{1in}` and opens settings) | Settings...

**`context-math-macro-definition`**: Append Argument; Remove Last Argument | Make First Non-Optional Into Optional Argument; Make Last Optional Into Non-Optional Argument; Insert Optional Argument; Remove Optional Argument | Append Argument Eating From the Right; Append Optional Argument Eating From the Right; Remove Last Argument Spitting Out to the Right.

**`context-mathref`**: Next Cross-Reference or Label with the Same Target; Next Cross-Reference; Go to Label | reference style choices (plain, with parentheses, page, "on page", combined, formatted, textual, label only) | Settings...

Main-menu counterparts (`lib/ui/stdmenus.inc`):

- **Insert > Math** (`insert_math`): Inline Formula; Display Formula; Numbered Formula; Eqnarray; AMS align / alignat / flalign / gather / multline | Array Environment; Cases Environment; Aligned; AlignedAt; Gathered; Split | Delimiters...; Matrix...; Macro.
- **Edit > Math** (`edit_math`): Number Whole Formula; Number This Line; Change Limits Type > (Default, Display, Inline: `math-limits empty|limits|nolimits`); Macro Definition > (the nine arity commands) | Change Formula Type > (the eight types) | Text Properties > (Math Normal Font | Math Calligraphic, Formal Script, Fraktur, Roman, Sans Serif | Math Bold | Text Normal Font | Text Roman, Sans Serif, Typewriter | Text Bold, Medium | Text Italic, Small Caps, Slanted, Upright) | Use Computer Algebra System > | Split Cell | the eight line commands.

Missing from the LyX menus and worth adding in a new editor: construct-specific actions on right-click (change delimiter type or size, change matrix fence, change fraction kind, change font of the enclosing font inset, toggle limits on the operator under the pointer, fold/unfold macro, "copy as LaTeX").

---

## 9. Dialogs

### 9.1 Delimiter dialog (`GuiDelimiter.cpp`, `ui/DelimiterUi.ui`)

Layout: two icon lists side by side (left and right delimiter), a Size combo box, a "Keep matched" checkbox, a "Swap & Reverse" button, a read-only "TeX Code:" line, and OK / Apply / Close buttons.

- Choices, in order: `( ) { } [ ] \lceil \rceil \lfloor \rfloor \langle \rangle \llbracket \rrbracket \uparrow \updownarrow \Uparrow \Updownarrow \downarrow \Downarrow | \Vert / \backslash`, then "(None)". The right-hand list is built by mapping each left entry through the matching function, so row *i* on the right is the partner of row *i* on the left.
- Matching (`doMatch`): the bracket-like pairs map to each other, `/` pairs with `\backslash`, and every other symbol (arrows, bars) matches itself.
- "Keep matched" on: selecting in one list selects the partner in the other, and double-clicking/activating an item inserts and closes. Off: the two lists are independent, allowing things like `[0,1)` or a one-sided delimiter with "(None)".
- "Swap & Reverse" exchanges the two choices, mirroring each; it is enabled only when the current pair is not a matched pair.
- Size: Variable, big, Big, bigg, Bigg.
- The TeX Code line shows exactly what will be produced, e.g. `\left( \right)`, `\left. \right\rangle`, or `\bigl\langle \bigr\rangle` (an absent side is omitted in the fixed-size case).
- Insertion (`insert`): size "Variable" dispatches `math-delim L R`, creating **one** auto-sizing delimiter construct (LaTeX `\left..\right`, "None" becoming `.`) around the selection, cursor inside. Any other size dispatches `math-bigdelim sizeL L sizeR R`, creating **two independent** big-delimiter atoms (`\bigl`/`\bigr` family; section 5.3) before and after the selection; a "None" side is skipped. Apply inserts and leaves the dialog open.

### 9.2 Matrix dialog (`GuiMathMatrix.cpp`, `ui/MathMatrixUi.ui`)

Fields: Rows and Columns spin boxes (initially 5 x 5) linked to a visual grid widget that can be resized by dragging; Vertical alignment (Top / Middle / Bottom, default Middle); Horizontal alignment text field - one letter per column from `l`, `c`, `r`, optionally with `|` for rules, auto-filled with `c` repeated whenever the column count changes; Type (decoration) combo: None, `[x]`, `(x)`, `{x}`, `|x|`, `||x||`, small.

What OK inserts (`slotOK`):

| Decoration | Horizontal string | Result |
|---|---|---|
| None | any | `math-matrix cols rows valign halign`: a LaTeX `array` with the given vertical alignment and column spec. |
| bracket / paren / brace / bar / double bar / small | only `c` | `math-ams-matrix cols rows name`: an AMS `bmatrix` / `pmatrix` / `Bmatrix` / `vmatrix` / `Vmatrix` / `smallmatrix` of that size. |
| any decoration | contains `l`, `r` or `\|` | A **1 x 1** AMS matrix of the chosen kind, inside which the plain `array` with the custom column spec is inserted - the AMS environments cannot carry alignment or rules, so the fence comes from the AMS matrix and the layout from the nested array. |

Selecting any decoration disables the vertical-alignment combo and resets it to Middle. Invalid names fall back to plain `matrix`; sizes below 1 are clamped to 1. There is no input validation on the alignment string. Without the dialog, Insert > Math > Array Environment creates a 2 x 2 array; rows and columns are then added with the toolbar buttons or the Rows & Columns menu.

---

## 10. Priorities for a LaTeXiT-like single-equation editor

### Tier 1 - core of the product

1. **Real-LaTeX typeset pipeline** (section 2): snippet-keyed cache, derived preamble, MiKTeX compile, baseline from TeX depth, and - unlike LyX - visible errors with the log excerpt. Trigger on focus-leave and on explicit request; never while typing unless idle. This is also the export path (PDF/SVG/PNG), so it has to be solid.
2. **Package derivation** (section 6): requirement table per command, any-of resolution, fixed load order with esint last, auto/always/never, user preamble on top.
3. **Command entry with completion** (section 3): backslash mode, inline ghost text at about 200 ms, Tab = extend to the longest common prefix then finish, popup with rendered icons, space commits. Improve on LyX with shorter popup delay, fuzzy or usage-ranked ordering instead of code-point order, and showing the required package in the popup.
4. **Text mode in math** (section 4): `\text{}` via Ctrl+M, mode-sensitive space key and font shortcuts, automatic `\text` wrapping of text-only characters. Equations with words in them are extremely common.
5. **Space key semantics** (4.3, 5.2): space leaves the current sub-box; Ctrl+Space inserts a thin space; repeated space cycles widths.
6. **Core constructs** from the catalogue: font insets, `\text`/`\mbox`, auto-sizing delimiters plus the big-delimiter atoms, AMS matrices, cases, aligned/split, array, substack, overset/underset/stackrel, extensible arrows, phantoms/smash, boxed, dots, spaces, style (`\displaystyle`...) and class (`\mathrel`...) wrappers, colour.
7. **Palettes** (section 7): the twenty groups as listed, with the basic/extended split, tear-off or dockable panels, wrap-selection behaviour, and a search box (LyX lacks one).
8. **Display / inline / align switching and Enter-to-add-row** (5.4), without numbering.

### Tier 2 - polish that distinguishes a good editor

9. **Macro library with arity and optional arguments** (section 1): parse `\newcommand`/`\def`/`\newcommandx` from the user preamble, attach arguments by the LyX rules, write instances as calls, include only used definitions in the compile snippet.
10. **Expanded macro display with in-place argument editing** via argument proxies, default display for empty optionals, fold/unfold, recursion lock.
11. **Delimiter and matrix dialogs** (section 9), including the nested-array trick for aligned or ruled decorated matrices and unmatched pairs.
12. **Context menus** (section 8), extended with construct-specific actions.
13. cancel family, sideset, `\framebox`/`\makebox` with optional cells, `\cancelto`, mhchem `\ce`, custom-length `\hspace`, `\limits` toggling on operators and operator-class macros.
14. Zoom/theme-change invalidation with a one-second debounce; too-small-image detection as a "LaTeX produced nothing" signal.

### Tier 3 - defer or drop

- Equation numbering, labels, references (`InsetMathRef`), `\eqref`, hashed-label previews, `\theequation` injection.
- Position-dependent macro scope, redefinition tracking, greedy arity commands, document-wide instance fixing, the separate "LyX display" definition, the macro-template inset as a document object.
- eqnarray, alignat/xalignat/xxalignat/flalign, multline (keep parse + pass-through only); the `math_conflicts` table (intertext only matters in multi-row display environments).
- Computer-algebra integration and its helper insets (ExFunc, ExInt, Diff, Lim, Matrix).
- Old-style font switches, text-size commands, `\kern` as UI features (parse and round-trip only).
- Batch preview generation, the dv2dt PostScript-special page filter, the dvips/Ghostscript legacy path, PPM output, lilypond, Japanese/bxcjk handling.
- wasysym astronomy/music/APL and other exotic palette entries (ship the tables, hide behind an "extended" switch).
- Change-tracking and regexp-hull code paths.
