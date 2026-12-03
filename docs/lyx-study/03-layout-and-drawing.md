# LyX math editor study 03: on-screen layout (metrics) and drawing

Scope: how LyX measures and paints formulas in the work area. All statements are derived from
reading the LyX sources under `lyx-src/`; locations are cited as `file:function`. Paths are relative
to `lyx-src/src/` unless they start with `lib/`. Numbers are pixels unless a unit is given.

Terminology used below:

- **inset**: a node of the formula tree (`InsetMath` subclass). An inset with editable children is a
  *nest* (`InsetMathNest`).
- **cell**: an editable horizontal list of atoms (`MathData`). A fraction has two cells, a matrix one
  per entry, and so on.
- **atom**: one element of a cell (a pointer to an inset).
- **baseline `y`**: every draw call receives the left edge `x` and the baseline `y` of the thing to
  draw. Screen y grows downward, so "raise by d" means `y - d`.

---

## 1. Architecture: two passes, a three-number box model, external caches

### 1.1 Dimension model

`Dimension.h` defines a box as three integers: `wid`, `asc` (extent above baseline), `des` (extent
below baseline); `height() = asc + des`. There is no depth-of-ink versus advance distinction, no
italic correction field, no glue, no shift. Everything is whole pixels.

Horizontal concatenation is `Dimension::operator+=` (`Dimension.cpp`): widths add, ascent and descent
take the maximum. That single operator is the entire "hbox" algorithm.

`Point` is an integer x/y pair with sanity clamping to +-1,000,000.

### 1.2 The two passes

| Pass | Entry point | Context object | What it does |
|---|---|---|---|
| metrics | `Inset::metrics(MetricsInfo&, Dimension&)`, `MathData::metrics` | `MetricsInfo` (holds a `MetricsBase`) | Computes the box of every inset and cell, top down for style/font, bottom up for sizes. Stores results in caches. |
| draw | `Inset::draw(PainterInfo&, x, y)`, `MathData::draw` | `PainterInfo` (holds a `MetricsBase` plus the `Painter`) | Re-derives the same font/style context, reads the cached boxes, paints, and records absolute screen positions. |

`MetricsBase` (`MetricsInfo.h`) is the shared state of both passes: the current `FontInfo` (family,
series, shape, size, **math style**, colour), `outer_font` (the font of the surrounding text, used
when a formula switches back to text mode), `fontname` (a string such as `mathnormal`, `mathbf`,
`text`; default `mathnormal`), `textwidth`, `macro_nesting`, and the stroke thicknesses.

The context is modified with scoped "changers" (`MetricsBase::changeFontSet`, `changeScript`,
`changeFrac`, `changeArray`, `changeEnsureMath`, `FontInfo::changeStyle`, `changeShape`,
`changeColor`). A changer saves the old value and restores it when it goes out of scope. **Every
inset must apply exactly the same changers in `metrics` and in `draw`**; this duplication is the main
structural cost of the design (see e.g. `InsetMathFrac::metrics` and `InsetMathFrac::draw`, which
repeat the style selection verbatim).

`PainterInfo` adds paint-only state: `selected`, `selected_left/right`, `background_color`,
`full_repaint`, `change` (change tracking), and `leftx`/`rightx` (the row's inner margins, used for
equation numbers). `PainterInfo::mathDraw` always paints left-to-right.

### 1.3 Caches

Nothing is stored in the tree nodes in principle; results go to per-view caches so that the same
document can be shown in two views with different zoom.

| Cache | Key | Value | Written | Read |
|---|---|---|---|---|
| `CoordCache::insets()` | inset pointer | `Geometry{pos, dim}` | dim in `MathRow::metrics`; pos in `MathRow::draw` | `Inset::dimension(bv)`, `xo/yo`, `covers`, cursor code |
| `CoordCache::cells()` | `MathData` pointer | `Geometry{pos, dim}` | dim in `MathData::metrics`; pos in `MathData::draw` / `setXY` | `MathData::dimension(bv)`, `xo/yo`, `dist` |
| `BufferView::math_rows_` | `MathData` pointer | the built `MathRow` (element list with spacing, plus caret dimension) | `MathData::metrics` via `setMathRow` | `MathData::draw`, `BufferView::caretPosAndDim` |

`Geometry` (`CoordCache.h`) offers `covers(x, y)` (point inside the box, inclusive) and
`squareDistance(x, y)` (squared distance from a point to the box, 0 if inside).

Positions are absolute screen coordinates and are only valid until the next redraw. A forced
`BufferView::updateMetrics` clears the coordinate cache and the math-row cache.

Despite the "no state in the tree" principle many insets keep small `mutable` fields computed in
`metrics` and consumed in `draw`: delimiter width `dw_` (`InsetMathDelim`), decoration offsets
`dh_/dw_/dy_` (`InsetMathDecoration`), kerning `kerning_` and axis shift `h_` (`InsetMathChar`,
`InsetMathSymbol`), `has_limits_` (`InsetMathScript`), script constants in `MathData`
(`minasc_`, `mindes_`, `slevel_`, `sshift_`), and grid row/column info. Several carry FIXME notes
that they should be per-view. A new design should either put these in the cached layout node or
recompute them.

One notable trick: an inset does not know about the inter-atom spacing that the row put around it.
`MathRow::metrics` stores the inset's width *including* the spacing; `MathRow::draw` temporarily
subtracts the spacing from the cached width while the inset draws itself (because insets read their
own cached width), then restores it. The source calls this "hackish".

### 1.4 Dead text-mode pass

`metricsT`/`drawT` are a character-cell renderer that the source itself labels dead or broken
(`MathData::drawT`). Ignore it.

---

## 2. Math styles and font sizes

### 2.1 The four styles

`FontEnums.h` defines `SCRIPTSCRIPT_STYLE=0, SCRIPT_STYLE=1, TEXT_STYLE=2, DISPLAY_STYLE=3` (the
numbers are what `\displaystyle` etc. carry in `lib/symbols`, "style 3/2/1/0"). The style is a field
of `FontInfo`, so it travels with the font. There are **no cramped variants**.

Size derivation (`FontInfo::realSize`, `GuiFontLoader.cpp:makeQFont`):

    point size = base size for the LaTeX size class  x  style factor  x  zoom / 100

| Style | Factor |
|---|---|
| display, text | 1.00 |
| script | 0.73 |
| scriptscript | 0.55 |

The result never goes below the "tiny" base size. Base sizes default to 5, 7, 8, 9, **10** (normal),
12, 14.4, 17.26, 20.74, 24.88 pt (`LyXRC.h`); default zoom is 150 %, default dpi 75.
The two factors are documented as an average of typical `\defaultscriptratio` /
`\defaultscriptscriptratio` values.

Display and text style use the same font object: the font cache indexes by style but maps display to
text (`GuiFontLoader.cpp:fontinfo_ptr`). Display style therefore differs from text style only in
*layout decisions*: big-operator glyph variant, limits placement, radical clearance, and what
`changeFrac` yields.

### 2.2 Style transitions

| Changer (`MetricsInfo.cpp`) | display | text | script | scriptscript |
|---|---|---|---|---|
| `changeScript` | script | script | scriptscript | scriptscript |
| `changeFrac` | text | script | scriptscript | scriptscript |
| `changeArray(false)` | text | unchanged | unchanged | unchanged |
| `changeArray(true)` (smallmatrix) | script | script | script | script |

### 2.3 Which construct uses which style for its parts

| Construct | Style of children | Source |
|---|---|---|
| Whole formula | display for display formulas, text for inline | `InsetMathHull::metrics` |
| Sub/superscript, limits | nucleus unchanged; scripts `changeScript` | `InsetMathScript::metrics` |
| `\frac`, `\over`, `\atop` | both cells `changeFrac` | `InsetMathFrac::metrics` |
| `\tfrac`, `\tbinom` | both cells forced to script | same |
| `\dfrac`, `\cfrac` (all three alignments), `\dbinom` | both cells forced to **display** | same |
| `\binom`, `\choose`, `\brace`, `\brack` | `changeFrac` | `InsetMathBinom::metrics` |
| `\nicefrac`, `\unitfrac` | both cells `changeScript` | `InsetMathFrac::metrics` |
| Root index of `\sqrt[n]{}` | forced scriptscript; radicand unchanged | `InsetMathRoot.cpp:mathed_root_metrics` |
| `\overset`, `\underset`, `\stackrel` | base unchanged; the attached cell(s) `changeScript` | `InsetMathOverset::metrics` etc. |
| Extensible arrows | both labels `changeScript` | `InsetMathXArrow::metrics` |
| `array`, `substack` | `changeArray(false)` | `InsetMathArray::metrics`, `InsetMathSubstack::metrics` |
| AMS matrices | `changeArray(small)` | `InsetMathAMSArray::metrics` |
| `cases`, `split`, `aligned` | unchanged | `InsetMathCases::metrics`, `InsetMathSplit::metrics` |
| `\displaystyle` ... | forced to the named style | `InsetMathSize::metrics` |
| Delimiters, decorations, boxes, phantoms, cancel | unchanged | respective files |
| `\tiny`...`\Huge` in math mode | no visual effect; only recorded in `outer_font` so that nested text picks it up | `MetricsBase::changeFontSize`, `InsetMathTextsize` |

Note the `\dfrac` behaviour: TeX would set the numerator and denominator in text style; LyX sets them
in display style, which only matters for nested operators and limits since the font is the same.

### 2.4 Units

`MetricsBase::inPixels` converts a `Length`. For `mu` it uses the em of the symbol-family font *in the
current style* (so mu shrinks in scripts); for any other unit it resets the style to text first.
An em is the font's pixel size (`GuiFontMetrics::em`). `Length::inInch`: 1 mu = em/18, 1 ex =
0.4305 em.

`mathed_mu`, `mathed_thinmuskip` (3 mu), `mathed_medmuskip` (4 mu), `mathed_thickmuskip` (5 mu) are
in `MathSupport.cpp`. No stretch or shrink.

### 2.5 Stroke thickness

`MetricsBase` constructor: solid line thickness is 1 below 200 % zoom and `(zoom + 150) / 200`
(integer division) from 200 % on, i.e. 1 px up to 249 %, 2 px from 250 %, 3 px from 450 %. Fraction
bars, radicals, delimiters, decorations and cancel strokes all use this value. Grid lines, box frames,
markers and placeholders are always 1 px.

---

## 3. Fonts

### 3.1 Named font sets

`MathSupport.cpp` holds a table `fontinfos[]` mapping a font name to (family, series, shape, colour);
any field can be "inherit". `augmentFont(font, name)` overlays the non-inherited fields. The colour
doubles as a mode flag: entries with the math colour are math fonts (`isMathFont`), entries with the
foreground colour are text fonts (`isTextFont`).

| Name | Family | Series | Shape | Mode |
|---|---|---|---|---|
| `mathnormal` | roman | medium | italic | math |
| `mathrm` | roman | inherit | upright | math |
| `mathbf` | inherit | bold | inherit | math |
| `mathit` | inherit | inherit | italic | math |
| `mathsf` | sans | inherit | inherit | math |
| `mathtt` | typewriter | inherit | inherit | math |
| `mathcal` | cmsy | inherit | inherit | math |
| `mathfrak`, `eufrak` | eufm | inherit | inherit | math |
| `mathbb`, `msb` | msbm | inherit | inherit | math |
| `mathds` | dsrom | inherit | inherit | math |
| `mathscr` | rsfs | inherit | inherit | math |
| `cmr`, `cmm`, `cmsy`, `cmex`, `msa`, `stmry`, `wasy`, `esint` | the TeX font of that name | inherit | inherit | math |
| `text`, `textnormal`, `textrm`, `textbf`, `textit`, `textsf`, `texttt`, `textsc`, `textsl`, `textup`, `textmd` | as named, mostly inherit | | | text |
| `lyxtex` | inherit | inherit | upright | LaTeX colour (dark red) |
| `lyxblacktext` | roman | medium | upright | text colour |
| `lyxsymbol`, `lyxboldsymbol` | X11 "symbol" | -, bold | inherit | math |
| `lyxfakebb`, `lyxfakecal`, `lyxfakefrak` | typewriter bold upright; sans medium italic; roman bold italic | | | math |

Important consequence: **ordinary letters and digits are not drawn with Computer Modern**. "roman",
"sans" and "typewriter" are the user's configured screen fonts (`GuiFontLoader.cpp:makeQFont`). Only
symbols, calligraphic, fraktur, blackboard and script letters come from the bundled TeX fonts.

`MetricsBase::changeFontSet(name)`: when either the old or the new set is a math font the font is
first reset (to a sane roman/medium/upright default, or to `outer_font` when the new set is a text
font), then augmented. Size and math style are preserved (size comes from `outer_font` when going
from math to text). A colour the user set explicitly survives the switch. `\emph` toggles upright and
italic.

`changeEnsureMath(mode)` switches to `mathnormal` when a math-only construct appears inside a text
font, and to `textnormal` for a text-only construct inside math. Almost every math inset calls it
first in both passes.

### 3.2 Bundled fonts and how they are loaded

`lib/fonts/` ships twelve TrueType fonts: `cmex10`, `cmmi10`, `cmr10`, `cmsy10`, `dsrom10`,
`esint10`, `eufm10`, `msam10`, `msbm10`, `rsfs10`, `stmary10`, `wasy10`. Per `lib/fonts/README` the
CM/AMS ones are BaKoMa fonts with a few glyphs additionally mapped to other code points (8728 -> 183,
196 -> 127) because the original positions are unusable; the others were converted from Type 1.

`FontLoader` constructor registers each file as an application font. `symbolFont` then looks the
family up three ways: with style name "LyX" (the bundled variant), with no style, and with a
capitalised family name; font merging is disabled so that a missing glyph is not silently taken from
another font. `FontLoader::available(font)` caches whether a symbol family could be found; it always
answers false for non-symbol families and, on macOS, for the "symbol" family.

Glyphs are addressed by **raw code position in the TeX font**, passed through the Unicode text API
as if it were a character (`GuiPainter::text` comment). Code points 9, 10, 12, 13 cannot be shown
(`FontLoader::canBeDisplayed`), hence the remapped copies.

### 3.3 Symbol table and fallback chain

`lib/symbols` lines have the form *name, font, glyph code (optionally `text|display`), fallback code
in the X symbol font, math class, XML entity, required package*. Examples of the facts encoded there:
`alpha` is glyph 174 of cmm, class ord; `Gamma` is glyph 161 of cmr, class "mathalpha"; `sum` is
glyph 80 of cmex with display variant 88, class op; `intop` is glyph 1/2 of esint; `int` is a macro
`\intop\nolimits`; `sin` uses font `lyxblacktext` with class `func`, `lim` class `funclim`.
`iffont X ... else ... endif` blocks select alternative definitions depending on availability.

`MathFactory.cpp:initSymbols` resolves each symbol once at start-up:

1. class `func`, `funclim`, `special`: the drawn string is the command name itself.
2. else, if the TeX font is available and the code is displayable: draw that glyph; remember the
   display variant if given.
3. else, if a fallback code exists and the X "symbol" font is available: use it (`lyxsymbol` for
   cmex symbols, `lyxboldsymbol` otherwise).
4. else, if the command has a Unicode equivalent: draw that character in `mathnormal`.
5. else: draw the command name in `lyxtex` (upright, dark red).

Separately, `augmentFont` replaces `mathfrak` and `mathcal` by the fake fonts on first use if eufm or
cmsy is missing; `isMathFontAvailable` does the same for `eufrak`.

### 3.4 Shape rules for individual glyphs

| Glyph | Rule | Source |
|---|---|---|
| ASCII letters and Unicode math-alphabetic characters in `mathnormal` | roman italic | `InsetMathChar::metrics`, `slanted()` |
| Digits and any other non-letter in `mathnormal` | same roman font forced upright; no kerning | same |
| `* - : + = < >` typed as characters, in a math font | replaced by symbols `ast`, `lyxminus` (cmsy 161), `ordinarycolon`, `lyxplus`, `lyxeqrel` (cmr), `lyxlt`, `lyxgt` (cmm); gives CM-consistent shapes and the symbol's math class | `InsetMathChar.cpp:makeSubstitute` |
| Non-ASCII Unicode symbol characters | drawn in the current font, upright unless math-alphabetic; inside bb/ds/frak/cal/scr the font is switched back to `mathnormal` | `InsetMathChar::metrics` |
| Lower-case Greek | cmmi glyph, hence italic | `lib/symbols` |
| Upper-case Greek | cmr glyph, hence upright; inside `\mathit` switched to cmmi; inside `\mathbf` drawn twice, 1 px apart, as fake bold | `MathSupport.cpp:mathedSymbolDim`, `mathedSymbolDraw` |
| Operator names (`\sin`, `\lim`) | command name in upright roman, text colour (not the math colour) | `lib/symbols`, `lyxblacktext` |
| Any symbol inside bb/ds/frak/cal/scr whose own font is cmr | font is *not* changed, so it picks the alphabet | `mathedSymbolDim` |
| `\boldsymbol` | contents drawn twice with a 1 px offset; width + 1 | `InsetMathBoldSymbol::draw` |
| Unknown commands | name in red (`lyxtex` colour) or black | `InsetMathUnknown::draw` |
| Multi-character number/string insets | measured and drawn as one string in the current font | `InsetMathNumber`, `InsetMathString` |

### 3.5 Glyph metrics as mathed sees them (`GuiFontMetrics.cpp`)

- `ascent(c)` / `descent(c)`: from the glyph's ink bounding box (top negated; bottom + 1).
- `maxAscent()` / `maxDescent()`: font ascent; font descent + 1.
- `width(c)`: horizontal advance. `width(string)` for a **single character in a math font** is
  `max(right ink edge, advance)`, and stays 0 for zero-width glyphs such as `\not`. The comment
  explains why: some operators (the esint integrals) have an advance that ends in the middle of the
  glyph, so the box is widened to the ink and the subscript is pulled back via negative kerning.
- `lbearing(c)`, `rbearing(c)`: left bearing; right ink edge measured from the origin.
- `xHeight()`: top of the ink of `x`. `em()`: pixel size. `lineWidth()`.
- `italicSlope()`: from the font's `post` table italic angle; 19 degrees is assumed when the table is
  missing or says 0 for an italic font.

Helpers in `MathSupport.cpp`: `mathed_string_dim` (width of the string; ascent/descent = max over
the characters' ink), `mathed_char_kerning` = `max(0, rbearing - width)` (an italic-correction
estimate), `mathed_char_slope` (the italic slope, but only for letters in `mathnormal`),
`math_font_max_dim`, `mathed_font_em`, `mathed_font_x_height`.

**Axis height** (`MathSupport.cpp:axis_height`): ink ascent of the hyphen character in the
`mathnormal` font, minus 1. There is no font parameter table; this is the only "axis".

---

## 4. Atom classes and spacing

### 4.1 Classes

`MathClass.h`: ORD, OP, BIN, REL, OPEN, CLOSE, PUNCT, INNER, plus UNKNOWN (no participation in
spacing). Where classes come from:

| Atom | Class | Source |
|---|---|---|
| Symbol | from `lib/symbols` (mathord, mathalpha -> ORD, mathop, mathbin, mathrel, mathopen, mathclose, mathpunct, mathinner); `func`/`funclim` -> OP | `InsetMathSymbol::mathClass` |
| Typed character | substitute symbol's class if substituted; `,` `;` PUNCT; `(` `[` OPEN; `)` `]` `!` `?` CLOSE; everything else ORD | `InsetMathChar::mathClass` |
| Fraction family | INNER, except nicefrac/unitfrac/unit which are ORD | `InsetMathFrac::mathClass` |
| Script inset | class of the **last** atom of its nucleus (documented as a hack) | `InsetMathScript::mathClass` |
| `\bigl`, `\bigm`, `\bigr`, `\big` | OPEN, REL, CLOSE, ORD | `InsetMathBig::mathClass` |
| `\overbrace`, `\underbrace` | OP (so that scripts become limits) | `InsetMathDecoration::mathClass` |
| `\stackrel` | REL | `InsetMathStackrel::mathClass` |
| `\mathbin{...}` etc. | the named class | `InsetMathClass` |
| A cell as a whole | the common class of its atoms, else ORD | `MathData::mathClass` |

### 4.2 Row assembly (`MathRow.cpp:MathRow` constructor)

1. Push a dummy OPEN element.
2. Each atom appends itself (`InsetMath::addToMathRow`): one INSET element with its class and marker
   type. Macros in normal display mode are **linearised**: they append BEGIN, the elements of their
   expansion, END, so that spacing works across macro boundaries (`InsetMathMacro::addToMathRow`).
   Selection boundaries inside the cell are inserted as BEGIN_SEL / END_SEL elements
   (`MathData::addToMathRow`); so are input-method pre-edit characters.
3. If nothing was added, push a BOX element (the empty-cell placeholder), class ORD.
4. Push a dummy CLOSE element.
5. Only when the current font is a math font: apply the BIN demotion, then the spacing table.
6. Reserve marker margins (section 7.2).
7. Spacing that landed on the dummies is transferred to the first and last real elements.

Because of the dummy OPEN/CLOSE, a leading `-` is demoted to ORD and no space appears at either end
of a cell.

**BIN demotion** (`MathClass.cpp:update_class`, TeXbook App. G rules 5 and 6 merged): a BIN becomes
ORD if the previous classed element is BIN, OP, OPEN, PUNCT or REL, or the next one is CLOSE, PUNCT or
REL. Elements of class UNKNOWN are skipped when looking for neighbours.

### 4.3 Spacing table (`MathClass.cpp:pair_spc`, TeXbook p. 170)

Row = left atom, column = right atom. 0 none, 1 thin (3 mu), 2 medium (4 mu), 3 thick (5 mu).
Parenthesised entries are suppressed (become 0) in script and scriptscript style. `-` marks pairs
that cannot occur after BIN demotion.

| left \ right | ORD | OP | BIN | REL | OPEN | CLOSE | PUNCT | INNER |
|---|---|---|---|---|---|---|---|---|
| **ORD** | 0 | 1 | (2) | (3) | 0 | 0 | 0 | (1) |
| **OP** | 1 | 1 | - | (3) | 0 | 0 | 0 | (1) |
| **BIN** | (2) | (2) | - | - | (2) | - | - | (2) |
| **REL** | (3) | (3) | - | 0 | (3) | 0 | 0 | (3) |
| **OPEN** | 0 | 0 | - | 0 | 0 | 0 | 0 | 0 |
| **CLOSE** | 0 | 1 | (2) | (3) | 0 | 0 | 0 | (1) |
| **PUNCT** | (1) | (1) | - | (1) | (1) | (1) | (1) | (1) |
| **INNER** | (1) | 1 | (2) | (3) | (1) | 0 | (1) | (1) |

Only ORD-OP, OP-ORD, OP-OP, CLOSE-OP and INNER-OP thin spaces survive in scripts.

The space is measured with the font current at that point (so it scales with style) and is **split**:
`spc / 2` goes to the left element's `after`, the remainder to the right element's `before`
(`MathRow` constructor). The split matters for hit-testing and selection: the boundary between two
atoms lies in the middle of the gap.

### 4.4 Row metrics and drawing (`MathRow::metrics`, `MathRow::draw`)

Each INSET element: measure the inset, add `before + after` to its width, cache it; accumulate with
`+=`. BEGIN/END elements contribute only their padding but collect the dimension of the enclosed
macro and of macro-argument cells so those get cache entries too. A BOX measures as the letter `I`.
Inline-completion text is appended in `mathnormal`.

Drawing walks the elements left to right at one baseline, drawing each inset at `x + before`.

### 4.5 Cell metrics (`MathData::metrics`)

After the row is measured the cell enforces a minimum height. The `tight` flag (default true):

- tight: ascent at least the font's x-height. Used for ordinary cells (fraction parts, radicands,
  non-limit scripts).
- not tight: ascent at least the font max ascent and descent at least the font max descent. Used for
  grid cells, the body of `\left...\right`, limit scripts and root indices.

The cell also computes four script-positioning constants from the current font, with `xasc` = the
x-height, or 2/3 of the ascent of `I` if the x-height is not smaller than that:

| Constant | Value | Meaning |
|---|---|---|
| `minasc` | `xasc` | minimum superscript raise |
| `mindes` | `3 * xasc / 4` | minimum subscript drop |
| `slevel` | `4 * xasc / 5` | highest allowed top of a subscript |
| `sshift` | `xasc / 4` | basic shift |

Finally it records the caret dimension for this cell (section 8.2).

### 4.6 Kerning between a nucleus and its scripts

`InsetMath::kerning()` is a per-atom signed number consumed only by `InsetMathScript`; a cell's
kerning is that of its last classed element (`MathRow::kerning`). Font and macro insets forward the
kerning of their contents.

- Letter in `mathnormal`, `mathscr`, `mathcal` (`InsetMathChar::metrics`): the width is first
  increased by any negative left bearing (the glyph is drawn shifted right by the same amount, "cmmi
  has almost no left bearing: simulate this"), then by the italic correction estimate; kerning is
  set to **minus** that correction. Effect: the superscript sits after the full slanted glyph, the
  subscript is pulled left under the overhang. The source cites App. G rule 17 and notes that fonts
  with a non-zero interword space would need run-level handling which is not implemented.
- Symbol (`InsetMathSymbol::metrics`): kerning is minus the estimate for its last glyph. The
  integral signs rely on this.
- Characters in other math fonts: positive kerning, which moves the superscript right instead.
- Non-ASCII Unicode symbols: negative.

There is no pair kerning between adjacent atoms; each character is a separate atom.

---

## 5. Layout rules per construct

Notation: `dim0`, `dim1` are the cached boxes of cell 0 and 1; `a`, `d`, `w`, `h` ascent, descent,
width, height; `t` the solid line thickness; `ax` the axis height; integer division throughout.

### 5.1 Characters and symbols

Characters: section 3.4 and 4.6.

Symbols (`InsetMathSymbol::metrics`): box of the glyph string in the symbol's font, choosing the
display variant in display style (`MathSupport.cpp:mathedSymbol`). Then, only for real glyphs:

- class OP: shift so that the glyph is vertically centred on the axis: `h_ = ax + (d - a) / 2`,
  ascent += `h_`, descent -= `h_`, drawn at `y - h_` (App. G rule 13).
- wasy font: `h_ = 4 * d / 5` (a correction for that font's metrics).

Limits default (`InsetMathSymbol::defaultLimits`): an OP symbol takes limits in display style unless
it is a plain `func`; `funclim` ones do. `\int`-style macros carry an explicit `\nolimits`.

### 5.2 Fractions with a bar or stacked (`InsetMathFrac::metrics`/`draw`)

Applies to `\frac`, `\dfrac`, `\tfrac`, `\cfrac` (centre/left/right), `\over`, `\atop`. `ax` is taken
in the **outer** font before the style change.

- width = `max(w0, w1) + 2`
- ascent = `h0 + ax/2 + ax`; descent = `max(0, h1 + ax/2 - ax + t)`
- bar: from `x` to `x + width` at `y - ax`, thickness `t`, current font colour; omitted for `\atop`
- numerator baseline: `y - d0 - ax/2 - ax` (its bottom is `ax/2` above the bar line)
- denominator baseline: `y + a1 + ax/2 - ax + t` (its top is `ax/2 + t` below the bar line)
- horizontal: both centred on `x + width/2`; `\cfrac[l]` puts the numerator at `x + 1`, `\cfrac[r]`
  at `x + width - w0 - 2`; the denominator is always centred.

The clearance `ax/2` is called "arbitrary" in the source, which points to App. G rules 15a-e for the
real algorithm. The bar is the full box width, so the fraction has only a 1 px overhang each side.

### 5.3 Binomials (`InsetMathBinom`)

- ascent = `h0 + 1 + ax/2 + ax`; descent = `max(0, h1 + 1 + ax/2 - ax)`
- delimiter width `dw = clamp(height / 5, 6, 15)`; width = `max(w0, w1) + 2 * dw + 4`
- cells centred, baselines as for a fraction but without `t`
- delimiters are stroke-drawn over the full box height: `(` `)`, or `{` `}` for `\brace`,
  `[` `]` for `\brack`.

### 5.4 Slashed fractions and units

`\nicefrac`, `\unitfrac` (`InsetMathFrac`, kinds NICEFRAC/UNITFRAC): both parts in script style;
`dy` = ink ascent of `M` in the current font minus that in script style (so the top of the numerator
aligns with cap height). Numerator at `x + 1`, baseline `y - dy`; the slash glyph at
`x + 1 + w0 - 2 mu`; denominator at baseline `y`, after `slash width - 3 mu`. Width =
`w0 + w1 + 2 + slash width - 3 mu`. `\unitfrac` forces upright shape; its optional value cell comes
first followed by a 4 px gap. `\unit`: value, 4 px, unit in upright shape, + 1.

### 5.5 Sub/superscripts and limits (`InsetMathScript`)

Cells: nucleus (0) and one or two scripts. Scripts are measured in `changeScript` style, tight unless
they are limits.

**Limits or not** (`hasLimits`): decided by the last atom of the nucleus. If it has an explicit
`\limits`/`\nolimits` that wins; otherwise its `defaultLimits(display style?)`.

Nucleus values `na`, `nd`, `nw`; an empty nucleus counts as ascent 5, descent 0, width 2 and is shown
as a `.` while being edited. `nker` is the nucleus kerning.

*Side scripts* (`dy01`). Let `isCharBox` be true when the last nucleus atom is a single character, an
ord/alpha symbol, or a font inset containing only those (`MathSupport.cpp:isAlphaSymbol`). Constants
`minasc`, `mindes`, `slevel`, `sshift` come from the nucleus cell (section 4.5).

- Subscript drop below the baseline:
  `des = max( isCharBox ? 0 : nd + sshift,  down.asc - slevel,  mindes )`
- Superscript raise above the baseline:
  `asc = max( isCharBox ? 0 : na - up.mindes,  up.des + sshift,  minasc )`
  (`up.mindes` is the constant of the superscript cell, i.e. in the script font.)
- If both exist and the gap between them is too small - with `gap = asc - up.des - down.asc`, when
  `gap + des <= 2` - then `newdes = 2 - gap`; if the superscript bottom is below `slevel`
  (`k = slevel - asc + up.des > 0`), raise the superscript by `k` and reduce `newdes` by `k`; finally
  `des = max(des, newdes)`. This guarantees at least 2 px between the scripts, preferring to push
  the superscript up first.
- The raise is never less than 5 px (`dy1`).
- Horizontal: subscript at `x + nw + min(nker, 0)`, superscript at `x + nw + max(nker, 0)`.
- Width = `nw + max( max(nker,0) + up.w,  min(nker,0) + down.w )`.

*Limits*:

- lower baseline `y + nd + 2 + down.asc`; upper baseline `y - (na + 2 + up.des)` (again at least 5)
- width = max of the three widths; nucleus and both limits centred in it.

Total ascent = `max(na, raise + up.asc)`; descent = `max(nd, drop + down.des)`.

`\sideset` (`InsetMathSideset`) uses the same vertical algorithm for scripts on both sides.

### 5.6 Radicals (`InsetMathRoot.cpp:mathed_root_metrics`, `mathed_draw_root`)

Shared by `\sqrt` and `\sqrt[n]`. With `em` the font pixel size:

- sign width `w = 9 * em / 10`; hook height `hk = 5 * em / 10`
- clearance: `phi` = x-height in display style, else `t`; `space_above = (t + phi/4) + t + t`
  (gap, rule thickness, room above the rule; modelled on App. G rule 11)
- ascent = `max(index.asc + (d - a)/2,  a + space_above) + 1`
- descent = `max(index.des - (d - a)/2,  d)`
- width = `max(index.w + 3*w/8,  w) + radicand.w`

Drawing, with `A`, `D` the whole box's ascent/descent and `wl = width - radicand.w`:

- radicand at `x + wl`, baseline `y`
- overbar: horizontal line from `x + wl` to `x + width` at `y - A + 2t`, thickness `t`
- sign: one 4-point polyline, thickness `t`, through
  `(x+wl, y-A+2t+1)`, `(x+wl-w/2, y+D)`, `(x+wl-w+hk/4, y+D-hk)`, `(x+wl-w, y+D-hk+hk/4)`
- index: scriptscript style, at `x + wl - 3*w/8 - index.w`, baseline `y + (D - A)/2`
  (i.e. sitting on the vertical middle of the box; the source calls the placement arbitrary).

### 5.7 `\left ... \right` (`InsetMathDelim`)

The body is measured not tight. Let `I` be the box of the letter `I` in the current font and
`h0 = (I.asc + I.des) / 2` - a stand-in for the axis.

- `a0 = max(body.asc, I.asc) - h0`; `d0 = max(body.des, I.des) + h0`; `m = max(a0, d0)`
- ascent = `m + h0`; descent = `m - h0` -> the box is **symmetric about the line `h0` above the
  baseline**, and at least as tall as `I`
- delimiter width `dw = clamp(body.height / 5, 4, 8)`
- width = `body.w + 2 * dw + 2 * thin`
- drawing: left delimiter strokes in the box `(x + thin/2, top, dw, height)`, body at
  `x + dw + thin`, right delimiter in `(x + width - dw - thin/2, top, dw, height)`.

Both delimiters are stroke tables (section 6). The null delimiter `.` is drawn as a dashed vertical
line in the cursor colour so that it stays visible while editing.

### 5.8 `\big` family (`InsetMathBig`)

Size index: `big` 0, `Big` 1, `bigg` 2, `Bigg` 3 (and non-standard `biggg` 4, `Biggg` 5); factor
`f = (index + 1) * 0.3`. With `h` = ink ascent of `I`:

- width 6; ascent = `h + f * h`; descent = `f * h`
- drawn as strokes in a box 4 px wide at `x + 1` over the full height.

Since they are stroked they have a fixed width regardless of size.

### 5.9 Accents and wide decorations (`InsetMathDecoration`)

With `l1` = one zoom-scaled pixel and `l2 = width('x') - l1`: decoration height `dh` and narrow
decoration width `dw` are both `l2`.

- above: decoration box top at `y - a - dh - l1`; ascent += `dh + l1`
- below (`under*`, `utilde`, `uline`, `uuline`, `uwave`): box top at `y + d + l1`; descent +=
  `dh + l2`
- *wide* decorations (over/underline, over/underbrace, over/under arrows, `widehat`, `widetilde`,
  `uline`, `uuline`, `uwave`, `undertilde`): box spans the full content width, height `dh`; the
  stroke shape is simply stretched.
- *narrow* accents (`hat`, `tilde`, `bar`, `vec`, `dot`, `ddot`, `check`, `breve`, `acute`, `grave`,
  `mathring`): box of width `dw` centred over the content and then shifted right by a skew
  heuristic: if the first atom is a character, use its kerning; if that is 0, use
  `content ascent x italic slope` (non-zero only for letters in `mathnormal`).

`\overbrace`/`\underbrace` are class OP with limits by default, so an attached script becomes the
label above/below the brace.

### 5.10 Font, size, class, colour wrappers

`InsetMathFont`, `InsetMathFontOld` (`\rm`, `\cal`, ... chosen as `math*` or `text*` by current mode),
`InsetMathSize`, `InsetMathClass`, `InsetMathColor`, `InsetMathEnsureMath`: apply one changer and
delegate to the single cell; box = cell box. They contribute no padding.

### 5.11 Spaces and kerns

`InsetMathSpace`: **fixed pixel widths**, not scaled by font, style or zoom: thin 6, medium 8,
thick 10, enskip/enspace 10, quad 20, qquad 40, hfill 80, normal and protected space 10; negative
spaces have the same absolute widths (they occupy positive width on screen). Custom `\hspace` uses
the converted length (absolute value). Ascent 4, descent 0. Drawn as a small three-sided bracket
3 px tall opening upward, from `x + 1` to `x + w - 1` at the baseline: math colour for positive, red
(LaTeX colour) for negative, "special" blue for custom lengths. Two internal 2 px spaces are
invisible.

`InsetMathKern`: zero height, width = converted length (may be negative), draws nothing.

### 5.12 Braces, boxes, phantoms, cancel

- `InsetMathBrace` (a TeX group shown explicitly): literal `{` and `}` characters, upright, in the
  LaTeX colour, on both sides; box = content plus two brace widths, height at least that of the brace.
- `InsetMathBox` (`\mbox`, `\text`...): switches to the `text` font set; no padding; no markers.
- `\fbox`, `\boxed`: content + 3 px on all four sides; 1 px rectangle inset by 1 px in the foreground
  colour; `\fbox` is text mode, `\boxed` math mode.
- `\makebox`/`\framebox`: the two optional arguments are shown inline in square brackets before the
  content.
- `InsetMathPhantom`: box = content box. Content is drawn (in the "special" colour when it would be
  invisible in print), then overlaid with double-headed arrows in the added-space colour: vertical
  through the centre for `\vphantom`, horizontal for `\hphantom`, both for `\phantom`, inward arrows
  for `\mathclap` etc. Arrow head size 4.
- `InsetMathCancel`: box = content; corner-to-corner line(s) of thickness `t` in the current colour:
  `\cancel` bottom-left to top-right, `\bcancel` the other diagonal, `\xcancel` both.
- `\cancelto`: the diagonal arrow overshoots 8 px up and right; the target value sits at the arrow
  tip; width = `w0 + w1 + 10`.

### 5.13 Stacked constructs

| Construct | Width | Ascent | Descent | Attached baseline |
|---|---|---|---|---|
| `\overset` | `max + 4` | `a0 + h1 + 4` | `d0` | `y - a0 - d1 - 1` |
| `\underset` | `max + 4` | `a0` | `d0 + h1 + 4` | `y + d0 + a1 + 1` |
| `\stackrel` (optional lower arg) | `max + 4` | `a0 + h1 + 4` | `d0` or `d0 + h2 + d2 + 1` | as the two above |
| x-arrows | `max + 10` | `h0 + 10` | `h1` | upper `y - 10`, lower `y + h1` |

All parts are centred horizontally. For x-arrows the arrow itself is a stroke table stretched over
the box `(x, y - 7, width, 5)`.

### 5.14 Dots (`InsetMathDots`)

Box of the letter `X`. The three dots are filled ellipses from a stroke table drawn in the box
`(x + 1, y - dh, width - 2, ascent)`: `dh = 0` for baseline dots, `ascent / 2` for centred dots
(`\cdots`, `\dotsb`, `\dotsm`, `\dotsi`), `ascent` for vertical and diagonal dots.

### 5.15 Grids (`InsetMathGrid`)

Base constants (virtual, `InsetMathGrid.cpp`): `colsep` 6, `rowsep` 6, `hlinesep` 3, `vlinesep` 3,
`border` 1; left/right margin 0. **All fixed pixels**, independent of font size and zoom.

Algorithm (`InsetMathGrid::metrics`):

1. Measure every cell, not tight, so each row is at least a full font line high.
2. Row ascent/descent = max over the row's cells.
3. Baseline offsets: row 0 at 0; each next row at
   `previous offset + previous descent + extra row skip + rowsep + (rules above this row) * hlinesep + this ascent`.
4. Vertical alignment of the whole grid: `t` keeps row 0 on the outer baseline; `b` puts the last
   row there; the default `c` subtracts half of the last row's offset, i.e. **the outer baseline is
   midway between the first and last row baselines** (not the math axis).
5. Column width = max cell width (multi-column cells handled separately by widening their last
   column if needed).
6. Column x offsets: column 0 at `border + (rules left of it) * vlinesep`; each next at
   `previous offset + previous width + column extra space + colsep + (rules) * vlinesep`.
7. Width = last offset + last width + trailing rules + `border` + margins.
   Ascent = `-offset(row 0) + asc(row 0) + top rules * hlinesep + border`.
   Descent = `offset(last) + des(last) + bottom rules * hlinesep + border + 1`.

A cell is drawn at its column offset plus an alignment shift inside the column: `l` none, `c` half
the slack, `r` all of it (`cellXOffset`). Rules are 1 px lines in the foreground colour, centred in
the separation between rows/columns (`hLineVOffset`, `vLineHOffset`).

Subclass parameters:

| Grid | Margins L/R | Separations | Extra column space | Alignment | Decoration |
|---|---|---|---|---|---|
| `array`, `tabular` | 4 / 2 | base | 0 | per column spec | rules |
| AMS `matrix` family | 6 / 6 | base | 0 | centred | delimiters as strokes 5 px wide at `x + 1` and `x + width - 8`, full height: none, `()`, `[]`, `{}`, single, double bars |
| `smallmatrix` | 3 / 3 | rowsep 0, colsep 3, border 0; script style | 0 | centred | none |
| `cases` | 8 / 0 | base | 20 after each column | left, left | `{` stroke 6 px wide at `x + 1`, full height |
| `substack` | 0 / 0 | base | 0 | centred | drawn 1 px to the right |
| `split`, `aligned` | 0 | base | as `align` | alternating right/left | - |
| `gathered` | 0 | base | 0 | centre (`l`/`r` variants) | - |
| xy-matrix, diagram | 0 | 10 / 10 | 0 | centred | - |
| formula hull | 0 (border 0 when inline) | base | see 5.16 | see 5.16 | - |

### 5.16 The formula itself (`InsetMathHull`)

The outermost inset is a grid: 1x1 for inline and `equation`, several rows/columns for the AMS
environments.

- Font set: `mathnormal`; style display or text; colour "math".
- Column alignment (`InsetMathGrid::colAlign`, `InsetMathHull::displayColAlign`): `eqnarray` r, c, l;
  `align` family alternating r, l; `multline` first row left, last row right, others centred;
  `gather`/`equation` centred (left when the document indents formulas).
- Extra space after a column (`InsetMathGrid::colSpace`): `eqnarray` 5 after every column; after each
  odd column: `align` 20, `alignat` 0, `xalignat` 40, `xxalignat`/`flalign` 60.
- 2 px are added to the width for the corner markers and the grid is drawn at `x + 1`.
- Display formulas add a top and bottom margin of 6 zoom-scaled pixels each
  (`zoomedPixels(6)`; stands in for `\abovedisplayskip`).
- An inline formula keeps the grid's rule "descent + 1" and, because grid cells are not tight, is
  always at least one text line high.

---

## 6. Stroke-drawn shapes (`MathSupport.cpp:mathed_draw_deco`)

Delimiters, accents, braces, arrows and dots are not glyphs. They are small vector programs scaled
into a target rectangle `(x, y, w, h)` (top-left corner and size).

### 6.1 Coordinate system and transform

Each shape is defined in a **unit square**, origin top-left, x right, y down. A table entry names a
shape and a rotation code 0-3 (number of quarter turns):

| Code | Mapping of unit point (u, v) | Use |
|---|---|---|
| 0 | `(x + w*u, y + h*v)` | as designed |
| 1 | `(x + w*v, y + h - h*u)` | quarter turn counter-clockwise |
| 2 | `(x + w - w*u, y + h - h*v)` | half turn (left delimiter -> right delimiter) |
| 3 | `(x + w - w*v, y + h*u)` | quarter turn clockwise |

Results are rounded to the nearest pixel. Two matrices exist: the full one (scale `w` x `h`) and a
*square* one (scale `n` x `n`, `n = min(w, h)`) used for parts that must keep their aspect ratio,
such as arrow heads.

### 6.2 Opcodes

A shape is a flat list of numbers, terminated by 0:

| Op | Operands | Meaning |
|---|---|---|
| 1 | x1 y1 x2 y2 | line, both ends fully scaled |
| 2 | n, then n points | polyline, fully scaled |
| 3 | x1 y1 x2 y2 | line whose first end uses the square scale and second end the full scale (arrow shaft starting at the head) |
| 4 | n, then n points | polyline in square scale (arrow head, hook) |
| 5 | cx cy rx ry | filled ellipse (dots) |
| 6 | dx dy n, then n points | square-scaled polyline, offset by (dx, dy) and anchored at the **far** end of the box (second head of a two-headed arrow) |

Up to 64 points per polyline. All strokes use the solid line thickness and the current font colour.
Polylines are not filled. Curves are polygonal approximations (13 points for a parenthesis, 21 for a
brace, 61 for the wavy underline).

### 6.3 Shape inventory

| Shape | Description | Used for (with rotation) |
|---|---|---|
| `parenth` | 13-point arc bulging left | `(` 0, `)` 2 |
| `parenthHigh` | flatter 13-point arc | replaces `parenth` when the box is taller than 70 px |
| `brace` | 21-point curly brace, cusp at left centre | `{` 0, `}` 2, underbrace 1, overbrace 3 |
| `brack` | 4-point square bracket, inset 5 % | `[` 0, `]` 2 |
| `dbrack` | bracket plus an inner vertical line | `\llbracket`, `\rrbracket` |
| `corner` | top + left edges | `\lceil` 0, `\lfloor` 1, `\rfloor` 2, `\rceil` 3 |
| `angle` | 3-point chevron | `<` `\langle` 0, `>` `\rangle` 2, `hat`/`widehat` 3, `check` 1 |
| `vert`, `Vert` | one or two vertical lines | bars and double bars |
| `slash` | one diagonal | `/` 0, backslash 1, `acute` 0, `grave` 1 |
| `hline`, `hline2` | one or two horizontal lines | over/underline, `bar`, double underline |
| `tilde` | 10-point wave | tildes, wide and narrow |
| `wave` | 61-point zigzag | wavy underline |
| `breve`, `ring` | 8-point arc, 13-point circle outline | accents |
| `dot`, `ddot`, `dddot`, `ddddot` | filled ellipses of radius 0.1 | dot accents |
| `hline3`, `dline3` | three ellipses of radius 0.0625, in a row / on a diagonal | all `\dots` variants (rotated for vertical and anti-diagonal) |
| `vec` | small arrow | `\vec` 3 |
| `arrow`, `Arrow` | single/double shafted arrow with square-scaled head | `\uparrow` family, over/under arrows, `\xrightarrow` 3, `\xleftarrow` 1 |
| `udarrow`, `Udarrow` | two-headed versions | `\updownarrow`, left-right over-arrows |
| `LArrow`, `LRArrow`, `lhook`, `rhook`, `mapsto`, harpoons | extensible-arrow variants | the `\x...arrow` family |

Delimiters therefore grow to **any** height continuously and keep a hair-line stroke; their width is
whatever box the caller passes (4-8 px for `\left...\right`, 4 for `\big`, 5 for matrices, 6 for
cases, 6-15 for binomials). There is no assembly from glyph pieces and no size ladder.

### 6.4 Painter behaviour that affects the look (`GuiPainter.cpp`)

- Lines and polylines are antialiased only when they contain a diagonal segment and text
  antialiasing is on; purely horizontal/vertical strokes stay crisp.
- Rectangles use mitre joins; ellipses are antialiased.
- Text is drawn at the baseline with the cached `QFont` for the `FontInfo`; colour comes from the
  font's colour field after selection/change-tracking overrides.
- A "monochrome" mode can remap all colours through a blend colour (used to grey out content).

---

## 7. Placeholders, markers, frames, backgrounds, colours

### 7.1 Empty-cell placeholder

An empty cell gets a BOX row element (`MathRow` constructor). Size: the box of the letter `I` in the
current font, width + 2. It is drawn as a 1 px **outline rectangle** from `(x + 1, y - asc)` with
size `(I.width - 1, I.height - 1)` (`MathRow::draw`) in the "math line" colour (blue). It scales with
the math style, so an empty exponent shows a small box. Inside a non-editable macro expansion the box
is invisible and has zero width but still contributes its height. An empty macro argument uses the
"macro blended" colour. An empty script nucleus is the exception: it shows a `.` only while edited.

### 7.2 Corner markers

`InsetMath::marker` returns a marker type per inset:

| Type | Used by | Extra space | Corners drawn |
|---|---|---|---|
| none | leaf insets, `\text`-type boxes, commands | - | - |
| MARKER | default for any inset with cells | descent + 1 | bottom-left, bottom-right |
| MARKER2 | fractions, grids, folded macros | ascent + 1, descent + 1 | all four |
| BOX_MARKER | a macro being edited in "box" style | room for a name label below | all four + a grey label strip |

Horizontal room: at least 2 px before and after any inset that has a marker (`markerMargin`, applied
as a minimum on the spacing, not added to it). The space is reserved permanently so nothing moves
when the pointer enters.

Each corner is an L of two 1 px lines, 3 px long (`MathRow.cpp:drawMarkers`). Colour: "math frame"
(magenta by default) when the pointer hovers over the inset or the cursor is inside it, otherwise
"math corners", whose default equals the page background, so idle markers are invisible. If the pen
colour equals the math background colour nothing is drawn.

The formula hull draws the same four corners around the whole formula
(`InsetMathHull::drawMarkers`, `Inset::drawMarkers`).

### 7.3 Backgrounds and frames

- Math background colour is transparent by default; `InsetMathHull::drawBackground` fills the box
  inset by 1 px with the effective background (selection colour when the whole formula is selected).
- Regular-expression formulas get a green frame.
- There is no frame around the formula being edited other than the corners.

### 7.4 Default colours (`Color.cpp`; light / dark theme)

| Role | Light | Dark |
|---|---|---|
| math text | `#00008b` | `#85f0fe` |
| math background | transparent | transparent |
| math frame (active corners) | magenta | magenta |
| math corners (idle) | linen `#faf0e6` | black |
| math line (placeholder outline) | blue `#0000ff` | `#86a4ff` |
| selection background | `#add8e6` | `#add8e6` |
| selected math text | `#00008b` | `#00008b` |
| cursor | black | linen |
| page background / text | linen / black | black / linen |
| LaTeX (unknown commands, braces, negative space) | `#8b0000` | `#d66613` |
| special (custom space, phantom content) | `#4169e1` | `#4169e1` |
| added-space markers (phantom arrows) | `#a52a2a` | `#ffbfbf` |
| macro label / macro background | `#a19992` / linen | `#a19992` / black |

---

## 8. Mouse to cursor, cursor to pixels

### 8.1 Cursor position to x (`MathData::pos2x`)

The x offset of position `pos` in a cell is the sum of the cached widths of atoms `0 .. pos-1`.
Those widths include each atom's half-gaps, so a position between two atoms is in the middle of the
inter-atom space.

Absolute caret point (`InsetMathNest::coordOffset`, `BufferView::coordOffset`, `getPos`): x = cell
origin + `pos2x`; y = cell baseline. In an **empty** cell the caret is moved right by one third of
the cell width so it sits visibly inside the placeholder box.

### 8.2 Caret geometry (`MathData::metrics`, `BufferView::caretPosAndDim`, `buildCaretGeometry`)

The caret box is computed per cell at metrics time and stored with the cell's row:

- ascent = `min(cell ascent, font max ascent)`; descent = `min(cell descent, font max descent)`,
  using the font current in that cell (so it shrinks in scripts and in script-style fractions);
- width = the font's line width (at least 1), or the user's cursor-width preference.

So the caret height follows **the cell's font, clipped to the cell's box** - not the neighbouring
atom and not the full height of a tall cell. Next to a tall fraction the caret stays one text line
high at the cell baseline. The caret is centred horizontally on the position (`x - width/2`) and is a
filled quadrilateral; it is upright in math (italic slanting applies to text only). A small
completion triangle can be attached. Cells that were linearised from macro arguments get the same
caret box as the enclosing cell.

### 8.3 Pixels to cursor position

`InsetMathNest::editXY(x, y)`:

1. Among the inset's cells choose the one with the smallest squared distance from the point to the
   cell's cached rectangle (0 if inside).
2. Enter it and set the position with `MathData::x2pos(x - cell origin)`.
3. If the point was inside the cell, find the atom whose cached rectangle covers the point and
   recurse into it.

`MathData::x2pos(target)`: walk the atoms accumulating widths until the running x reaches the
target. Then step back to the left of the last atom if either that atom is a nest (so that the outer
cursor stays in front of an inset the recursion will enter), or the target is closer to its left edge
than to its right edge. A click on the left half of a glyph lands before it, on the right half after.

Vertical keyboard movement (`Cursor::upDownInMath`): keeps a target x; first tries to enter an
adjacent script in the requested direction, accepting only if the caret really moved the right way;
then asks the enclosing inset (`idxUpDown`: fraction parts, grid rows, root index, limits) and, on
success, picks the best position in the new cell by `Cursor.cpp:bruteFind` - an exhaustive scan of
every position in the cell including nested ones, minimising Euclidean distance to the target point,
with ties going to the last candidate; otherwise it pops out one level and accepts if y changed in
the right direction.

---

## 9. Selection painting

A math selection is either a range inside one cell or a set of whole cells of one inset.

- **Range in a cell** (`MathData::drawSelection`): one filled rectangle from `pos2x(begin)` to
  `pos2x(end)`, spanning the *entire cell height* (cell ascent to cell descent, not the height of the
  selected atoms), in the selection colour, painted before the cell's content.
- **Several cells**: each cell for which `idxBetween(cell, anchor cell, cursor cell)` holds is filled
  completely. For grids this is the rectangular block of rows and columns spanned by the two cells
  (`InsetMathGrid::idxBetween`), which gives spreadsheet-like block selection.
- **Text colour**: the row contains BEGIN_SEL/END_SEL elements; between them the font colour is
  switched to "selected math" (`MathRow::draw`). The source notes that these elements must not affect
  spacing, so they have class UNKNOWN and are skipped by the spacing pass.
- **Whole formula selected from outside**: the hull paints its background in the selection colour
  and uses the "selected math" colour; equation numbers follow the selection state of the row margin
  they are in.

---

## 10. Baselines and display formulas

- Every construct returns ascent/descent relative to the baseline handed down from its parent; the
  hull passes the text row's baseline straight to the grid.
- Inline formula: baseline of its single cell = text baseline.
- Multi-row hulls use the grid default (`c`): the reference baseline is midway between the first and
  last row baselines; the text row is simply made tall enough.
- A display formula is its own row: the hull reports "display, always break before"
  (`InsetMathHull::rowFlags`), and the row alignment logic (`TextMetrics.cpp`) centres such a row, or
  left-aligns it when the document uses indented formulas; the indent is then the document's value or
  2.5 em (`InsetMathHull::indent`). The formula itself never does the centring.
- Vertical padding: 6 zoom-scaled px above and below.
- **Equation numbers** (`InsetMathHull::metrics`/`draw`): the label text is `(n)` (or `(n,label)`,
  or `[label]` for unnumbered labelled rows), measured in the surrounding **text** font, not the math
  font. For each row: if the label is at least as wide as the free space on its side - where the
  formula's left edge is the indent or `(text width - formula width) / 2` - the row offsets of all
  following rows grow by the label height and the label is drawn below the row (baseline lowered by
  row descent + label ascent); otherwise the widest label is reported as extra required width. Labels
  are drawn at each row's baseline, flush with the row's inner left margin (`leftx`) or with their
  right edge at the inner right margin (`rightx`), after clearing their background.

---

## 11. What makes it look right, and where it falls short

### 11.1 Details a naive implementation would miss

1. **Unary versus binary operators.** BIN is demoted to ORD by looking at both neighbours, and each
   cell is bracketed by invisible OPEN/CLOSE atoms, so `-x`, `(-x)`, `a = -b`, `x^{-1}` come out right.
2. **Style-dependent spacing.** Medium and thick spaces vanish in scripts; mu is measured in the
   current style's font.
3. **Spacing is split between neighbours**, so caret, click boundaries and selection edges fall in
   the middle of a gap rather than hugging one glyph.
4. **Typed `+ - = < > * :` are replaced by proper math symbols** (true minus instead of hyphen) with
   their classes; other punctuation gets a class from a small table.
5. **Italic handling**: letters italic, digits and punctuation upright from the same family;
   upper-case Greek upright, lower-case italic; operator names upright in text colour.
6. **Italic correction and left bearing** are folded into letter widths so slanted letters do not
   collide with following upright atoms.
7. **Script kerning with a sign**: superscripts go after the slanted glyph, subscripts are tucked
   under the overhang; essential for integrals and for `f_i` versus `f^2`.
8. **Big operators** switch to a larger glyph in display style and are centred on the axis.
9. **Limits policy**: automatic limits only in display style, never for plain function names, with
   per-atom override; braces over/under take limits always.
10. **Script positioning uses x-height-based minimums**, treats single-character nuclei differently
    from tall boxes, and enforces a 2 px minimum gap between sub- and superscript.
11. **Tight versus loose cells**: grid cells, limits and delimiter bodies are padded to a full font
    line so rows and delimiters have consistent heights; fraction parts and scripts are not.
12. **Stroke thickness tracks zoom** in steps; horizontal/vertical strokes are not antialiased.
13. **Arrow heads keep their aspect ratio** (square-scaled opcodes) while shafts stretch; very tall
    parentheses switch to a flatter curve.
14. **`\left...\right` boxes are symmetric** about a pseudo-axis and never shorter than a capital.
15. **Empty cells are visible and scale with style**; the caret is drawn inside the placeholder.
16. **Marker space is always reserved**, so hovering or entering a construct never reflows the line;
    idle markers are drawn in the background colour.
17. **Caret height follows the cell's font** and is clipped to the cell; it gets smaller in scripts.
18. **Selection covers full cell height** and recolours the selected glyphs; grid selections are
    rectangular blocks.
19. **Equation numbers avoid the formula** by dropping below the row when space is insufficient.
20. **Graceful font fallback** in five steps, down to printing the command name in red.
21. **Minimum font size floor** keeps deeply nested scripts legible.
22. **Macros are flattened into the row** so spacing and classes work across macro boundaries.
23. **Fake bold** by double-striking for symbols without a bold font.
24. **Null delimiter and invisible constructs stay visible** (dashed line, phantom arrows, space
    brackets) - editor affordances that are part of the visual language.

### 11.2 Weaknesses relative to TeX

1. **Integer pixels everywhere**, rounded at each level; errors accumulate and layout is not
   zoom-invariant.
2. **No font parameter tables**: the axis is guessed from the hyphen, script shifts from the
   x-height, rule thickness from zoom. None of TeX's `\fontdimen` values (sup1-3, sub1-2, num1-3,
   denom1-2, default rule thickness, big-op spacing) are used.
3. **No cramped styles**; exponents in denominators and under radicals are not lowered.
4. **Fractions**: fixed clearance of half the axis height, no display-versus-text difference in
   shifts, bar exactly as wide as the box; `\dfrac`/`\cfrac` children stay in display style; `\cfrac`
   has no strut.
5. **Delimiters are hairline strokes** with a clamped width; no real glyphs, no size ladder, no
   weight growth, centred on half the height of `I` rather than the axis; `\big` sizes approximate.
   The delimiter inset has exactly one left and one right delimiter (no `\middle` was found in it).
6. **Radicals are four straight segments**; index placement is admittedly arbitrary.
7. **Accents**: stretched polylines sized by the width of `x`; skew is a heuristic that only looks at
   a first plain character; no accent glyphs; wide hats and tildes distort.
8. **Letters come from the system roman font**, not from a math italic font, so letter shapes,
   widths and spacing differ from the output and from the CM symbols next to them.
9. **Italic correction is per character** and only for three font sets; no pair kerning or ligatures.
10. **Fixed-pixel constants do not scale** with font size or zoom: explicit spaces (6/8/10/20/40),
    grid separations (6/6/3/3), overset gaps (4), x-arrow geometry (10/7/5), matrix delimiter
    widths, box padding (3), cases gap (20), alignment gaps (20/40/60).
11. **Negative spaces take positive room** and custom lengths use their absolute value: on-screen
    spacing differs from output wherever manual spacing is used.
12. **Grids are centred on the mean of first and last baseline**, not on the axis; no `\arraystretch`
    or strut model; uniform row padding makes matrices looser than in print.
13. **Script inset class and limits look only at the last nucleus atom**; limits are not kerned by the
    operator's italic correction; a limit wider than its operator just widens the box symmetrically.
14. **No glue, no line breaking, no `\mathchoice`**; an over-wide formula overflows.
15. **`metrics` and `draw` duplicate the context logic** and must be kept in sync by hand; per-inset
    mutable fields make multi-view use fragile.
16. **Selection rectangles span the whole cell height** and the caret ignores neighbouring atom
    height, which can look detached next to tall constructs.
17. **Text-mode `metricsT`/`drawT`** paths are dead code.

### 11.3 Constants quick reference

| Quantity | Value |
|---|---|
| Script / scriptscript scale | 0.73 / 0.55, floored at the "tiny" size |
| Thin / medium / thick space | 3 / 4 / 5 mu; 1 mu = em/18 of the current-style font |
| Axis height | ink ascent of `-` minus 1 |
| Line thickness | 1 px; `(zoom + 150) / 200` from 200 % zoom |
| Fraction | pad 2; clearance `ax/2` each side of bar; bar at `y - ax` |
| Binomial | delimiter `clamp(h/5, 6, 15)`; pad 4; +1 top and bottom |
| Script constants | `minasc = xh`, `mindes = 3xh/4`, `slevel = 4xh/5`, `sshift = xh/4`; min raise 5; min gap 2 |
| Limits gap | 2 above and below the operator |
| Empty nucleus | 2 wide, 5 high |
| Radical | sign width 0.9 em; hook 0.5 em; clearance `(t + phi/4) + 2t + 1`, `phi` = x-height in display else `t`; index inset 3/8 of sign width |
| `\left..\right` | delimiter `clamp(h/5, 4, 8)`; one thin space each side (half outside, half inside the stroke box) |
| `\big` | factor `0.3 * (index + 1)` of cap ascent above and below; width 6, stroke box 4 |
| Decoration | height = width of `x` minus 1 zoomed px; gap 1 zoomed px |
| Grid | colsep 6, rowsep 6, rule sep 3, border 1, descent + 1 |
| Markers | 2 px side margin; +1 descent (and +1 ascent for four-corner type); corner arms 3 px |
| Placeholder | box of `I`, +2 wide, 1 px outline |
| Hull | +2 width; display margins 6 zoomed px; default indent 2.5 em |
| Parenthesis shape switch | box height above 70 px |
| Default italic slope | tan 19 degrees |
