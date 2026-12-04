# Parity with LyX's equation editor

The goal is that someone used to LyX's math editor finds every key, command and behaviour here. This list comes from reading LyX 2.5's source (`lib/bind/math.bind`, `cua.bind`, `src/mathed/InsetMathNest.cpp`, `InsetMathGrid.cpp`, `InsetMathHull.cpp`, `lib/ui/*.inc`, `lib/symbols`) against miktexit, on 2026-12-03. It is not finished: the open items below are what stands between the editor and full parity.

Out of scope, as they belong to LyX's documents and not to one equation: references and labels, change tracking, instant preview, regular-expression mode, and the computer-algebra functions.

## Done

| LyX | Here |
| --- | --- |
| Alt+M f, s, r, x, e, u, i, y, p, 8, d, l, +, =, Space; accents; delimiters; Greek; formula type; add, delete, copy row and column | Same keys |
| Alt+M g Shift+I, Shift+J, Shift+Q | iota, epsilon, vartheta |
| Alt+M Shift+L then l, n, Space (`math-limits`) | Limits above and below, to the side, default |
| `math-limits` acts on the operator after the cursor, else before it, else the last in the cell | Same |
| Alt+M n, Ctrl+Alt+N (`math-number-toggle`) | Numbers on or off: `\[ \]` ↔ `equation`, `align*` ↔ `align` |
| Alt+M c s, Alt+M w s | Swap column, swap row |
| Alt+M backslash, Alt+M apostrophe | Grave accent, `\prime` |
| Alt+C b, c, e, r, s, u, m, Space | boldsymbol, mathbb, mathcal, mathrm, mathsf, underline, text, textnormal |
| Ctrl+E, Ctrl+U, Ctrl+Shift+P | `\mathcal`, `\underline`, `\mathtt` |
| Ctrl+K in a grid | Deletes the row |
| Ctrl+Insert, Shift+Insert, Shift+Delete | Copy, paste, cut |
| Space at the top level does nothing; after a space it widens it | Same, through `\,` `\:` `\;` `\quad` `\qquad` `\ ` `\!` `\negmedspace` `\negthickspace` |
| `\{` is a TeX group around the selection; `{` alone is the visible brace | Same |
| `\\` typed gives `\backslash`, `\^` gives `\mathcircumflex`, `\ ` the control space, `~` gives `\sim` | Same |
| `{` straight after a command without arguments opens a TeX group | Same |
| Ctrl+Enter: a one-line formula becomes `align`, split at its first relation; the line breaks at the cursor and what is right of it moves down | Same |
| Alt+M c a/e/z/x, Alt+M w a/e/z/x | Add and remove a line left or right of a column (arrays), above or below a row |
| Alt+M c l/m/r, Alt+M w t/m/b | Column alignment and vertical alignment of an array |
| Alt+M w i (`append-row`) adds an empty row; Ctrl+Enter breaks the line | Same |
| Delete at the end of a cell joins the next cell onto it, from the last column the next row; over an empty stretch the two rows become one; an empty one-cell structure is deleted | Same |
| Home and End: the cell, then the row, then the whole grid, then out of the structure | Same |
| Ctrl+M inside text gives math: an `\ensuremath`; `$…$` in text read from LaTeX is the same | Same |
| In `\text`: a second space in a row is dropped, `^` and `~` become `\textasciicircum` and `\textasciitilde`, and `\` starts a command, which goes into an `\ensuremath` | Same; `<`, `>` and `|` are also written by name, as TeX's text font needs |
| Ctrl+Left, Ctrl+Right move by a word: a run of one class and the operators, relations or punctuation next to it | Same |
| Ctrl+Alt+Home, Ctrl+Alt+End | First and last cell of the structure |
| Ctrl+L starts a command; Ctrl+Shift+V pastes; Ctrl+Alt+Space is a normal space | Same |
| Alt+M underscore | `\underbar` |
| Backspace at the front of a cell: that cell takes the structure's place, its other cells go | Same |
| Panels: fraction kinds and binomials, spaces and phantoms, styles and classes, all fonts, decorations | Dropdowns on the toolbar and in the Insert menu |
| Left and Right do not enter scripts; structures are deleted in two steps; Tab wraps to the first cell | Same |
| `\bigl(` … `\Biggr)` (`math-bigdelim`): the size command and its delimiter are one object | Same, typed or read from LaTeX |
| Delimiter dialog (`dialog-show mathdelimiter`): any pair, one side empty, growing or one of four fixed sizes | Insert › More delimiters › Any pair, any size… |
| Matrix dialog (`dialog-show mathmatrix`): rows, columns, kind, column alignment and lines, vertical alignment | Insert › Matrices › Any size and kind… |
| `\hline`, and `\|` in an array's column specification | Drawn; no keys to edit them yet (see below) |
| Macros from `\newcommand` and relatives | Read from the preamble, also `\def` with delimiters and `\let`; not editable in the formula (see below) |
| Symbols of `lib/symbols`: AMS, mathtools, esint, wasysym, stmaryrd, italic capital Greek, `\not` | 663 names; all but ten text and delimiter commands are typeset by TeX in a test (`crates/render/tests/symbols.rs`). stmaryrd, wasysym, esint, mathdots and gensymb are loaded only for a formula that uses them. What Latin Modern Math lacks is drawn from New Computer Modern Math or STIX Two Math when TeX has them, and as its name otherwise |

## Open

Sizes are rough: S a few hours, M a day or so, L several days.

### Keys and commands

| LyX | What is missing | Size |
| --- | --- | --- |
| Alt+M Shift+N (`math-number-line-toggle`) | Numbering one line of an align (`\nonumber`) | M |
| Alt+M o 1–9 | Macro argument placeholders | with macro editing |
| Ctrl+Shift+`*`, Ctrl+Shift+`_` | Unfold and fold a macro | with macro editing |
| Ctrl+I, Ctrl+Alt+I | Space settings on a space under the cursor | with the space dialog |
| `math-size` for text sizes | `\tiny` … `\Huge` | S |
| `math-mutate` | alignat and flalign from keys and menus; numbered variants | S |
| `cell-split` | Split a cell at the cursor | S |
| Font keys | In LyX they switch the font off again inside that font; here they only wrap | S |

### Behaviour

| LyX | Here | Size |
| --- | --- | --- |
| Space cycle also has `\hfill`, `\hspace*{}`, `\hspace{}` | Named spaces only | M |
| `\%` makes a comment | `\%` is the visible sign | S |
| `\#` then a digit is a macro argument | Not available | with macro editing |
| Starred names are kept when the starred form is known (`\tag*`, `\hspace*`) | The name ends at `*` | S |
| Text typed in math that only exists in text mode is wrapped in `\text` | Inserted as it is | M |
| Several grid cells can be selected together; a paste is spread over cells | A selection stays in one cell; a pasted grid is wrapped in `aligned` | L |
| Auto-correction (`lib/autocorrect`, off by default) | None | M |

### Toolbar, panels and menus

- Panels for text kinds (`\mbox`, `\fbox`, `\intertext`) and dots; `\nicefrac` and `\unitfrac` among the fractions.
- Edit › Math: numbering, a limits submenu, text properties, split cell.
- Insert › Math: array, alignedat, gathered, split.
- Context menu: a space's kind and length by right-click.

### Structures the editor has no cell-based support for

`\fbox`, `\framebox`, `\makebox`; `\cancelto`; `\color` and `\normalcolor`; comments; `\ensuremath`; `\kern`, `\mkern`, `\mspace`, `\hspace`, `\hfill`; `\lefteqn`; `\sideset`; `tabular`; `\tiny` … `\Huge`; XY-matrix, `Diagram` and `CD`.

Partly supported: decorations (`\underbar`, `\ddddot`, `\utilde`, `\underleftrightarrow`, `\uline`, `\uuline`, `\uwave` missing); fractions (`\nicefrac`, `\unitfrac`, `\cfracleft`, `\cfracright` missing); extensible arrows (2 of 15); phantoms and `\smash` variants, `\mathclap` family; three-argument `\stackrel`; fonts (`\mathds`, `\frak`, `\emph`); `lgathered`, `rgathered`; `\shortintertext`; per-line numbers and `\tag*`; array column alignment.

All of these survive unchanged when they appear in LaTeX typed or pasted: they are kept as written and typeset by TeX. What is missing is editing them as structures.

### Macros in the formula

LyX defines macros inside the document, shows them folded or unfolded, and edits their arguments (nine `math-macro-*-param` functions, the macro template toolbar). Here macros are defined in the preamble only. Size: L.

### Symbols

Of LyX's names outside the particle-physics macros, 80 have no entry, so they are typeset correctly but drawn as their name:

- stmaryrd signs Unicode has no character for (about 45): `\Ydown`, `\minuso`, `\nnearrow`, `\llfloor`, `\trianglelefteqslant`, …
- wasysym signs Unicode has no character for (about 17): `\HF`, `\octagon`, the APL characters, `\photon`, …; `\varint` and `\varoint`, which wasysym defines only when it may replace amsmath's integrals
- mathtools colons made of two signs (8): `\coloneq`, `\Eqqcolon`, `\colonapprox`, …; `\sqiint`, `\dotsint`, `\idotsint`
- building blocks: `\joinrel`, `\relbar`, `\Mapstochar`, `\arrownot`, …

LyX draws most of these by putting two glyphs over each other. Some entries here are the nearest Unicode sign, not the exact one (`\nleqslant` is drawn as ≰, `\varoplus` as ⊕). Size: S to M.

## Not compared yet

- Up and Down (`Cursor::upDownInMath`) against `vertical_target`.
- Whether every font key switches off when used inside its own font.
