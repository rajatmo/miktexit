# LyX math editor study 01: data model and LaTeX input/output

Scope: how LyX (`lyx-src/src/mathed`) stores a formula, turns LaTeX into that model, and writes it back.
Everything here comes from reading the source; nothing was compiled or run, so behaviours described as consequences ("this drops content") are deductions from the code and are marked *(deduced)* where they are not stated by a comment in the source.

Citations are `file:function`. All files are under `src/mathed/` unless a path is given.

---

## 1. Storage model

### 1.1 Three building blocks

| Concept | LyX name | What it is |
|---|---|---|
| Node | `InsetMath` (wrapped in `MathAtom`) | One math object. `MathAtom` is only an owning pointer with deep-copy semantics (`MathAtom.h`). Nodes do not know their parent. |
| Sequence | `MathData` | An ordered vector of atoms: the content of one editable slot ("cell"). Also caches layout values, irrelevant to the model. |
| Container | `InsetMathNest` | A node that owns a fixed-length vector of cells (`cells_`). Almost everything that is not a single glyph derives from it. |

A formula is therefore a tree that alternates node → cells → nodes. The root is always an `InsetMathHull`.

A fourth layer sits on top of the nest: `InsetMathGrid`, a nest whose cells form a rows × columns table stored row-major (`index = col + ncols * row`, `InsetMathGrid.cpp:index`). Besides the cells it carries:

- per row: number of `\hline`s above it, the `\\[skip]` length that follows it, and a "page break allowed" flag (false for `\\*`);
- per column: alignment letter (`l`/`c`/`r`), number of vertical rules to its left, and an optional verbatim "special" spec string;
- per cell: a multicolumn marker (normal / start of multicolumn / swallowed by a multicolumn) and the multicolumn's own alignment string;
- one vertical alignment letter for the whole grid.

The row and column info vectors are one element longer than the grid: the extra row holds the `\hline`s below the last row, the extra column holds the rules right of the last column (`InsetMathGrid.h`, comments on `rowinfo_`/`colinfo_`).

The hull is itself a grid (`InsetMathHull : InsetMathGrid`). An inline formula is a 1×1 hull; `align` is an n×2k hull. The hull adds, per row, a numbering state (`NUMBER`, `NONUMBER`, `NOTAG`), the computed number string and an optional label.

### 1.2 Characters, digits, strings, symbols

| Input | Stored as | Notes |
|---|---|---|
| ASCII letter | `InsetMathChar(c)` | One node per character. No identifier grouping in the stored model. |
| Digit | `InsetMathChar(c)` | Same node type as letters. There is **no number node in the stored tree**. |
| Punctuation, operators (`+ - = ( ) , ' …`) | `InsetMathChar(c)` | Class derived on the fly (see below). |
| Non-ASCII character | `InsetMathChar(c)` | Translated to a LaTeX command only at export time. |
| `\alpha`, `\le`, `\sum`, `\sin` … (name found in `lib/symbols` with a font column) | `InsetMathSymbol` holding a pointer to the table row | Zero cells. Class and limits behaviour come from the table row. |
| `\{ \} \& \$ \# \% \_`, `\textbackslash` etc. | `InsetMathSpecialChar(name)` | `MathFactory.cpp:isSpecialChar`. |
| `\, \: \; \! \quad \hspace{..}`, `~`, `\ ` | `InsetMathSpace` (index into a fixed table, plus a length for `\hspace`) | `InsetMathSpace.cpp:space_info`. |
| Label / reference argument | `InsetMathString` | A verbatim string node. Created by the parser only inside `\ref`-family nodes and `\label` outside a hull. |

How the class of a bare character is decided (`InsetMathChar.cpp:mathClass`, `makeSubstitute`): a handful of characters (`* - : + < > =` and similar) are mapped to a substitute row of `lib/symbols` (`ast`, `lyxminus`, `lyxplus`, …) and take that row's class; otherwise `, ;` are punctuation, `( [` open, `) ] ! ?` close, everything else ordinary. The substitution affects drawing and spacing only; the character is still written as itself.

Numbers and strings do exist as node types (`InsetMathNumber`, `InsetMathString`, `InsetMathExFunc`, …) but only in a throw-away copy of the data built for computer-algebra and MathML export (`MathExtern.cpp:extractStructure`, `extractNumbers`, `extractStrings`). They are never saved.

Consequence for a new design: LyX keeps the editing model flat (one char = one node) and derives structure for semantics on demand. The cost is that "the last atom" is a single character, which is what makes `^` attach to one digit of `12` rather than to the number, exactly as TeX does.

### 1.3 Scripts

`InsetMathScript` owns the base and the scripts: cell 0 is the nucleus, and it has one or two further cells. With one script, a flag says whether cell 1 is the superscript; with both, cell 1 is up and cell 2 is down (`InsetMathScript.cpp:idxOfScript`, `ensure`). A script node replaces its base in the parent sequence, so `x^2` is one atom, not two.

### 1.4 Modes

Each node reports a `currentMode()`: math, text or undecided. It matters twice: the parser switches whitespace handling when it descends into a text-mode node, and the exporter uses it to decide whether a mode-fixing wrapper is needed (section 5.4).

---

## 2. Node taxonomy

Cells are listed in storage order. "Table" means the name is looked up in `lib/symbols` and the second column selects the class. Mapping source: `MathFactory.cpp:createInsetMath` plus the special cases in `MathParser.cpp:Parser::parse1`.

### 2.1 Leaf nodes (no cells)

| Node | LaTeX | Notes |
|---|---|---|
| `InsetMathChar` | any single character | |
| `InsetMathSymbol` | table rows whose 2nd column is a font name (728 rows: Greek, relations, operators, arrows, function names) | |
| `InsetMathSpecialChar` | `\{ \} \& \$ \# \% \_ \textasciicircum \mathcircumflex \textasciitilde \textbackslash` | |
| `InsetMathSpace` | table class `space`; `~`; `\ `; `\hspace{len}`, `\hspace*{len}`, `\hspace*{\fill}` | `\hspace` with a non-literal length falls back to an unknown command. |
| `InsetMathKern` | `\kern<len>`, `\mkern<len>` | Length read by accumulating characters until they form a valid length. |
| `InsetMathDots` | table class `dots` (`\ldots \cdots \vdots \ddots \dotsb …`) | |
| `InsetMathBig` | table class `big` (`\big \Bigl \biggr …`) followed by a delimiter | Stores command name and delimiter text. |
| `InsetMathUnknown` | a `big` command not followed by a valid delimiter; also the in-progress command while the user types | Stores just the name. |
| `InsetMathMacroArgument` / `InsetMathHash` | `#1`…`#9` / lone `#` | |
| `InsetMathString`, `InsetMathNumber` | see 1.2 | |

### 2.2 Nodes with a fixed number of cells

| Node | Cells | LaTeX |
|---|---|---|
| `InsetMathBrace` | 1 | a bare `{…}` group that is kept |
| `InsetMathScript` | nucleus + 1 or 2 scripts | `^`, `_` |
| `InsetMathFrac` | num, den (2); `\unit{u}` 1; `\unit[v]{u}` 2 (value, unit); `\unitfrac[v]{n}{d}` 3 (n, d, v) | `\frac \dfrac \tfrac \cfrac \cfrac[l] \cfrac[r] \nicefrac \unitfrac \unit \over \atop \case` |
| `InsetMathBinom` | 2 | `\binom \dbinom \tbinom`, infix `\choose \brace \brack` |
| `InsetMathSqrt` | radicand | `\sqrt{x}` |
| `InsetMathRoot` | radicand, index | `\sqrt[n]{x}` (chosen when the optional argument is non-empty) |
| `InsetMathDelim` | 1, plus left/right delimiter names | `\left … \right` |
| `InsetMathDecoration` | 1 | table class `decoration` (31: `\hat \bar \vec \overline \underbrace \widetilde …`) |
| `InsetMathFont` | 1 | table class `font` (28: `\mathbf \mathrm \mathcal \mathbb \text \textbf \textit …`, `\ce`, `\cf`) |
| `InsetMathFontOld` | 1 | table class `oldfont` (`\rm \bf \it \cal \tt`): scope runs to the end of the enclosing group |
| `InsetMathTextsize` | 1 | table class `textsize` (`\tiny … \Huge`), same scoping |
| `InsetMathSize` | 1 | table class `style` (`\displaystyle \textstyle \scriptstyle \scriptscriptstyle`), same scoping |
| `InsetMathClass` | 1 | table class `class` (`\mathord \mathop \mathbin \mathrel \mathopen \mathclose \mathpunct \mathinner`) |
| `InsetMathBox` | 1 (text) | table class `mbox`: `\mbox`, `\tag`, `\tag*` |
| `InsetMathFBox` / `InsetMathBoxed` | 1 (text / math) | `\fbox` / `\boxed` |
| `InsetMathMakebox` | width, position, content (3, all text) | `\makebox[w][p]{..}`, `\framebox[w][p]{..}` |
| `InsetMathIntertext` | 1 (text) | `\intertext`, `\shortintertext` |
| `InsetMathOverset` / `InsetMathUnderset` | base, annotation | `\overset{a}{b}`, `\underset{a}{b}` (written annotation first) |
| `InsetMathStackrel` | base, top, optional bottom | `\stackrel[sub]{top}{base}` |
| `InsetMathXArrow` | above, below | `\xrightarrow[below]{above}` and 14 siblings |
| `InsetMathSideset` | nucleus plus 2–4 corner cells | `\sideset{_a^b}{_c^d}{op}` |
| `InsetMathPhantom` | 1 | `\phantom \vphantom \hphantom \smash \smash[t] \smash[b] \mathclap \mathllap \mathrlap` |
| `InsetMathCancel` / `InsetMathCancelto` | 1 / content, target | `\cancel \bcancel \xcancel` / `\cancelto{to}{x}` |
| `InsetMathBoldSymbol` | 1 | `\boldsymbol \bm \hm \heavysymbol` |
| `InsetMathColor` | 1, plus colour name | `\color{c}` (rest of group), `\textcolor{c}{..}`, `\normalcolor` |
| `InsetMathLefteqn` | 1 | `\lefteqn` |
| `InsetMathEnsureMath` | 1 | `\ensuremath`, and any `$…$`/`\(…\)` met while already inside a formula |
| `InsetMathRef` | label, opt 1, opt 2 | `\ref \eqref \pageref \vref \vpageref \prettyref \nameref …` |
| `InsetMathComment` | 1 | `% …` to end of line |
| `InsetMathEnv` | 1 | any `\begin{name}` not otherwise known |
| `InsetMathMacro` | 0 until a definition is found | **every command name that nothing else claims** (the factory's last line) |
| `InsetMathMacroTemplate` | definition parts | `\def`, `\newcommand`, `\renewcommand`, `\newcommandx` |

### 2.3 Grid nodes

| Node | LaTeX | Column spec | Multicolumn |
|---|---|---|---|
| `InsetMathHull` | outer formula (section 7) | fixed by hull type | no |
| `InsetMathArray` | `array`, `subarray` | parsed from `{…}` | yes |
| `InsetMathTabular` | `tabular` (cells in text mode) | parsed | yes |
| `InsetMathAMSArray` | table class `matrix`: `matrix pmatrix bmatrix Bmatrix vmatrix Vmatrix smallmatrix psmatrix CD` | none | yes |
| `InsetMathCases` | `cases` | fixed two columns, both left | yes |
| `InsetMathSplit` | `split`, `aligned`, `alignedat`, `gathered`, `lgathered`, `rgathered`; `align`/`align*` when met inside another formula | alternating right/left, or all c/l/r for the gathered family | no |
| `InsetMathSubstack` | `\substack{a\\b}` | one column | no |
| `InsetMathXYMatrix`, `InsetMathDiagram` | `\xymatrix@…{…}`, `\Diagram…{…}` | none | no |
| `InsetMathMatrix` | never read from LaTeX; built for CAS export | | |

---

## 3. Command name → node

Order of decisions for a control sequence `\name` in `Parser::parse1`:

1. A long chain of hard-coded names with their own argument grammar (section 4.5).
2. Otherwise look the name up in `lib/symbols` (`in_word_set`; rows of class `macro` are deliberately invisible here). If found and the buffer does not define a user macro of that name, dispatch on the class: `big`, `font`, `oldfont`/`textsize`, `style`, `underset`/`overset`, else generic (create the node, then read one item per cell).
3. Otherwise, in text mode only, try to interpret the command (with a following braced group or combining target) as a text-mode Unicode character, e.g. an accented letter, and store the character.
4. Otherwise call `createInsetMath(name)`, which tries the symbols table again, then about 70 hard-coded names (`frac`, `binom`, `sqrt`, `boxed`, `phantom`, `cancel`, …), then special characters, and finally returns a zero-cell `InsetMathMacro`. If the created node has cells, one item is read per cell.

Step 4's fallback is the whole "unknown command" story: no error, no special node, just a macro node that knows only its name.

---

## 4. Parser

### 4.1 Entry points and parse-mode flags

`mathed_parse_normal` (whole formula into an atom, or into an existing grid) and `mathed_parse_cell` (one sequence). Caller flags (`MathParser_flags.h`):

| Flag | Effect |
|---|---|
| `TEXTMODE` | start in text mode |
| `VERBATIM` | escape `\ ^ ~ _ $ # & % { }` before tokenising, so the input becomes literal characters |
| `QUIET` | no diagnostics |
| `USETEXT` | wrap runs of text-only Unicode characters in `\text{}` |
| `TRACKMACRO` | record macro definitions while loading a document |
| `MACRODEF` | parsing a macro body |

`MathSupport.cpp:asMathData` (used for paste and typed input) parses normally and, if that fails in quiet mode, parses the same string again as `VERBATIM`. So malformed pasted LaTeX degrades to literal text rather than a partial tree.

### 4.2 Tokeniser (`Parser::tokenize`)

The whole input is tokenised up front into a vector; the parser then walks it with an index, which makes look-ahead, `putback` and position save/restore trivial.

Category codes are a fixed 128-entry table (`initParser`): `\` escape, `{` `}` group, `$` math shift, `&` align, newline and CR, `#` parameter, `^` `_` scripts, space and tab, letters `a-zA-Z`, `~` active, `%` comment, DEL ignored, all else "other". Everything ≥ 128 is "other". Catcodes never change; there is no `\makeatletter`, so `@` is never a letter.

A token is either a control sequence (name without the backslash) or a (character, catcode) pair. Rules:

- Backslash + letter: collect all following letters, then **discard following spaces and newlines**. Backslash + non-letter: a one-character control sequence; nothing is skipped. Backslash + newline is treated as backslash-space.
- `^` and `_`: emit the token, then discard following spaces and newlines.
- Newline: a single newline becomes a newline token; two in a row produce nothing at all (no `\par`).
- `%` is tokenised as an ordinary comment-category character; comment handling happens in the parser (the lexer-level skipping is commented out).
- Reading from a `.lyx` file, input is cut at the literal text `\end_inset`.

Not handled: `^^` notation, `\verb`, catcode changes, a `*` glued to a control word (stars are checked by the individual command handlers).

### 4.3 The main loop (`Parser::parse1`)

One recursive function parses "a grid". Parsing a plain sequence (`Parser::parse(MathData&, …)`) creates a temporary 1×1 grid, parses into it and returns cell 0. The function keeps a current row, column and cell pointer, takes a set of stop flags and a mode, and consumes tokens until a stop condition:

| Stop flag | Ends at |
|---|---|
| `FLAG_BRACE_LAST` | the matching `}` |
| `FLAG_BRACK_LAST` | the next `]` |
| `FLAG_RIGHT` | `\right` |
| `FLAG_END` | `\end{…}` |
| `FLAG_SIMPLE` / `FLAG_SIMPLE2` / `FLAG_EQUATION` | `$` / `\)` / `\]` |
| `FLAG_ALIGN` | `&` or `\\` (without consuming them) |
| `FLAG_ITEM` | after one item: if the first token is `{`, the braced group; otherwise exactly one token's worth of handling |
| `FLAG_BRACED` | like item but a `{` is mandatory (skips spaces, else error "opening brace expected") |
| `FLAG_OPTION` | if the first token is `[`, read to `]`; otherwise put the token back and return empty |
| `FLAG_LEAVE` | internal: exit after the current token |

Per-token behaviour, in the order tested:

1. **`$`**. Outside math (undecided mode): `$$` opens a display hull parsed to the next `$` (the second closing `$` is then skipped); a single `$` opens an inline hull. In text mode inside a formula: a single `$` opens an `\ensuremath` node, never a nested hull; `$$` is an error. In math mode: if the parse was started by `$`, this ends it; otherwise a stray `$…$` is wrapped in an `\ensuremath` node "to play safe".
2. **Letter** → char node.
3. **Space / newline when not in math mode** → a single space char node, unless the previous node is already a space (runs collapse). **In math mode spaces and newlines match no branch and vanish.**
4. **`#`** followed by `1`–`9` → macro argument; otherwise a hash node.
5. **`~`** → space node.
6. **`{`** → parse the group into a sequence, then:
   - (hull only) if the group contains `\label` followed by a braced string, lift it into the row's label and remove it;
   - if the group holds exactly one node and that node says it writes its own braces (`extraBraces()`: `\over`, `\atop`, `\choose`, `\brace`, `\brack`, old-style font/size/style switches, `\color`, attached macros), **splice the node in without a brace node**;
   - otherwise keep an `InsetMathBrace`. Empty groups `{}` are kept too.
7. **`}`** ends a brace-delimited parse; anywhere else it is reported ("found '}' unexpectedly") and skipped.
8. **`&`** ends a `FLAG_ALIGN` parse; otherwise moves to the next column, growing the grid if it allows that.
9. **`^` / `_`**:
   - empty cell → new script node with empty nucleus;
   - previous node is a script without this script → add it (so `x_a^b` and `x^b_a` give the same node);
   - previous node is a script that already has it → a new script node with empty nucleus (no error for double superscripts);
   - otherwise wrap the previous node as nucleus.
   Then, if the nucleus is exactly one empty brace group, the group is removed (the writer puts `{}` back). The script body is read with `FLAG_ITEM`. Non-empty brace nuclei such as `{a'}^2` are kept as brace nodes on purpose: a source comment explains that unwrapping cannot be done reliably.
10. **`]`** ends a `FLAG_BRACK_LAST` parse; otherwise it is an ordinary character.
11. **Other character** → char node (or, with `USETEXT` outside text mode, a `\text{}` run for text-only Unicode).
12. **`%`** → comment node holding the rest of the line; following whitespace is skipped.
13. **Control sequences** (4.5).

There is **no prime handling**: `'` is an ordinary character node. `f'` is two atoms, `f''` three. The only prime-aware code is in the writer (5.3).

### 4.4 Reading arguments

- Mandatory argument: recursive call with `FLAG_ITEM`. An unbraced argument is one token's worth, and for a control sequence that includes its own arguments, so `x^\frac12` works.
- For nodes created through the generic fallback (step 4 of section 3, which includes `\frac`, `\binom` and friends), spaces are skipped after each argument in math mode. For symbol-table nodes (decorations, fonts) only the tokeniser's skipping after the control word applies.
- Optional argument that is math: `FLAG_OPTION`. Optional argument that is data (alignment letters, colour names, lengths, labels): `parse_verbatim_option` / `parse_verbatim_item`, which concatenate the raw token text with balanced braces, or `getArg('[', ']')`, which is a plain character scan.

### 4.5 Hard-coded control sequences

| Command | Handling |
|---|---|
| `\def`, `\newcommand`, `\renewcommand`, `\newcommandx`, `\renewcommandx` | macro template; optionally a second braced group holding a display-only definition |
| `\(` `\)` `\[` `\]` | open/close inline or display hull; `\(` inside a formula gives `\ensuremath`; `\[` inside a formula is an error |
| `\protect` | dropped (the writer re-adds it) |
| `\lyxlock` | marks the previous node as locked (LyX file format only) |
| `\\` | row break, section 6 |
| `\hline` | increments the "lines above" count of the current row |
| `\multicolumn{n}{align}{body}` | only in grids that accept it and when `n` is a literal 1–99: marks cells; otherwise treated as an unknown command |
| `\limits`, `\nolimits` | set a flag on the previous node; with an empty cell they become stand-alone nodes |
| `\nonumber`, `\notag`, `\number` | set the current hull row's numbering (hull only) |
| `\label{x}` | hull: stored on the current row. Elsewhere: unknown-command node `label` plus a brace holding a string node |
| `\sqrt` | optional → root, else sqrt |
| `\cfrac[l|r|c]`, `\unit[..]`, `\unitfrac[..]`, `\cancelto`, `\stackrel[..]`, `\sideset`, `\x…arrow[..]` | specific argument orders as in the table of 2.2; an invalid `\cfrac` option is an error |
| `\left` | skip spaces, read one delimiter token, parse to `\right`, skip spaces, read one delimiter token. `\|` is stored as `Vert`. A control-sequence delimiter is stored by name (`langle`), a character as itself (`(`, `.`) |
| `\right` | ends a `\left` parse; elsewhere error "Unmatched right delimiter" and the current parse returns |
| `\begin{name}` | section 4.6 |
| `\end{name}` | must match the top of the environment stack; mismatch or surplus is reported and skipped |
| `\kern`, `\mkern` | kern node, or unknown command if no valid length follows |
| `\choose \over \atop \brace \brack` | **infix**: everything already in the current cell becomes cell 0, the rest of the current parse (same stop flags) becomes cell 1, and the parse returns |
| `\color{c}`, `\normalcolor` | scope to the end of the current parse |
| `\textcolor{c}{..}` | one text-mode item |
| `\substack`, `\xymatrix`, `\Diagram` | braced body parsed as a grid; empty last row removed |
| `\framebox`, `\makebox` | two optional text arguments, one text item |
| `\tag`, `\tag*` | text-mode item in a box node |
| `\hspace`, `\hspace*` | space node if the argument is a literal length |
| `\smash[t|b]` | phantom variants; any other option → unknown command followed by the reparsed option and argument |
| `\ref` family | optional, verbatim label, optional |
| `\lyxmathsym{..}` | LyX's own wrapper: content converted back to Unicode characters |

Scoped switches (`oldfont`, `textsize`, `style`) parse their content with the caller's stop flags plus `FLAG_ALIGN`, so the scope ends at the group end **or** at the next `&` / `\\`; in the latter case the `&`/`\\` is put back for the grid to see.

`\overset{a}&{b}` (aligned-overset syntax) is recognised: an `&` directly after the first argument advances the column before the node is placed.

`big` commands: the next token must be one of a fixed delimiter list (`InsetMathBig.cpp:isBigInsetDelim`); `]` is not accepted while reading a bracketed optional argument. If no delimiter follows, an `InsetMathUnknown` is stored and the token is put back.

### 4.6 Environments

| `\begin{…}` | Result |
|---|---|
| `math` | inline hull (or `\ensuremath` when nested) |
| `equation`, `equation*`, `displaymath` | display hull; numbered only for `equation` |
| `eqnarray`, `align`, `flalign`, `alignat{n}`, `xalignat{n}`, `xxalignat{n}`, `multline`, `gather` and starred forms | the corresponding hull; row numbering default = not starred. The `{n}` argument is read and discarded. |
| `align` / `align*` nested inside a formula | `InsetMathSplit` named `align` |
| `array`, `subarray`, `tabular` | optional vertical alignment, mandatory column spec; column count guessed from the spec |
| `split`, `cases` | grid nodes |
| `alignedat` | optional alignment, discarded `{n}`, split node |
| table class `matrix` | AMS array node |
| table class `split` | optional alignment, split node |
| name in the table but with another class | flagged as failure, then generic environment |
| anything else | flagged as failure, then **generic `InsetMathEnv(name)`**: body parsed as one sequence up to the matching `\end` |

All outer display environments other than `align` are errors when nested ("bad math environment").

### 4.7 Errors and recovery

`Parser::error` sets a failure flag, logs the message with an approximate line number and a token dump (unless quiet), and in most cases the loop simply carries on with the next token. Specific tolerances:

- Extra `&` in a grid that cannot grow (equation, eqnarray past column 3, gather, multline): ignored; the content continues in the same cell (`addCol`).
- Extra `\\` in a grid that cannot add rows (inline, equation): ignored likewise; the vertical skip is reported in the log (`addRow`).
- Stray `}`, `\)`, `\]`, `\end`: reported, skipped.
- Mismatched `\end{x}`: reported, skipped; parsing continues looking for the right one.
- Missing argument at end of input: the cell stays empty.
- Unterminated `\left`: the loop breaks without adding the delimiter node, so the content read for it is dropped *(deduced from `parse1`, `\left` branch)*.
- Top level (`Parser::parse(MathAtom&)`): if the result is not exactly one hull, everything is wrapped in an `InsetMathPar` (a hull of type "none") and failure is returned.
- `InsetMathHull::readQuiet` replaces the existing formula only on success.

Unknown commands and unknown environments are **not** treated the same way: an unknown command is silent, an unknown environment sets the failure flag even though the content is kept. A caller that rejects on failure will therefore reject input containing an unknown environment.

### 4.8 How unknown material round-trips

**Unknown command `\foo`.** Stored as `InsetMathMacro("foo")` with no cells. Its arguments are not consumed: `\foo{a}[b]{c}` becomes macro node, brace node, three chars `[ b ]`, brace node, all siblings. Written back as `\foo` plus a pending space, then the siblings write themselves, giving the same text. Later, if a definition becomes known, `MathData::updateMacros` / `attachMacroParameters` move the following brace nodes (or single atoms, or a `[…]` character run for optionals) into the macro as cells; `detachMacroParameters` reverses it. The write side for an attached macro (`InsetMathMacro.cpp:writeMath`) emits trailing-empty optionals as nothing, braces every mandatory argument except a single ASCII character, and wraps an optional argument in an extra `{}` when its content could confuse the reader (leading empty-nucleus script, trailing `\big`-type command, nested macro with optionals).

**Unknown environment.** Stored as `InsetMathEnv(name)` with one cell, written as `\begin{name}` content `\end{name}` with no added whitespace. Arguments after `\begin{name}` are just part of the content. Because the body is parsed through the temporary 1×1 grid, an `&` or `\\` inside it moves to a new cell of that temporary grid and only cell 0 is returned: **everything after the first `&` or `\\` in an unknown environment is lost** *(deduced from `Parser::parse(MathData&)` and `InsetMathGrid::addCol/addRow`)*. The same applies to `&`/`\\` inside a plain brace group.

**Comments** survive as nodes and are written as `%…` plus a newline.

---

## 5. Writer

### 5.1 Stream state (`MathStream.h:TeXMathStream`)

One writer serves both the file format and LaTeX export; the `latex` flag distinguishes them. Other state:

| State | Purpose |
|---|---|
| `pendingspace` | a control word was just written; a separator may be needed |
| `usebraces` | emit `{}` instead of nothing in two situations (below) |
| `pendingbrace` | an `\ensuremath{` or `\lyxmathsym{` wrapper is open and must be closed |
| `textmode`, `locked`, `ascii` | current output mode and whether mode switching is allowed |
| `fragile` | inside a moving argument: add `\protect` |
| `canbreakline` | whether the last character written was not a newline |
| `firstitem` | writing the first atom of a sequence |

### 5.2 Space after a control word

The rule is "decide when the next thing arrives" (`MathStream.cpp:operator<<` for strings and chars, `InsetMathChar.cpp:writeMath`):

- A node that ends in a control word sets `pendingSpace(true)` instead of writing a space. Control symbols (`\{`, `\,`) do not (`InsetMath.cpp:writeMath`, `InsetMathSymbol.cpp:writeMath`, `InsetMathSpecialChar.cpp:writeMath`).
- When the next output begins with an **ASCII letter**, a space is written first. For any other first character nothing is written, with two exceptions: `[` gets `{}` in front when `usebraces` is set (only after a macro that declares optional arguments but was written with none), and in text mode a literal space gets a backslash in front, producing `\ ` so the space is not swallowed.
- If the stream is destroyed with a space still pending, the space is written. So a sequence serialised on its own (`MathSupport.cpp:asString`) can end with a trailing space.

Result: `\alpha\beta`, `\alpha+1`, `\alpha x`, `\frac{\alpha}{2}`, never `\alphax` and never `\alpha {`.

Consecutive char nodes are batched into one string before writing (`MathExtern.cpp:write(MathData)`), so the rule looks at the first character of the run.

### 5.3 Braces

- Generic nest write (`InsetMathNest.cpp:writeMath`): `\name{cell0}{cell1}…`. Every cell is always braced; LyX never writes `\frac12`.
- Scripts (`InsetMathScript.cpp:writeMath`): nucleus, then `^{up}`, then `_{down}`, always in that order and always braced. An empty nucleus is written as `{}` unless the script is the first atom of its cell, where it is omitted. On export an empty superscript is written `^ {}`.
- After a script with a superscript, or with a subscript on a nucleus ending in `'`, `usebraces` is set so that a prime character written next gets `{}` in front (`x^{2}{}'`), avoiding TeX's double-superscript error.
- Brace nodes write `{…}` verbatim.
- Infix forms keep their own group: `{a\atop b}`, `{a \choose b}`, `{a \brace b}`, `{a \brack b}`; `\over` is normalised to `\frac{a}{b}` (`InsetMathFrac.cpp:writeMath`). Because these nodes report `extraBraces()`, the parser dropped the group that surrounded them, so there is no doubling.
- Scoped switches write `{\name content}` (`InsetMathFontOld`, `InsetMathSize`, `InsetMathTextsize`), `\color` writes `{\color{c}content}`.
- Root: `\sqrt[n]{x}`; on export, if the index contains a `[` and is not already a brace group it is written `\sqrt[{n}]{x}`.
- Delimiters: `\left` + name + content + `\right` + name. Names that are one of `< ( [ . > ) ] / |` are written raw; anything else as backslash + name + a literal space (`\left\{ `, `\left\langle `) (`InsetMathDelim.cpp:convertDelimToLatexName`).
- Big delimiters: `\bigl(`; a pending space only when the delimiter is itself a control sequence.
- `\limits` / `\nolimits` are written after the symbol or decoration when the flag is not the default, each followed by a pending space (`InsetMath.cpp:writeLimits`).

### 5.4 Text mode inside math, and the reverse

Reading: font nodes whose table row says `textmode` or `forcetext`, boxes, `\intertext`, `\tag`, `\textcolor` and `tabular` parse their cell in text mode: spaces are kept (runs collapsed to one space char), a `$` or `\(` opens an `\ensuremath` node, and unknown commands are first tried as text-mode Unicode characters.

Writing uses two small scope guards (`MathStream.h`, `MathFactory.cpp:ensureMath`, `ensureMode`):

- **Mode specifier**: a node that establishes a mode (`\mbox` text, `\boxed` math, text fonts, the hull itself) records it on the stream for its scope and restores the old value afterwards. No output.
- **Math ensurer**: placed at the top of every math-only node's writer. On export only, if the stream is in text mode it writes `\ensuremath{`, switches the stream to math and marks a pending brace. The brace is closed lazily by the next plain string or character written, or immediately when a node requests text mode. The mirror case, a text-only symbol (table class `textmode`) in math mode, opens `\lyxmathsym{`.
- A font node that would open the same mode as an already-open wrapper closes the wrapper first, so output is `\ensuremath{a}\mathit{b}` rather than nesting (`InsetMathFont.cpp:writeMath`).
- Characters (`MathExtern.cpp:writeString`): in the file format they are written raw. On export each non-ASCII character is looked up for a command valid in the current mode; if only the other mode has one it is wrapped in `\ensuremath{}` or `\lyxmathsym{}`; unencodable characters raise an error (or show a placeholder in previews). `forcetext` nodes lock the mode so no wrapper is ever inserted.

For a standalone editor the transferable idea is: nodes declare the mode they need and the mode they establish, and the writer tracks the current mode. The automatic wrappers are a LyX export feature tied to its own `\lyxmathsym` macro.

### 5.5 Line breaks and fragility

- Output is one line except: a newline after each grid row when the grid has more than one row and the row was not completely empty; newlines around display hull delimiters; after `\begin{array}{..}`, `\begin{cases}`; after `\end{split-like}`; after `\substack{…}` and `\xymatrix{…}`; after a comment.
- A leading newline is suppressed when the previous output already ended in a newline (`canBreakLine`), so blank lines, which would end the paragraph in TeX, are never produced.
- In fragile context `\protect` is written before `\\` (only for LaTeX kernels older than 2021-06), before `\begin`/`\end` of array, cases, split, tabular, before `\substack`, `\overset`, `\underset`, phantoms, attached macros and some decorations.

---

## 6. Grids and environments in detail

### 6.1 Reading

- **`&`**: next column. If the column does not exist the grid is asked to add one; if it refuses, the `&` is ignored.
- **`\\`** (`parse1`, `\\` branch): if directly followed by `*`, the row is marked "no page break". Else if the **immediately** next token is `[`, the bracket content is read as characters and converted to a length for the row's skip. A `[` separated from `\\` by a space is not an optional argument. Then, if `{}` follows and after optional spaces a `[`, the `{}` is discarded (it is the writer's guard, 6.2). A new row is started; in a hull the new row gets the environment's default numbering.
- **`\hline`** anywhere in a row counts for that row (lines above it). Several accumulate.
- **Empty last row**: at `\end{…}` of an *inner* grid (`array`, `cases`, `aligned`, `alignedat`, `gathered`, `split`, `subarray`, `tabular`, anything ending in `matrix`), and after `\substack`/`\xymatrix`, a last row whose cells are all empty and not multicolumn is deleted and its row info (the `\hline`s that followed the final `\\`) moves to the extra bottom row (`delEmptyLastRow`). Outer hulls keep an empty last row.
- **Column spec** (`InsetMathGrid.cpp:setHorizontalAlignments`, `guessColumns`): the column count is the number of `l c r p m b` letters (at least 1). `|` adds a rule left of the next column. `l c r` set alignment. `p{..} m{..} b{..}` create a left-aligned column and store the text verbatim as that column's special spec. `@{..} !{..} >{..} <{..}` are stored verbatim attached to the neighbouring column. Unknown letters are logged and skipped. Note that `guessColumns` counts letters without regard to braces, so letters inside `@{…}` or `p{2cm}` inflate the count *(deduced)*.
- **Vertical alignment** `[t]`/`[b]` is read for array, tabular, alignedat and table-class `split` environments.
- **`\multicolumn`**: see 4.5; the start cell holds the content and alignment string, following cells are flagged as swallowed.

### 6.2 Writing (`InsetMathGrid.cpp:writeMath`, `eol`, `eocString`)

Per row:

1. `\hline` repeated as counted, followed by one space.
2. Find the last column worth writing: the last cell that is non-empty, is part of a multicolumn, or has a vertical rule to its right. **Trailing empty cells and their `&` are not written.**
3. Cells separated by ` & ` (space, ampersand, space). Multicolumn starts are wrapped as `\multicolumn{n}{align}{…}` and the swallowed cells are skipped.
4. Row end: `\\`, with `[len]` when the row has a non-zero skip, else `*` when page breaks are forbidden. If the next row's first cell starts with a `[` character, `{}` is appended so the bracket is not read as a skip.
5. The last row gets no `\\` unless it needs one to carry a skip/star, or (inner grids only) it is entirely empty, in which case the `\\` is written so that the reader's "delete empty last row" leaves the intended empty row behind. Single-row grids never get `\\`. Hulls never write a `\\` after their last row (`InsetMathHull.cpp:eol`).
6. Newline, if the grid has more than one row and the row was not empty.

After the last row, bottom `\hline`s are written preceded by a `\\`.

Wrappers: `\begin{array}[t]{spec}` + newline (alignment only when `t` or `b`; spec rebuilt from rule counts and letters, or the stored special text); `\begin{name}` for matrices; `\begin{cases}` + newline; split-like environments write the vertical alignment when not centred, write `[]` when the first cell begins with `[`, write `{n}` for `alignedat` with n = (columns + 1) / 2, and end with a newline after `\end{…}`.

---

## 7. Hull types

`InsetMath.h:HullType`: none, simple, equation, eqnarray, align, alignat, xalignat, xxalignat, flalign, multline, gather, regexp (internal, for search), unknown.

| Type | Detected from | Columns | Rows may be added | Written as |
|---|---|---|---|---|
| none | content that is not a formula | 1 | no | cells, then newline |
| simple (inline) | `$…$`, `\(…\)`, `\begin{math}` | 1 | no | `$…$` (`\(…\)` if `$` is a pass-through character); an empty formula is written `$ $` |
| equation | `$$…$$`, `\[…\]`, `displaymath`, `equation`, `equation*` | 1 | no | numbered: `\begin{equation}` … `\end{equation}`; unnumbered: `\[` … `\]` |
| eqnarray | `eqnarray[*]` | 3, fixed, `r c l` | yes | `\begin{eqnarray[*]}` |
| align, flalign | `align[*]`, `flalign[*]` | pairs `r l`, growable | yes | `\begin{name[*]}` |
| alignat, xalignat | `alignat[*]{n}`, `xalignat[*]{n}` | pairs, growable | yes | `\begin{name[*]}{(cols+1)/2}` |
| xxalignat | `xxalignat{n}` | pairs, growable | yes | `\begin{xxalignat}{n}`, never starred, never numbered |
| multline | `multline[*]` | 1 | yes | `\begin{multline[*]}` |
| gather | `gather[*]` | 1 | yes | `\begin{gather[*]}` |

Display forms are written with a newline before `\begin`/`\[`, a newline after it, a newline before `\end`/`\]` and one after (`header_writeMath`, `footer_writeMath`).

Consequences of the mapping: `$$…$$`, `displaymath` and `equation*` are all normalised to `\[…\]`; `\(…\)` to `$…$`. The `{n}` of `alignat` is recomputed from the column count.

**Numbering and labels** (`InsetMathHull.cpp:numberedType`, `eol`):

- The environment is written unstarred when at least one row is numbered, otherwise starred.
- In a numbered environment each row writes, just before its `\\`: `\label{name}` if it has one, then `\nonumber ` (or `\notag ` for the NOTAG state) if that row is unnumbered. Multline never writes the per-row marker.
- **Labels are written only when the hull is numbered** (the label code is inside the `numberedType()` test), so a label on a fully unnumbered formula is not emitted.
- Reading: `\nonumber` and `\notag` both produce the NONUMBER state; NOTAG is only reachable from the UI. `\tag{…}` is an ordinary box node inside the cell.
- Adding a row copies the hull's current "numbered" default; in multline the number and label always stay on the last row (`addRow`, `delRow`).

**Conversion** (`InsetMathHull.cpp:mutate`) walks a chain rather than implementing every pair:

```
none <-> simple <-> equation <-> eqnarray <-> align family <-> multline / gather
```

- simple → equation: numbered only if it already had a label. equation → simple: numbering off.
- equation → eqnarray: split each row into three cells at the first relation-class atom (left part, the relation, the rest) (`splitTo3Cols`, `firstRelOp`).
- equation → align family: split into two cells before the first relation (`splitTo2Cols`).
- equation → multline/gather: type change only.
- eqnarray → simple/equation: concatenate all cells of all rows into one cell; keep the first label found (`glueall`).
- eqnarray ↔ align family: change the column count; reducing appends the surplus cells to the last kept cell, increasing uses the relation split (`changeCols`).
- align family → gather/multline: merge to one column. Reverse: split in two at the first relation.
- anything → xxalignat: all rows become unnumbered.
- Between members of the align family: type change only.
- Unsupported pairs are routed through eqnarray "because it handles labels and numbering". `regexp` and `unknown` do not convert.

Inner environments (`aligned`, `split`, `cases`, …) are ordinary nodes inside a hull cell and take no part in this.

---

## 8. `lib/symbols`

### 8.1 Format (`MathFactory.cpp:initSymbols`)

Plain text, one entry per line, whitespace-separated fields, `#` at line start is a comment. There is no quoting and no empty-field syntax (the file uses `x` or `none` as placeholders). Four line shapes:

**(a) Inset keyword line**: `name  class  extra  [requires]`

`class` names the node type (`decoration`, `font`, `big`, `space`, `dots`, `matrix`, `split`, `ref`, `style`, `class`, `oldfont`, `textsize`, `mbox`, `intertext`, `underset`, `overset`). `extra` depends on the class: for fonts it is `mathmode` / `textmode` / `forcetext` (the mode the argument is parsed and written in; `forcetext` also locks it); for `style` it is the numeric style 0–3; for decorations `none` or `everymode`; otherwise `none`.

**(b) Font symbol line**: `name  font  charid[|display-charid]  fallback-id  class  xml  [requires]`

- `font`: one of LyX's internal math font names (`cmm`, `cmr`, `cmsy`, `cmex`, `msa`, `msb`, `wasy`, `stmry`, `esint`, `lyxblacktext`, `lyxsymbol`, …). The line is recognised as this shape precisely because field 2 is a known font name (`MathSupport.cpp:isFontName`).
- `charid`: glyph slot in that TeX-encoded font; an optional second id after `|` is the larger display-style glyph (used for `\sum`, `\int`).
- `fallback-id`: slot in the system Symbol font, 0 if none.
- `class`: `mathord`, `mathalpha`, `mathbin`, `mathrel`, `mathop`, `mathopen`, `mathclose`, `mathpunct`; or `func` (upright operator name, limits never below), `funclim` (operator name with limits in display style), `textmode` (text-mode-only symbol, wrapped in `\lyxmathsym` in math), or `x` (unspecified, treated as ordinary).
- `xml`: MathML/HTML entity or literal character; effectively the Unicode mapping.

**(c) Macro line**: `\def\name{definition}  [requires]` or `\def\name{definition}  extra  xml  [requires]`

A display-only definition composed of other symbols (`\def\implies{\Longrightarrow}`), possibly with parameters (`\def\pmod#1{…}`). The definition is never exported; export writes `\name`. These go into a global macro table and are deliberately hidden from the parser's symbol lookup (`in_word_set` returns nothing for class `macro`), so they are parsed as macro nodes that immediately find their definition.

**(d) Directives**: `iffont <font>` / `else` / `endif` choose between alternatives depending on whether a display font is installed (no nesting); `include_system_file` lets a user file extend the system one.

**`requires`** (last field, optional): the LaTeX package(s) needed, comma-separated for "all of" and `|` for "one of" (`esint|amsmath`). Defaults are filled in from the font: `msa`/`msb` → `amssymb`, `wasy` → `wasysym`. The special value `hiddensymbol` means "known to the parser but not offered in completion".

**"extern"**: there is no such column. The fields that serve external consumers are `xml` (MathML/HTML) and `extra` (class, also used to choose `mi` vs `mo`). The CAS back-ends recognise function names through hard-coded lists in `MathExtern.cpp`.

At load time the font columns are resolved to what will actually be drawn: the listed glyph if the font is available, else the Symbol-font fallback, else a Unicode character found by reverse lookup in `lib/unicodesymbols`, else the command name drawn as red text. First definition of a name wins.

### 8.2 Size

Counted from the file (non-comment lines, both branches of `iffont` blocks included, so a few names appear twice):

| Kind | Lines |
|---|---|
| Font symbol lines | 728 (`msa` 140, `cmsy` 124, `wasy` 116, `stmry` 101, `msb` 93, `cmm` 62, `lyxblacktext` 32, `esint` 23, `cmr` 20, `cmex` 14, `lyxsymbol` 3) |
| — by class | mathrel 261, mathord 123, mathbin 122, x 84, mathop 44, func 22, textmode 18, mathopen 12, mathclose 12, mathalpha 11, funclim 10, mathpunct 3 |
| Inset keyword lines | 165 (decoration 31, font 28, big 22, space 19, dots 12, textsize 10, matrix 9, class 8, ref 6, oldfont 5, style 4, split 4, mbox 3, intertext 2, overset 1, underset 1) |
| `\def` macro lines | about 710, of which about 610 are particle names for the `hepnames`/`hepparticles` packages |
| Conditional directives | 20 |

Companion files: `lib/unicodesymbols` (Unicode ↔ LaTeX command, per mode, used by the exporter and by text-mode parsing), `lib/unicode_alphanum_variants` (bold/italic/script… code points for MathML), `lib/math_conflicts` (commands not allowed in particular hull types, e.g. `\intertext` in an inline formula).

### 8.3 Loading an equivalent table in Rust

- Do not parse the LyX file at run time. Its glyph ids refer to legacy TeX font encodings and its grammar is positional and ad hoc. Convert once, at build time, into a clean table and embed it (`phf` map or a sorted static slice), keyed by command name.
- Suggested record: `name`, `kind` (enum: Symbol, Decoration, Font, Big, Space, Dots, MatrixEnv, SplitEnv, Style, Class, OldFont, TextSize, Box, …), `math_class` (enum incl. Func/FuncLim), `unicode` (from the `xml` field), `mode` (Math/Text/Any), `requires` (small list of package names with any-of groups), `hidden`.
- Replace `font` + `charid` by the Unicode code point and let an OpenType math font supply the glyph and the display-size variant. Keep the class column: it drives spacing and limits placement and is the part that is tedious to recreate.
- Represent composite `\def` entries either as Unicode code points where one exists (most do: the `xml` field is present on the ones that matter) or as a tiny template to render; either way export the command name unchanged.
- Add an arity/argument-signature column. LyX hard-codes argument grammar in the parser and factory (about 70 names); a table-driven signature such as `[opt] {math} {text}` would cover nearly all of them and keeps parser and writer symmetric.
- Decide what "unknown" means explicitly: anything not in the table is preserved as a raw command node.

---

## 9. Round-trip gotchas

Things a naive parser/writer gets wrong, or that LyX itself gets wrong. Items marked *(deduced)* follow from the code paths cited above but were not executed.

**Whitespace and tokens**

1. A control word must be followed by a separator only when a letter comes next. Writing the space eagerly is safe but untidy; omitting it corrupts (`\alphax`). Deferring the decision is the clean solution (5.2).
2. In text mode a space after a control word must become `\ `, or it is swallowed on reload.
3. Spaces are significant in text-mode arguments and meaningless in math; the parser must switch behaviour by the mode of the node being filled, not globally.
4. Spaces after `^`/`_` are dropped by the tokeniser, so `x^ 2` is `x^2`; but a space between an optional and a mandatory argument is not skipped for table-driven commands, so `\sqrt[3] {x}` yields a root with an empty radicand followed by a brace group *(deduced)*.
5. A blank line inside math must never be written; it ends the paragraph in TeX.

**Braces and scripts**

6. `{}` is semantically meaningful and must be preserved, except as an empty script nucleus, where it is dropped on read and regenerated on write.
7. A script with an empty nucleus needs `{}` in front unless it starts its cell.
8. Primes are plain characters. A prime after a superscript needs `{}` in between on output. A prime before `^` becomes the nucleus of the script, so `x'^2` is written `x'^{2}`, which TeX rejects as a double superscript; LyX only avoids this when the user wrote `{x'}^2` *(deduced)*.
9. Scripts are normalised: always braced, superscript before subscript. `x_a^b` reloads as `x^{b}_{a}`. Byte-identical round trip is not a goal; idempotence after the first write is.
10. `{a \over b}`: the group belongs to the infix operator. Keep the group and you get doubled braces on each save; drop a group that did not belong to it and you change meaning. LyX solves it with a per-node "I write my own braces" predicate checked when the group contains exactly that one node.
11. Infix operators take the whole current group so far as numerator. At the top level of a cell that is the entire cell.
12. Old-style switches (`\rm`, `\displaystyle`, `\color{..}`) scope to the end of the group, or to the next `&`/`\\` in a grid. They are stored as a node owning the rest of the group.
13. `[` at the start of content following something that takes an optional argument: after `\\` (guard `{}`), at the start of an `aligned` body (guard `[]`), after a macro with omitted optionals (guard `{}`), inside `\sqrt[..]` (extra braces). Each needs its own writer guard and matching reader tolerance.

**Delimiters**

14. `\left`/`\right` take the next token as delimiter after skipping spaces; `.` is the null delimiter; `\|` must be normalised to one internal name. Control-word delimiters need a separator after them on output.
15. `\big`-family commands are followed by a delimiter that is not a brace argument, and `]` after `\big` inside an optional argument must close the argument rather than be the delimiter.

**Grids**

16. A trailing `\\` in an inner environment creates no row; a trailing `\\\hline` does not either but the rule must be kept. In outer environments LyX keeps the empty row.
17. Trailing empty cells are not written. A column that is empty in every row therefore disappears on reload for environments without a column spec (matrices, align) *(deduced)*.
18. `\\[len]` versus a row that starts with `[`: only an immediately adjacent `[` is the optional argument. If the bracket content is not a valid length it is still consumed and the skip becomes zero, so the bracketed text is lost *(deduced)*.
19. `\\*` must be preserved separately from `\\`.
20. `\hline` position inside a row is not preserved; it is normalised to the row start.
21. Column-spec extras (`@{}`, `p{}`, `>{}`) must be kept verbatim alongside the simple alignment letters. Counting columns by counting letters miscounts letters inside those braces *(deduced)*.
22. `&` or `\\` inside a brace group or an unknown environment silently drops the rest of that group in LyX *(deduced, 4.8)*. A new implementation should keep unknown environment bodies as raw text or as a generic grid.
23. Excess `&`/`\\` in a fixed-shape environment is silently merged into the current cell.

**Hulls**

24. Several source spellings collapse to one output spelling (`$$`, `displaymath`, `equation*` → `\[ \]`; `\( \)` → `$ $`).
25. Starred-ness is derived from row numbering, not stored: an environment with every row `\nonumber`ed is written starred, without the markers.
26. Labels on unnumbered formulas are not written.
27. `\notag` is read as `\nonumber`.
28. The `{n}` argument of `alignat` is recomputed, not preserved.
29. Nested display environments are errors; nested `$…$` inside `\text{}` becomes `\ensuremath{}`.

**Unknown material and errors**

30. Unknown commands do not own their arguments. Editing operations that treat "the command" as a unit must be aware that its arguments are siblings.
31. Unknown environments mark the parse as failed even though the tree is usable; callers that discard on failure lose valid input.
32. An unterminated `\left` loses its content rather than degrading to plain delimiters.
33. On failed paste LyX reparses the text as verbatim characters; a design that instead keeps the successfully parsed prefix would behave differently in visible ways.

**Characters**

34. Non-ASCII characters are stored raw and mapped to commands only on export, with the mapping depending on the current mode. The table for this is separate from the symbol table.
35. `-`, `*`, `:` and friends are stored as characters but spaced as symbols; class comes from a substitute table entry, not from the character node.
36. Digits are never grouped. Anything that needs "a number" (script attachment by a smart editor, MathML `mn`) must derive it.
