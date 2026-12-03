# LyX math editor study 02: cursor, editing and keyboard behaviour

Scope: how the LyX formula editor ("mathed") represents a cursor, moves it, edits around it, and maps keys to actions. Everything here was read from the LyX source tree in `lyx-src/`; locations are cited as `file:function`. Behaviour is described in prose so that an independent implementation can reproduce the feel without copying code.

Terminology used throughout:

| LyX term | Meaning here |
|---|---|
| inset | A node of the formula tree (fraction, script, matrix, symbol, char...). |
| nest inset | An inset that owns one or more cells (`InsetMathNest`). |
| cell | An ordered list of atoms (`MathData`); the editable sequence inside a nest inset. |
| atom | One element of a cell (`MathAtom`, a handle to an inset). |
| hull | The outermost formula inset (`InsetMathHull`): inline `simple`, display `equation`, `align`, `gather`, ... It is itself a grid. |
| nucleus | Cell 0 of a script inset: the base that carries the scripts. |
| LFUN | A named editor command (`LFUN_MATH_INSERT` = `math-insert`). Keys bind to LFUNs. |

Preference flags that change behaviour, with their defaults (`src/LyXRC.h`): `auto_region_delete = true` (typing replaces the selection), `autocorrection_math = false`, `mac_like_cursor_movement = false`, `visual_cursor = true`, `completion_inline_math = true`, `completion_popup_math = true`.

---

## 1. The cursor model

### 1.1 Position = a stack of slices

A document position (`DocIterator`, `src/DocIterator.h`) is a stack of `CursorSlice` values (`src/CursorSlice.h`), outermost first. Each slice says "inside this inset, in cell `idx`, at offset `pos`":

| Field | Meaning in math |
|---|---|
| `inset` | The nest inset this slice is inside. |
| `idx` | Cell index within that inset, `0..nargs-1`. For grids the index is row-major: `idx = row * ncols + col`; `row()`/`col()` are derived. |
| `pit` | Paragraph index. Only meaningful in text; always 0 in math. |
| `pos` | Offset in the cell, `0..lastpos` where `lastpos` = number of atoms. `pos` is a gap between atoms, not an atom. |

The top slice is where editing happens. `nextAtom` is `cell[pos]` (valid if `pos < lastpos`), `prevAtom` is `cell[pos-1]` (valid if `pos > 0`). "Front of a cell" is `pos == 0`; "back of a cell" is `pos == lastpos`. An empty cell has exactly one position, which is both front and back.

Nesting invariant: for every slice except the top one, the atom at `cell[pos]` of that slice is the inset of the next slice. That is, a parent slice always points at the gap immediately before the child inset. `DocIterator::fixIfBroken` walks the stack checking exactly this (plus `idx`/`pos` range) and truncates or clamps when an edit has invalidated it. The editor calls it at the start of every dispatch and after undo.

Two slices of the same inset are ordered by `idx`, then `pit`, then `pos` (`CursorSlice.cpp:operator<`). Slices of different insets cannot be compared; selection code is built to avoid ever needing that.

`StableDocIterator` is the same stack with the inset pointers dropped (just the numbers). It survives content being replaced and is what undo stores.

### 1.2 Cursor = position + anchor + bookkeeping

`CursorData`/`Cursor` (`src/Cursor.h`) add:

- `anchor_`: a full `DocIterator` for the other end of the selection, and a `selection_` flag.
- `mark_`: emacs style "mark is set" mode, makes every movement a selecting movement.
- `x_target_`: remembered horizontal pixel target for vertical movement (-1 = none).
- `beforeDispatchPosX_/Y_`: screen coordinates of the cursor before the current command, used by up/down.
- The dispatch result (was the command handled, what needs redrawing).

Primitive moves:

| Primitive | Effect |
|---|---|
| `push(inset)` | Append a slice for `inset` at idx 0, pos 0. |
| `pushBackward(inset)` | `push` then `inset.idxFirst(cur)` (go to the inset's entry cell, front). |
| `pop()` | Drop the top slice: cursor is now in the parent, in the gap before the inset. |
| `popBackward()` | Same as `pop`, returns false at depth 1. "Leave to the left". |
| `popForward()` | `pop`, then step over the inset: "leave to the right". |
| `posForward()/posBackward()` | `pos +/- 1` within the cell, no entering. |
| `DocIterator::forwardPos()` | Full depth-first traversal step: descend into the next active inset, else step, else next cell, else leave and step over. Used by `bruteFind`, search, etc., not by arrow keys. |

### 1.3 How commands reach insets

`Cursor::dispatch` (`src/Cursor.cpp`) offers a command to the inset of the top slice. If the handler calls `undispatched()`, the top slice is popped and the command (possibly rewritten by the handler, e.g. into `LFUN_FINISHED_FORWARD`) is offered to the parent, and so on outward. If nobody takes it, the cursor is restored to what it was. This "bubble outward by popping" loop is how leaving a formula, vertical movement out of a fraction, and Home/End escalation all work.

Commands flagged `AtPoint` (e.g. `inset-dissolve`) are first offered to the inset immediately after the cursor.

After a handled command, if the cursor changed, `notifyCursorLeavesOrEnters` calls `notifyCursorLeaves` on every inset the old cursor was in and the new one is not (innermost first), then `notifyCursorEnters` on the newly entered ones. With a selection active, the "real depth" is the deepest inset shared by cursor and anchor, so an inset containing the anchor is not considered left. This hook is where empty scripts are cleaned up (section 5.4).

### 1.4 Entering an inset: front and back

Each nest inset decides its entry cells:

| Inset | Enter from left (`idxFirst`) | Enter from right (`idxLast`) |
|---|---|---|
| Default nest (`InsetMathNest`) | cell `firstIdx()` = 0, pos 0 | cell `lastIdx()` = last cell, end |
| Fraction, binom | numerator front | denominator end |
| Script (`InsetMathScript`) | nucleus front | nucleus end (`lastIdx()` is 0) |
| Sideset | nucleus front | nucleus end |
| Root (`\root`) | index cell (idx 1) front | radicand (idx 0) end |
| Overset / underset / stackrel | base cell 0 front | base cell 0 end |
| Grid, incl. hull (`InsetMathGrid:firstIdx/lastIdx`) | first column of the row chosen by vertical alignment: top row for `t`, bottom row for `b`, middle row `(nrows-1)/2` otherwise | last column of that same row, end |
| Sqrt, delim, decoration, brace, font | the single cell | the single cell |

`InsetMathNest::edit(cur, front, entry_from)` pushes and uses `idxFirst` or `idxLast`. A multicolumn continuation cell is never a target; grid code steps back to the owning cell.

### 1.5 Cursor drawing detail

`InsetMathNest::coordOffset`: in an empty cell (drawn as a placeholder box) the caret is shifted right by a third of the box width so it visibly sits inside the box rather than on its left edge.

---

## 2. What each typed character does

Typed characters arrive as `LFUN_SELF_INSERT` and are fed one at a time to `InsetMathNest::interpretChar` (`src/mathed/InsetMathNest.cpp`). Order of processing for one character `c`:

1. If autocorrect is enabled, `pos != 0` and there is no selection: try `math_autocorrect(cur, c)`; if a rule fires, stop (section 11).
2. If `c` is `^` or `_`: grab and erase the selection now, keeping its LaTeX text.
3. Clear the vertical-movement x target.
4. If in macro mode: follow the macro-mode table (section 3).
5. If there is a selection and `c` is a space: just drop the selection (nothing deleted, nothing inserted).
6. If `c` is a backslash: start macro mode (section 3).
7. Otherwise apply `selClearOrDel`: delete the selection (default) or just deselect, depending on `auto_region_delete`.
8. Apply the table below.

A multi-character `self-insert` argument is first offered whole to `interpretString` (handles `\limits`, `\nolimits`, `\hline`, and completing a `\bigl`-style prefix with a delimiter); otherwise it is typed character by character.

"Mode" below is the inset's `currentMode()`: MATH inside ordinary math, TEXT inside `\text`, `\mbox`, text font insets and the like, UNDECIDED otherwise. `interpretChar` distinguishes "not TEXT" from "not MATH", noted where it matters.

| Char | Math mode | Text-in-math mode | Notes |
|---|---|---|---|
| letter, digit, punctuation, operators `+ - = < > / * ( ) [ ] | , . ; : ! ? @ '` | Insert an `InsetMathChar` atom | Same | No pairing, no auto-sizing; `(` is just a character. `'` is an ordinary char atom (prime rendering is a drawing matter). |
| `^` | Superscript logic (section 5) | Inserts `\textasciicircum` | In regexp hulls: `\mathcircumflex`. |
| `_` | Subscript logic (section 5) | Inserts literal `\_` | |
| `\` | Start macro mode | Same | In regexp hulls and inside an unfolded macro name: inserts a `\backslash` symbol instead. |
| space | See section 8: cycle a preceding space inset, else leave the current inset to the right | Insert a space char unless that would make two adjacent spaces | With a selection: only deselects. |
| `{` | Literal `\{` (special-char inset) | Same | The TeX group `{...}` is obtained with `\{` in macro mode, see section 3. |
| `}` | Literal `\}` | Same | |
| `&` | Literal `\&` | Same | Does NOT create a column; columns come from `tabular-feature append-column`. |
| `$` | Literal `\$` | Same | Does not toggle math. |
| `#` | Literal `\#` | Same | |
| `%` | Literal `\%` | Same | |
| `~` | Inserts `\sim` | Inserts `\textasciitilde` | |
| `"` | Plain `"` char (`quote-insert` is rerouted to `interpretChar('"')`) | Same | No smart quotes in math. |
| newline char | Ignored | Inserted | Real line breaks come from `newline-insert`. |
| Unicode char that LaTeX only supports in text (`Encodings::isUnicodeTextOnly`) | Wrapped in `\text{}`; if the atom to the left is already a `\text` inset, appended to it; cursor stays outside, after it | Plain char | Only when mode is exactly MATH. |
| dead-key circumflex (`LFUN_ACCENT_CIRCUMFLEX` with no argument) | Same as typing `^` | | Other accent LFUNs are swallowed in math. |

If `interpretChar` returns false (only the space case at the very end of things), the handler converts the command to `LFUN_FINISHED_FORWARD`, i.e. the cursor leaves the inset to the right.

Undo: one undo record per character (`recordUndoSelection`) unless in macro mode (section 12).

---

## 3. Macro mode: typing `\name`

### 3.1 Representation

Macro mode has no separate state variable. Typing `\` inserts an `InsetMathUnknown` atom whose name is `"\"`, marked not-final, and which remembers the LaTeX text of the selection that was active (`InsetMathUnknown::selection`). The editor is "in macro mode" exactly when the atom immediately left of the cursor is a not-final unknown inset (`Cursor::inMacroMode`). `activeMacro()` returns it, `macroName()` its name including the backslash. It is drawn as red text.

Consequence worth knowing: if the cursor is moved away by the mouse (which does not close macro mode), the red `\nam` fragment stays in the formula, and putting the cursor right after it again resumes macro mode.

### 3.2 Starting

`interpretChar('\\')`:
- If the selection spans several cells, it is first reduced to the whole current cell (`cap::reduceSelectionToOneCell`).
- Undo is recorded at inset level, the selection is grabbed as LaTeX and erased, and the unknown inset `"\"` holding that text is inserted.
- `ert-insert` in math does the same thing.

### 3.3 While in macro mode

`interpretChar` when `cur.inMacroMode()`:

| Situation | Result |
|---|---|
| ASCII letter | Appended to the name. No undo record. |
| `*` and `name*` is a known command or macro (e.g. `\hspace*`) | Appended to the name. |
| Name is `\#` and a digit 1-9 arrives | Replaced by macro argument placeholder `#n` (only useful in macro definitions). Any other char after `\#` just discards it. |
| Name is just `\`, char `\` | `\backslash` symbol (`\textbackslash` in text mode). |
| Name is just `\`, char `^` (math mode) | `\mathcircumflex` symbol. |
| Name is just `\`, char `{` | A brace inset (TeX group `{...}`) containing the remembered selection; cursor placed inside (or after, if it received content). |
| Name is just `\`, char `%` | A comment inset containing the remembered selection. |
| Name is just `\`, char `#` | Name becomes `\#`, waiting for a digit. |
| Name is just `\`, any other char (space `, ; : ! _ & $ |` ...) | The one-character command `\c` is created via the factory: `\,` `\:` `\;` `\!` and `\ ` are spaces, `\_ \& \$` are literal specials, `\|` is the double bar, and so on. |
| Name is a `\big`-family command (`\bigl`, `\Bigr`, `\biggm`, ...) and the char is a valid delimiter (`{`/`}` are read as `\{`/`\}`) | Replaced by a fixed-size delimiter atom (`InsetMathBig`). |
| Name is `\smash`, char `[` | The name is finalized as-is and `[` typed after it (so `\smash[t]` can be written). |
| Space, name longer than `\` | Handled before `interpretChar` in the `LFUN_SELF_INSERT` case: close macro mode; if something was inserted, call `editInsertedInset` (enter it). The space itself is consumed. |
| Anything else (digit, operator, `{`, ...) | Close macro mode. If that inserted an active nest inset, enter it at the front. Then if the char was `{`, insert an empty brace inset and enter it; otherwise process the char again in normal mode. |

So `\alpha+` gives alpha then plus; `\frac1` gives a fraction with `1` typed into the numerator; `\frac` + space gives a fraction with the cursor in the numerator.

### 3.4 Closing: `Cursor::macroModeClose(cancel)`

1. Mark the unknown inset final, read its remembered selection (parsed back to atoms) and its name, and remove it from the cell.
2. If the name is only `\`, or `cancel` is true: stop, return false. Nothing is inserted and the remembered selection is lost.
3. Offer the full string to the enclosing inset's `interpretString`:
   - `\limits` / `\nolimits`: applied to the atom on the left if it is an operator; otherwise a status message "Cannot apply ... here".
   - `\hline` inside a grid: adds a horizontal line above the current row, if the grid allows it.
4. Check `math-insert \name` is enabled in this context (e.g. the hull type may forbid some insets). If not, stop and return false: the name silently vanishes.
5. Build the atom: a user macro instance if the document defines `name`, else whatever the math factory makes of `name`. Known names give their dedicated inset (symbol, frac, sqrt, font, matrix, ...). Unknown names still produce a macro inset with that name, which renders as an unresolved `\name`.
6. Place the remembered selection:
   - User macro with at least one argument: the selection is inserted after the macro so that it is taken as its first argument (wrapped in a brace inset if it is more than one atom or is a script).
   - Any other active nest: appended to the inset's first cell.
7. Mode repair: a math-only atom created inside text mode is wrapped in `\ensuremath{}`; a text-mode atom created inside math mode is wrapped in `\text{}` (except fonts, sizes, `\mbox`, `\intertext`, `\underbar` and user macros). Otherwise it is inserted plainly. Cursor ends just after the new atom.
8. Return true.

`editInsertedInset` (used after Space and by wrapping commands): step back, enter the inset at its first cell; if that cell is non-empty (because the selection was put there) move to the next cell; if there is no next cell, leave to the right. So "select `abc`, type `\frac` Space" yields `abc` over an empty denominator with the cursor in the denominator, and "select, `\sqrt` Space" leaves the cursor after the root.

### 3.5 What terminates macro mode

| Trigger | Outcome |
|---|---|
| Space | Close and enter the new inset. |
| Any non-letter char | Close, then handle the char (table 3.3). |
| Left/Right (with or without Shift/Ctrl) | Close. If the close inserted something, the cursor does not additionally move on this keypress. |
| Up/Down | Close only; no movement on this keypress. |
| Home/End, Tab/Shift-Tab | Close, then perform the move. |
| Escape | Cancel: the fragment is discarded, nothing inserted (the selection it swallowed is not restored, short of undo). |
| Any command that inserts (`math-insert`, `math-delim`, paste, ...) | `Cursor::insert` / `niceInsert` close macro mode first. |
| `^` or `_` | `script()` closes it first, except right after a bare `\` (table 3.3). |

### 3.6 Backspace/Delete in macro mode

`Cursor::backspace`: if the name has more than one character, drop its last character. If only `\` is left, the normal rule deletes the unknown atom itself, ending macro mode. No undo record is taken for these (the whole macro-typing episode is one undo step). `Cursor::erase` (Delete) does nothing at all in macro mode.

### 3.7 Completion

`InsetMathNest::completionSupported` is true only in macro mode; the prefix is the current name. The candidate list (`MathCompletionList`) is the document's macros, then global macros and all non-hidden known command names, sorted. Inline completion and a popup are both on by default. Tab is bound to `completion-accept` first. `insertCompletion` appends the remainder to the name and, if the completion is final, issues a space keystroke, so accepting `\fr` -> `\frac` also enters the fraction. It records undo at inset level.

---

## 4. Cursor movement

All handlers live in `InsetMathNest::doDispatch`; the mechanics are `Cursor::mathForward`, `Cursor::mathBackward`, `Cursor::upDownInMath`.

### 4.1 Left / Right

Math is always left-to-right; with the default visual cursor Right = forward. The handler does: `selHandle(shift)`, clear x target, then "close macro mode, else move, else emit `LFUN_FINISHED_*`".

Forward step (`mathForward`, non-word):

1. Not at the end of the cell:
   - If the next atom is enterable (`openable`), enter it at its front (table 1.4).
   - Otherwise step over it.
2. At the end of the cell: ask the inset `idxForward`. If it moves to another cell, done.
3. Otherwise, if the parent is still a math inset, leave to the right (cursor after this inset).
4. Otherwise return false: the handler turns the command into `LFUN_FINISHED_FORWARD`/`RIGHT` and marks it undispatched; the enclosing text places the cursor after the formula.

Backward is the mirror image: enter the previous atom at its back, `idxBackward`, leave to the left.

`openable(atom)`: it has cells, is not locked, and, while a selection is active, it is the very inset that lies on the anchor's path at this depth. So shift-arrows never dive into a new structure; they skip it as a unit (section 6).

Per-inset horizontal cell order (`idxForward` / `idxBackward`):

| Inset | Right at end of a cell | Left at front of a cell |
|---|---|---|
| Default nest | next cell, front; from the last cell: leave | previous cell, end; from cell 0: leave |
| Fraction (`\frac` family), binom | always leave (never numerator -> denominator) | always leave |
| Unit fractions (`\unitfrac` with 3 cells, `\unit`) | step to the designated neighbour cell | mirror |
| Script | always leave | always leave |
| Root | index -> radicand front; radicand -> leave | radicand -> index end; index -> leave |
| Grid / hull | next column of the same row; at the last column: leave the grid | previous column; at column 0: leave |
| Sideset | left scripts -> nucleus -> right scripts | mirror |

Resulting traversals worth pinning down:

- Fraction: entering from the left lands in the numerator; Right at its end exits after the fraction. Entering from the right lands at the end of the denominator; Left at its front exits before the fraction. Numerator <-> denominator is done with Up/Down or Tab.
- Script `x^2`: Right from before it goes: into nucleus before `x`, after `x`, then out after the whole script inset. The exponent is skipped by Left/Right from outside. From inside the exponent, Right at its end exits after the inset, Left at its front exits before the inset (in front of the base). Scripts are reached with Up/Down (4.2), by typing `^`/`_` again (section 5), or with the mouse.
- Matrix: Right at the end of the last column exits the matrix instead of wrapping to the next row.
- `\overbrace`/`\underbrace` carrying a label (a script inset whose nucleus ends in such a decoration): one step goes straight into the decoration's cell and one step leaves both, so the user does not have to cross an invisible intermediate nucleus position (`mathForward`, bug 2264 special case).

### 4.2 Up / Down

Handler: if in macro mode, close it and stop. Else `selHandle(shift)` and call `upDownInMath(up)`; on failure mark undispatched so the parent tries (the dispatch loop pops one level each time; eventually the surrounding text moves a line).

`upDownInMath` algorithm:

1. Horizontal target: if none is remembered, remember the current x (the x from before this command). It persists across consecutive vertical moves and is cleared by horizontal moves and typing.
2. Neighbouring scripts (only without a selection):
   - If the atom on the left is a script inset that has a script in the requested direction, enter that script cell at its end.
   - Else if the atom on the right is one, enter that script cell at its front.
   - Each attempt is kept only if the new caret y really is above (for Up) or below (for Down) the old caret; otherwise it is undone.
3. Ask the current inset `idxUpDown(cur, up)`. If it moves the cursor to another cell, then (without a selection) refine with `bruteFind`: scan every position in that cell, descending into nested insets, and take the one closest in screen distance to (target x, old y); ties go to the later position.
4. Otherwise pop to the parent (cursor before this inset); if the caret is now higher (Up) or lower (Down) than before, accept that.
5. Otherwise restore and report failure.

`idxUpDown` per inset:

| Inset | Up | Down |
|---|---|---|
| Fraction / binom | from denominator to numerator, pos by x target | from numerator to denominator |
| Script, in nucleus | to the superscript front, but only if it exists and the cursor is at the nucleus end (or at the nucleus front when limits are displayed above/below) | same for the subscript |
| Script, in superscript | fail (bubble out) | to the nucleus end |
| Script, in subscript | to the nucleus end | fail |
| Root | radicand -> index end | index -> radicand front |
| Overset | base -> over cell | over -> base |
| Stackrel (3 cells) | under -> base -> over | over -> base -> under |
| `\cancelto` | to the target cell end | to the body front |
| Grid / hull | previous row, same column, pos by x target; fail on row 0 | next row; fail on last row |
| Default nest | fail | fail |

Because of step 3, moving from a denominator up into a numerator can land inside a nested structure there, at the visually nearest slot.

With Shift held, step 2 is skipped and `bruteFind` is not used; the cell change plus the anchor rules of section 6 produce the selection.

### 4.3 Home / End

`LFUN_LINE_BEGIN` (Home), escalating on repeated presses: (1) to the front of the cell; (2) if already there, to the first column of the current row; (3) if already there, to cell 0 of the inset; (4) if already there, emit `LFUN_FINISHED_BACKWARD`, which leaves the inset to the left. End is symmetric (end of cell, last column of the row, last cell, leave right). Macro mode is closed first. Shift variants extend the selection. Grids override with the same logic expressed in idx arithmetic.

### 4.4 Tab / Shift-Tab

Tab is `command-alternatives completion-accept; cell-forward; ...`. `LFUN_CELL_FORWARD`: drop the selection, close macro mode, go to the next cell in index order (front). From the last cell: if the inset has a single cell, leave it to the right; otherwise wrap to `firstIdx()`. `LFUN_CELL_BACKWARD`: previous cell, at its front (at its end with mac-like movement); from cell 0 wrap to the last cell, or leave to the left for a one-cell inset.

So Tab cycles numerator <-> denominator, walks a matrix row-major and wraps, steps from a nucleus into its script, and exits `\sqrt{}`.

### 4.5 Word movement (Ctrl+Left/Right)

`mathForward(word=true)` never enters insets. It skips the run of atoms that share the math class of the next atom, then, if what follows is a binary operator, relation or punctuation, skips that run too. Backward: skip the run sharing the class of the previous atom; if that class was bin/rel/punct, also skip the run before it. The design goal stated in the source is idempotence: forward-backward-forward equals forward. At a cell edge it behaves like a single-character move (other cell or leave).

### 4.6 Leaving and entering the formula

- `LFUN_FINISHED_BACKWARD/LEFT` received by a math nest: the popped cursor (in front of the child) becomes the cursor. `LFUN_FINISHED_FORWARD/RIGHT`: step over the child first.
- Escape: clear the selection if there is one; else cancel macro mode; else leave the current inset to the right (one level per press).
- Space at "nothing better to do" also leaves to the right (section 8).

---

## 5. Scripts

### 5.1 Data model

`InsetMathScript` has 1 to 3 cells: cell 0 the nucleus; with two cells, cell 1 is the single script and a flag says whether it is the superscript; with three, cell 1 is super and cell 2 is sub. `ensure(up)` creates the requested script cell if missing (moving an existing subscript to slot 2 when a superscript is added). `removeScript(up)` does the reverse.

### 5.2 `^` and `_` (`InsetMathNest::script`)

Before this runs, any selection has been cut out and kept as LaTeX text (step 2 of section 2). The selection becomes the content of the script, not its base.

| Situation at the cursor | What happens |
|---|---|
| Macro mode with bare `\` | `^` inserts `\mathcircumflex`; `_` inserts a literal underscore. |
| Cursor is inside the nucleus of a script inset (anywhere in cell 0) | Use that inset: `ensure(up)`, jump to that script cell at its front. No new inset. |
| The atom left of the cursor is a script inset | Enter it: `ensure(up)`, jump to the requested script cell at its end. Typing `x^2` then (after leaving) `_` adds a subscript to the same inset; typing `^` again when a superscript exists just moves into it. |
| `pos == 0` (nothing to the left) | Insert a new script inset with an empty nucleus, enter script cell front. |
| Any other atom to the left | That single atom is replaced by a script inset whose nucleus is the atom; enter script cell front. Only one atom becomes the base: after `ab`, `^` scripts `b`; after a fraction or `\left(..\right)` inset the whole inset is the base; after a typed `)` only the parenthesis character is. |

Then the saved selection text is inserted in the script cell (`niceInsert`) and the anchor is reset. Undo is recorded at inset level because the parent cell's atom is replaced. `math-superscript`, `math-subscript` and `math-insert ^`/`_` are the same code path.

Typing `^` or `_` inside a script cell (not the nucleus) applies the same table within that cell, producing nested scripts.

### 5.3 Moving in and out

- Leaving with Right from the end of a script cell lands after the script inset; Left from the front lands before it (section 4.1). Space also leaves to the right (section 8).
- Down from a superscript / Up from a subscript goes to the nucleus end.
- From outside: Up or Down next to a script inset enters the matching script (section 4.2 step 2). From the nucleus end Up/Down enter the scripts.

### 5.4 Automatic cleanup (`InsetMathScript::notifyCursorLeaves`)

When the cursor leaves a script inset:
- If it has both scripts and exactly one is empty, that script cell is removed.
- If all its script cells are empty, the script inset is dissolved: replaced in the parent by the contents of its nucleus.

Both record an inset-level undo step. Effect: typing `x^` and moving away leaves plain `x`, never an empty exponent.

### 5.5 Limits vs nolimits

Whether scripts are drawn above/below is decided per script inset at layout time (`hasLimits`): take the last atom of the nucleus; if its `limits()` state is AUTO use its default (operators such as `\sum` default to limits in display style, `func` names never, everything else never), otherwise use the explicit state. An integral-type symbol reports its own default.

`math-limits [limits|nolimits|auto]` (`LFUN_MATH_LIMITS`) targets, in order: the atom right of the cursor if it is of operator class, else the atom on the left, else the last atom of the cell. With an argument it sets that state. Without an argument it toggles: if the state is explicit, back to AUTO; if AUTO, to the opposite of the current default. It is disabled when no operator is found. A script inset forwards `limits()` to the last atom of its nucleus. Typing `\limits`/`\nolimits` in macro mode applies to the atom on the left.

Limits also affect navigation: with displayed limits, Up/Down from the front of the nucleus (not only its end) enter the scripts.

---

## 6. Selection

### 6.1 Anchor and normalisation

Starting a selecting move calls `selHandle(true)`: if not already selecting, the anchor is set to the current full position and the flag turned on. A non-selecting move calls `selHandle(false)`: the selection is saved to the primary-selection buffer (`cap::saveSelection`) and dropped, anchor reset.

The cursor may end up shallower than the anchor (e.g. Shift+Right at the end of a numerator pops out of the fraction). The effective anchor is computed at the cursor's depth (`CursorData::normalAnchor`): take the anchor's slice at that depth; if the anchor is deeper than the cursor and the cursor's top slice is at or before that slice, advance the slice by one position. In words: the inset that contains the anchor counts as wholly selected, on whichever side the cursor went. `selBegin`/`selEnd` are the min/max of the cursor's top slice and this normalised anchor, so a selection is always a range inside one inset at one depth.

Invariants:
- During keyboard selection the cursor is never deeper than the anchor: `openable` forbids entering any inset except the one on the anchor's path, so moving back toward the anchor re-enters the structure and shrinks the selection naturally, while other structures are stepped over whole.
- `setSelection()` turns the flag off again if cursor and normalised anchor coincide.
- For mouse and programmatic selection `setCursorSelectionTo(dit)` normalises the target the other way round: it truncates the target position to the deepest level shared with the anchor (stepping after the inset it was in if that inset lies after the anchor).

### 6.2 Multi-cell selections

If `selBegin.idx != selEnd.idx` the selection covers whole cells:
- In a grid: the rectangle spanned by the two cells (`cap::region` takes min/max of rows and columns).
- In a non-grid nest: all cells from the lower to the higher index.

Partial contents of the end cells are not distinguished; operations act on entire cells. `grabSelection` returns the cells' LaTeX joined with `&` between columns and `\\` between rows. `eraseSelection` empties the cells (it does not remove rows or columns) and puts the cursor at pos 0. Shift+Up/Down in a fraction or matrix produces such selections.

### 6.3 Mouse

- Press (`lfunMousePress`): the hit test `editXY` picks the nearest cell by distance, sets pos from x (`MathData::x2pos`: nearest gap, but always the left side of a nested inset the click will descend into), and recurses into an atom that covers the point. Then `moveToClosestEdge`: if the cursor sits before an atom and the click was right of its midpoint, step after it (not done before atoms that open a dialog, such as spaces). Shift+click extends the selection. Right-click inside the selection keeps it for the context menu. Middle click pastes the primary selection.
- Drag (`lfunMouseMotion`): motions that fall into an inset not on the anchor's path are bubbled outward, then the cursor is set and `setSelection` applied; the anchor is never reset during a drag.
- Double click (and `word-select`): select the whole current cell. Triple click: select all cells of the current inset.

### 6.4 Select all (Ctrl+A, `inset-select-all`)

Progressive: first press selects the current cell. If whole cells are already selected, the next press selects the enclosing inset from outside (one atom in the parent cell). Repeating grows outward level by level (`BufferView.cpp`, `LFUN_INSET_SELECT_ALL`).

### 6.5 Wrapping the selection in a new structure

Core routine `Cursor::handleNest(atom)`: cut the selection as LaTeX, parse it into the atom's first cell (text-mode parsing if the selection was in text mode), insert the atom, then `editInsertedInset` (go to the first empty cell after the filled one, or leave to the right if there is none).

| Command with `abc` selected | Result and cursor |
|---|---|
| `math-delim ( )` | `(abc)` as a delimiter inset, cursor after it. Disabled for multi-cell selections. |
| `math-insert \frac` or typing `\frac` Space | `abc` in the numerator, cursor in the empty denominator. |
| `math-insert \sqrt`, `\hat`, `\overline`, font commands | `abc` inside, cursor after the inset. |
| `math-insert x_y^z` (a single multi-cell inset given with content) | The selection replaces the content of its cell 0. |
| `^` / `_` | `abc` becomes the script content of whatever precedes it (section 5.2). |
| `math-mode` (Ctrl+M inside math) | `abc` moved into a new `\text{}`; cursor inside it. |
| `math-bigdelim` | Two separate fixed-size delimiter atoms are inserted around the selection (no enclosing inset); cursor after the content. |
| typing an ordinary character | Selection replaced by the character. |
| Space | Selection merely dropped. |

`math-insert` without a selection: the argument is parsed; if it is exactly one atom it is inserted and entered at its first cell, otherwise the atoms are inserted and the cursor ends after them (`Cursor::niceInsert`). If the single atom is a user macro with N mandatory arguments, N empty brace insets are placed after it and the cursor stands before the first.

With a multi-cell selection, `InsetMathNest::handleNest` applies the wrap to each selected cell separately (each cell is selected in turn and wrapped).

Font commands (`font-bold` -> `\mathbf`, `font-emph` -> `\mathcal`, `font-noun` -> `\mathbb`, `font-roman`, `font-sans`, `font-typewriter`, `font-frak`, `font-ital`, text variants in text mode) go through `handleFont`: normally a wrap as above; but if the cursor is already inside an inset of that same font the command toggles it off for what follows (`Cursor::handleFont`): at the front of the cell the cursor steps out to the left, at the end it steps out to the right, in the middle the cell is split so that the part before the cursor stays in a font inset and the cursor sits between the halves; an empty font inset is simply removed.

### 6.6 Cut, copy, paste (`src/CutAndPaste.cpp`, `InsetMathNest::doDispatch`)

The clipboard format for math is LaTeX text. There is no structural clipboard; pasting reparses.

- Copy: `cap::copySelection` stores `grabSelection` (LaTeX of the range) as a one-paragraph cut-stack entry and on the system clipboard. Multi-cell selections are stored as text with column separators replaced by spaces.
- Cut: record undo (cell level, or inset level if several cells), copy, then `eraseSelection`. The cursor is normalised afterwards.
- Paste into a plain nest: replace the selection, take the text (the system clipboard's plain text if it is newer than LyX's own cut, else the chosen cut-stack entry), parse it as math (as text if the cursor is in text mode; `clipboard-paste` parses verbatim), insert. A single pasted inset is not entered. Inside an unfolded macro name backslashes are stripped. Then the selection is cleared and the undo run is closed (`finishUndo`).
- Paste into a grid (`InsetMathGrid::doDispatch`): the text is parsed into a scratch 1x1 grid, which grows if the text contains `&` and `\\`. One cell: insert at the cursor. Several cells: distribute starting at the cursor's cell, each piece inserted at the cursor's pos (clamped) of its target cell; if the pasted block is wider than the remaining columns, columns are appended; if taller, rows are appended. `\hline`s in the pasted text become row lines where the grid supports them, otherwise literal `\hline` atoms.

---

## 7. Backspace and Delete

The default bindings pass the argument `confirm`, which makes "big" things need two presses. The handlers (`LFUN_CHAR_DELETE_BACKWARD/FORWARD`; the word variants are identical in math) record undo at cell level, or at inset level when the cursor is at the relevant cell edge, then call `Cursor::backspace(force)` / `Cursor::erase(force)` with `force = false`. If these return false, a forward delete is dispatched to the surrounding text, which removes the formula itself.

`confirmDeletion()` is true for every nest inset with cells (fractions, scripts, roots, delimiters, matrices, fonts...) and for a non-empty hull; false for chars, symbols, spaces.

### 7.1 Backspace (`Cursor::backspace`)

| Context | Result |
|---|---|
| Selection active | Erase the selection (section 6.2 rules for multi-cell). |
| Macro mode | Shorten the name; at bare `\` remove the fragment (section 3.6). |
| Middle/end of a cell, simple atom on the left | Delete it. |
| Middle/end of a cell, nest inset on the left | First press: select that atom (anchor at the old position, cursor before it), nothing deleted. Second press: the selection rule deletes it. |
| Front of an empty cell, inset has exactly one cell (empty `\sqrt{}`, empty delimiters, empty font...) | Leave to the left and delete the empty inset. |
| Same, but the inset is the hull itself (empty formula) | Return false: the formula is deleted from the text. |
| Front of a cell, cell non-empty or inset has several cells | Dissolve (`pullArg`): the inset is replaced in its parent by the contents of the current cell only; the cursor ends in front of those contents. Other cells are discarded. Examples: at the front of a numerator the fraction becomes the numerator; at the front of a denominator it becomes the denominator; at the front of `\sqrt{x+1}` you get `x+1`; at the front of an exponent the script inset becomes the exponent contents (the base is dropped); at the front of the cell of a delimiter inset the delimiters vanish. |
| Front of a cell of an `eqnarray`/`align`/`flalign` hull | No dissolve: behaves as a plain Left (moves to the previous cell or out). |
| Front of a cell of another hull type | `pullArg` pops out of the formula; since the parent is text nothing is restructured. Net effect: the cursor moves in front of the formula. |

### 7.2 Delete (`Cursor::erase`)

| Context | Result |
|---|---|
| Macro mode | Nothing. |
| Selection active | Erase the selection. |
| Before a simple atom | Delete it. |
| Before a nest inset | First press selects it (cursor after it), second deletes. |
| End of a cell in a grid, and the rest of the grid in row-major order for one full row's worth of cells is empty (`InsetMathGrid::idxDelete`), not in the last row | That empty stretch is removed as a row: effectively "join with the empty next line". |
| End of an empty cell of a one-cell inset | Leave left and delete the inset (hull: delete the formula). |
| End of a cell in a grid otherwise (`idxGlue`) | In the last column: the entire next row is appended into this cell and that row deleted. In another column: the next cell's contents are appended to this one and the following cells of the row shift left, the last becoming empty. |
| End of a cell in a non-grid multi-cell inset (fraction...) or a non-empty single cell | Nothing. |
| Hull, end of the last column of a row (`InsetMathHull::doDispatch`) | First press removes the row's label if it has one; next press turns off the row's equation number; only then the grid rules apply. |

### 7.3 Related commands

- `inset-dissolve` (no default key in math): same `pullArg` as above, available when the cursor is inside the inset or directly before it; disabled for the hull and for macro templates.
- `line-delete-forward` (Ctrl+K) inside a grid: delete the current row if there is more than one; cursor clamped.
- Empty scripts are removed automatically on leaving (section 5.4).

---

## 8. Space key

In math mode (`interpretChar`, space branch), in order:

1. Selection active: drop the selection, do nothing else.
2. Macro mode: finish the command and enter it (section 3).
3. The atom on the left is a math space inset: cycle its size (`InsetMathSpace::incSpace`).
4. Otherwise: leave the current inset to the right (`popForward`). Inside a script, numerator, root, etc. this is the quick way out. At the top level of the formula it leaves the formula, landing in the text after it.

In text-in-math mode a space is inserted, except that two adjacent spaces are refused (not before or after an existing space).

Explicit spaces: `math-space` (Ctrl+Space, also Alt+M Space) inserts a thin space `\,`; with arguments it takes a name and optional length. `space-insert` in math maps `normal` to `\ `, `protected` to `~`, `thin|med|thick`, `quad`, `qquad`, `enspace`, `enskip`, the negative spaces, `hfill`, and `hspace <len>`.

Cycle order when Space is pressed repeatedly after a space inset (entries of equal width and invisible ones are skipped): thin `\,` -> medium `\:` -> thick `\;` -> `\quad` -> `\qquad` -> `\hfill` -> `\hspace*{1em}` -> `\hspace{1em}` -> normal `\ ` -> negative thin `\!` -> negative medium -> negative thick -> thin again. Clicking a space inset opens its dialog instead of placing the cursor after it.

---

## 9. Delimiters

- There is no auto-matching. Typing `(`, `[`, `|`, `)` inserts plain character atoms; typing `{` or `}` inserts literal `\{`, `\}` atoms. Nothing is paired, resized or balanced on input.
- A stretchy `\left ... \right` pair is one inset, `InsetMathDelim`, with a single cell. It is created by `math-delim [left] [right]` (defaults `(` and `)`; each side may be a character or a LaTeX name such as `langle`; `.` draws nothing, per `MathSupport.cpp`), by the delimiter dialog, or by parsing pasted LaTeX. With a selection it wraps it and the cursor lands after the inset; without one, the cursor lands inside. Disabled when the selection spans several cells.
- Default keys: Alt+M then `(`, `[`, `{`, `<` (angle), `>` (reversed angle), `|`.
- Being a nest inset it needs two Backspace presses from outside; Backspace at the front of its cell dissolves it and keeps the contents.
- Fixed-size delimiters are separate atoms (`InsetMathBig`): `math-bigdelim lsize ldelim rsize rdelim` inserts the left and right atoms around the selection or cursor; either side may be absent. In macro mode, `\bigl` followed by a delimiter character produces one. If autocorrect is on, typing `*` after `(` cycles `(` -> `\bigl(` -> `\Bigl(` -> `\biggl(` -> `\Biggl(` -> `(`.
- Because `(` typed by hand is only a character, `^` after a hand-typed `)` attaches to the parenthesis alone, while `^` after a delimiter inset attaches to the whole group.

---

## 10. Grid editing

Grids are matrices/arrays, `cases`, `substack`, `split`/`aligned` and the multi-line hull types. Row and column structure is changed only by commands, never by typing `&`.

### 10.1 New line and cell split

- `newline-insert` (Ctrl+Return) in a grid (`InsetMathGrid`, `LFUN_NEWLINE_INSERT`): a row is added below; everything after the cursor moves down: the columns to the right of the cursor move to the new row, and the current cell is split at the cursor with its tail going to the same column of the new row. The cursor goes to the front of that cell.
- In a hull of type `simple` or `equation` the same key first mutates the formula to `align` (or `eqnarray` when amsmath is switched off), then relocates the cursor into the cell that now holds its old position (the split at the first relation symbol moved content), then inserts the line.
- Plain Return (`paragraph-break`) is disabled inside a hull and does nothing.
- `cell-split`: the tail of the current cell after the cursor is moved to the front of the next cell; the cursor follows. Disabled in the last cell. (Its historical Ctrl+Tab binding is shadowed by buffer switching in the CUA bindings.)

### 10.2 `tabular-feature <op> [n]`

Handled in `InsetMathGrid::doDispatch`, always with an inset-level undo record; the cursor must be inside the grid.

| Op | Effect |
|---|---|
| `append-row [n]` | Add n empty rows below the current row. |
| `delete-row [n]` | Delete the current row n times (never the last remaining row); selection cleared; cursor to pos 0, idx clamped. |
| `copy-row [n]` | Duplicate the current row below; cursor keeps its row/column. |
| `swap-row` | Swap with the next row (with the previous if on the last row). |
| `append-column [n]` | Add n columns after the current one. |
| `delete-column [n]` | Delete the current column (never the last); column index clamped. |
| `copy-column` | Duplicate the current column to its right. |
| `swap-column` | Swap with the next column (previous if on the last). |
| `add-hline-above` / `-below`, `delete-hline-above` / `-below` | Increment/decrement the line count on the corresponding row boundary. |
| `add-vline-left` / `-right`, `delete-vline-left` / `-right` | Same for column boundaries. |
| `align-left` / `align-center` / `align-right` | Horizontal alignment of the current column. |
| `valign-top` / `valign-middle` / `valign-bottom` | Vertical alignment of the whole grid relative to the baseline (also decides the entry row, table 1.4). |

Restrictions reported through `getStatus` (the command is greyed out with a message): no row delete/swap with one row; no column delete/swap with one column; no deleting a line that is not there; `cases` and `substack` have a fixed column count and no vertical lines; `substack` is always centred; AMS matrices, `split` and hulls take no vertical lines; `gathered` takes no extra column; hulls accept row changes only for multi-line types and column changes only for the align family, and no alignment changes.

### 10.3 Hull-level commands (`InsetMathHull::doDispatch`)

- `math-mutate <type>`: convert between `none`, `simple`, `equation`, `eqnarray`, `align`, `alignat`, `xalignat`, `xxalignat`, `flalign`, `multline`, `gather`. Conversions travel along a chain using `eqnarray` as the pivot. Going to more columns splits each row at its first relation symbol (and for 3 columns isolates that one symbol in the middle column); going to fewer columns concatenates cells; going down to a single cell glues everything and keeps the first label. The cursor keeps its (row, column) if that still exists, otherwise it is clamped; the selection is cleared.
- `math-display`: toggle inline <-> display; the cursor is reset to the start if its cell was merged away.
- `math-number-toggle`: number all rows or none (multline: only its last row); removing numbers deletes labels. `math-number-line-toggle`: the current row only. Both need a display formula.
- `label-insert`: label for the current row; setting a non-empty label turns numbering on.

---

## 11. Autocorrect

Source: `src/mathed/MathAutoCorrect.cpp`, rules in `lib/autocorrect`. Off by default (`autocorrection_math`).

### 11.1 Rule format

One rule per line, three whitespace-separated fields; `#` starts a comment line:

```
<pattern-before-cursor>  <single typed char>  <replacement>
```

Field 1 and field 3 are parsed as LaTeX math into atom sequences when the file is loaded; field 2 must be exactly one character. A rule reads: "if the atoms just left of the cursor are field 1 and the user types field 2, replace them by field 3".

### 11.2 Algorithm

`interpretChar` calls `math_autocorrect(cur, c)` first, only if `pos != 0` and there is no selection. Rules are tried in file order; the first match wins:

1. The typed char must equal the rule's char.
2. There must be at least as many atoms left of the cursor as the pattern has.
3. Each pattern atom must equal the corresponding atom before the cursor, compared by their LaTeX string form.

On a match, the edit is deliberately performed as two undo steps: (a) insert the typed character normally; (b) close the current undo group and open a new one, record undo, erase the pattern atoms plus the just-typed character, insert the replacement. One Undo therefore turns the corrected symbol back into the literal characters the user typed; a second Undo removes the typed character.

Since replacements are themselves patterns of other rules, rules chain: `<` `=` gives `\leqslant`, and a following `/` gives `\nleqslant`.

### 11.3 Shipped rules, summarised

About 330 rules, adapted from TeXmacs. The asterisk acts as a "next variant" key.

| Family | Examples |
|---|---|
| Arrows | `-` `>` -> `\rightarrow`; `<` `-` -> `\leftarrow`; `\leftarrow` `>` -> `\leftrightarrow`; `=` `>` -> `\Rightarrow`; `\rightarrow` `-` -> `\longrightarrow`; `*` cycles short/long/double-headed variants. |
| Comparison | `<` `=` -> `\leqslant`; `*` then -> `\leq`; `<` `<` -> `\ll`, again -> `\lll`; `<` `.` -> `\lessdot`; `<` `~` -> `\lesssim`; `<` `>` -> `\lessgtr`. |
| Negation with `/` | `=` `/` -> `\neq`; `<` `/` -> `\nless`; `\leq` `/` -> `\nleq`; likewise `\nsim`, `\nequiv`, `\nsubseteq`, `\nin`, `\nparallel`, `\nvdash`... |
| Order/set chains via `*` | `<` `*` -> `\prec` -> `\langle` -> `\subset` -> `\in` -> `\sqsubset` -> ...; mirrored for `>`. `\subset` `=` -> `\subseteq`. |
| Equivalences | `=` `*` -> `\asymp` -> `\equiv`; `~` `*` -> `\sim`; `\sim` `~` -> `\approx`; `\sim` `-` -> `\simeq`; `\sim` `=` -> `\cong`; `:` `=` -> `\assign`. |
| Arithmetic | `+` `-` -> `\pm`; `-` `+` -> `\mp`; `/` `*` -> `\div`; `*` `*` -> `\ast` -> `\times` -> `\cdot`; `..` `.` -> `\ldots`, then `*` cycles `\cdots`, `\vdots`, `\ddots`. |
| Circled and boxed operators | `@` `*` -> `\circ`; `\circ` `+` -> `\oplus`; `@` `x` -> `\otimes`; `@` `@` -> `\infty`; `\circ` `*` -> `\box`; `\box` `+` -> `\boxplus`... |
| Bars and turnstiles | `|` `|` -> `\|`; `|` `-` -> `\vdash`; `-` `|` -> `\dashv`; `|` `=` -> `\vDash`; `<` `|` -> `\vartriangleleft`. |
| Floors and brackets | `|` `,` -> `\lfloor`; `,` `|` -> `\rfloor`; `|` `'` -> `\lceil`; `'` `|` -> `\rceil`; `[[` `*` -> `\llbracket`. |
| Two-letter prefix `EE` | `EE` + `a d p n u w v x V E` -> `\amalg \partial \wp \cap \cup \wedge \vee \times \forall \exists`. |
| Delimiter sizes | `(` `*` -> `\bigl(` -> `\Bigl(` -> `\biggl(` -> `\Biggl(` -> `(`; same for `)`, `[`, `]`, `\{`, `\}`. |

Design notes: the trigger is always a single typed character and the pattern always ends at the cursor, so matching is a cheap suffix comparison; the rule file contains some inconsistencies (duplicates, a few typos), so a reimplementation should treat it as inspiration rather than a spec.

---

## 12. Undo

Source: `src/Undo.cpp`, recording calls in the handlers.

### 12.1 What is stored

An undo element holds: a stable position of a cell, a full copy of that cell's atom list, the cursor before and after, a group id and a kind. For math the unit is always "one whole cell"; undo swaps the stored copy with the live cell, pushing the swapped-out copy to the redo stack.

Three recording calls:

| Call | Saves | Used when |
|---|---|---|
| `recordUndo()` | The cell containing the cursor | Edits confined to the current cell (typing, deleting an atom, cut within a cell). |
| `recordUndoInset()` | The parent cell that contains the current inset | Edits that restructure or replace the inset itself or touch several of its cells: scripts, Backspace at the front of a cell, Delete at the end, starting macro mode, grid row/column operations, newline, mutate, multi-cell paste, completion. |
| `recordUndoSelection()` | Inset level if the selection spans cells, else cell level | Most editing commands. |

### 12.2 Grouping

- Every `Cursor::dispatch` opens an undo group and closes it at the end. All elements recorded during one command share a group id and are undone together. Within a group, a second record for the same cell is skipped (the first snapshot already covers it).
- Coalescing across commands exists only for the `INSERT_UNDO`/`DELETE_UNDO` kinds (same cell, cursor continuity, within 2 seconds). Math always records `ATOMIC_UNDO`, so in formulas there is no time-based merging: every typed character is its own undo step.
- Macro mode is the exception by omission: the initial `\` records at inset level, and after that `self-insert` and Backspace skip recording for as long as the cursor is in macro mode, which includes the keystroke that terminates the name. The only snapshot is therefore the one from before the `\`. Undo after `\frac` Space rolls the whole command back at once, and an Undo while still typing the name removes the whole fragment. The source comment explains this was needed because the cursor stored mid-name would be invalid once the fragment has turned into a real inset.
- Autocorrect splits the group so that the literal character and the substitution are separate steps (section 11.2).
- Paste calls `finishUndo()` so that nothing merges with it.
- Automatic script cleanup on leaving records its own step in the group of the move that caused it.

### 12.3 Cursor restoration

The first element of a group remembers the cursor from before the command; closing the group stores the cursor after. Undo restores "before", redo restores "after". The selection is cleared before undo/redo, and the cursor is sanitised afterwards (`fixIfBroken`-style clamping) since stored positions may no longer exist.

---

## 13. Command reference

### 13.1 Math LFUNs (`src/LyXAction.cpp`, handlers in `InsetMathNest`, `InsetMathGrid`, `InsetMathHull`, text side in `Text.cpp`)

| Command | Semantics |
|---|---|
| `math-insert <latex>` | Insert parsed LaTeX. A single inset is entered; with a selection and a single multi-cell inset, the selection fills its first cell. `^`/`_` behave as typed. Disabled in text-in-math mode. |
| `math-mode [on]` | In text: create an inline formula (wrapping any selection). In math: insert `\text{}` (wrapping the selection); from text-in-math: insert `\ensuremath{}`. `on` is ignored when already in math. |
| `math-display` | In text: new display formula. In math: toggle inline/display. |
| `math-subscript`, `math-superscript` | As typing `_` / `^`. |
| `math-delim [l] [r]` | Insert a `\left l ... \right r` inset around selection or cursor. |
| `math-bigdelim ls ld rs rd` | Insert fixed-size delimiters (`bigl`/`Bigl`/`biggl`/`Biggl` families) around selection or cursor. |
| `math-matrix <cols> <rows> [align]` | Insert an `array`; align = vertical letter followed by column letters. |
| `math-ams-matrix <cols> <rows> [kind]` | Insert `matrix`, `pmatrix`, `bmatrix`, `Bmatrix`, `vmatrix`, `Vmatrix` or `smallmatrix`. |
| `math-space [type] [len]` | Insert a math space (default thin); Space afterwards cycles it. |
| `math-limits [limits|nolimits|auto]` | Set or toggle limits placement on the adjacent operator. |
| `math-font-style <name>` | Same as `math-insert \name` (`mathbf`, `mathcal`, `textrm`, ...). |
| `math-size <style>` | Insert `\displaystyle`, `\textstyle`, `\scriptstyle`, `\scriptscriptstyle`. |
| `math-mutate <type>` | Change the hull type (section 10.3). |
| `math-number-toggle` | Toggle numbering of the whole formula. |
| `math-number-line-toggle` | Toggle numbering of the current row. |
| `math-extern <lang> [cmd]` | Send the selection/formula to a CAS (maxima, octave, maple, mathematica) and insert the result. |
| `math-macro <name> [nargs]` | Insert a macro definition (in text), name selected for editing. |
| `math-macro-fold` / `-unfold` | Show a macro instance rendered, or as editable `\name` with its arguments. |
| `math-macro-add-param`, `-remove-param`, `-append-greedy-param`, `-remove-greedy-param`, `-make-optional`, `-make-nonoptional`, `-add-optional-param`, `-remove-optional-param`, `-add-greedy-optional-param` | Edit a macro definition's parameter list, updating all uses. |
| `regexp-mode` | Insert a regular-expression hull (search dialog only). |
| `cell-forward`, `cell-backward` | Next/previous cell with wrap; leave a one-cell inset. |
| `cell-split` | Move the rest of the cell into the next cell. |
| `tabular-feature <op>` | Grid operations (section 10.2). |
| `newline-insert` | New grid row, splitting at the cursor; promotes a single-line formula to `align`. |
| `line-delete-forward` | Delete the current grid row. |
| `inset-dissolve` | Replace the inset by the contents of the current cell. |
| `escape` | Deselect; else cancel macro mode; else leave the inset to the right. |
| `space-insert <kind> [len]` | Insert a named space. |
| `char-*`, `word-*`, `up`, `down`, `line-begin`, `line-end` and `-select` variants | Movement per section 4. |
| `char-delete-backward/forward [confirm]`, `word-delete-*` | Section 7. |
| `cut`, `copy`, `paste`, `clipboard-paste`, `primary-selection-paste` | Section 6.6. |
| `font-bold`, `font-emph`, `font-noun`, `font-roman`, `font-sans`, `font-typewriter`, `font-frak`, `font-ital`, `font-default`, `font-underline`, `textstyle-apply` | Wrap in / toggle the corresponding math or text font inset (section 6.5). |
| `label-insert`, `label-copy-as-reference` | Row label handling in display formulas. |
| `self-insert <chars>` | Type characters (section 2). |

Explicitly disabled inside math: text-only inserts (footnote, note, box, float, index, table, etc.), `specialchar-insert`, `script-insert`, `paragraph-break`.

### 13.2 Default bindings

General keys (`lib/bind/site.bind`, `lib/bind/cua.bind`) as they act in math:

| Key | Command |
|---|---|
| Left / Right | `char-left` / `char-right` |
| Up / Down | `up` / `down` |
| Shift + arrows | the `-select` variants |
| Ctrl+Left / Ctrl+Right (+Shift) | `word-left` / `word-right` (`-select`) |
| Home / End (+Shift) | `line-begin` / `line-end` (`-select`) |
| Tab | `completion-accept`, else `cell-forward` |
| Shift+Tab | `cell-backward` |
| Backspace / Delete | `char-delete-backward confirm` / `char-delete-forward confirm` |
| Ctrl+Backspace / Ctrl+Delete | `word-delete-backward confirm` / `word-delete-forward confirm` |
| Return | `paragraph-break` (no-op in math) |
| Ctrl+Return | `newline-insert newline` |
| Ctrl+K | `line-delete-forward` |
| Space | `self-insert` of a space (section 8) |
| Ctrl+Space | `math-space` (in text: protected space) |
| Escape | `escape` |
| Ctrl+M | `math-mode` |
| Ctrl+Shift+M | `math-display` |
| Ctrl+Alt+N | `math-display` then `math-number-toggle` |
| Ctrl+A | `inset-select-all` |
| Ctrl+C / Ctrl+X / Ctrl+V | `copy` / `cut` / `paste` |
| Ctrl+Shift+V | `clipboard-paste` |
| Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z | `undo` / `redo` |
| Ctrl+Shift+`*` / Ctrl+Shift+`_` | `math-macro-unfold` / `math-macro-fold` |

Math prefix keys (`lib/bind/math.bind`); `M-m` is Alt+M followed by the listed key(s):

| Keys | Command |
|---|---|
| `M-m f` | `math-insert \frac` |
| `M-m s` | `math-insert \sqrt` |
| `M-m r` | `math-insert \root` |
| `M-m x` / `M-m e` | `math-subscript` / `math-superscript` |
| `M-m u` / `M-m i` / `M-m y` | `\sum` / `\int` / `\oint` |
| `M-m p` / `M-m 8` | `\partial` / `\infty` |
| `M-m +` / `M-m =` | `\pm` / `\neq` |
| `M-m m` / `M-m d` | `math-mode` / `math-display` |
| `M-m l` | `math-limits` (toggle) |
| `M-m L l` / `M-m L n` / `M-m L Space` | `math-limits limits` / `nolimits` / auto |
| `M-m n` / `M-m N` | `math-number-toggle` / `math-number-line-toggle` |
| `M-m Space` | `math-space` |
| `M-m o 1` .. `o 9` | type `\#1` .. `\#9` (macro arguments) |
| `M-m t n/i/d/e/a/m` | `math-mutate` none / simple / equation / eqnarray / align / multline |
| `M-m c i/d/c/s` | column append / delete / copy / swap |
| `M-m c a/e/z/x` | vline: add left / delete left / add right / delete right |
| `M-m c l/m/r` | column align left / center / right |
| `M-m w i/d/c/s` | row append / delete / copy / swap |
| `M-m w a/e/z/x` | hline: add above / delete above / add below / delete below |
| `M-m w t/m/b` | grid valign top / middle / bottom |
| `M-m "` `h` `` ` `` `/` `&` `-` `.` `V` `U` `v` `_` | accents `\ddot \hat \grave \acute \tilde \bar \dot \check \breve \vec \underbar` |
| `M-m b` / `M-m '` | `\overline` / `\prime` |
| `M-m (` `[` `{` `<` `>` `|` | `math-delim` with `( )`, `[ ]`, `{ }`, `langle rangle`, `rangle langle`, `| |` |
| `M-m g <letter>` | Greek: `a` alpha, `b` beta, `c` chi, `d` delta, `e` epsilon, `f` phi, `g` gamma, `h` eta, `i` iota, `j` varphi, `k` kappa, `l` lambda, `m` mu, `n` nu, `o` omega, `p` pi, `q` vartheta, `r` rho, `s` sigma, `t` tau, `u` upsilon, `v` theta, `w` omega, `x` xi, `y` psi, `z` zeta |
| `M-m g <Shift+letter>` | `D` Delta, `E` varepsilon, `F` Phi, `G` Gamma, `L` Lambda, `O`/`W` Omega, `P` Pi, `R` varrho, `S` Sigma, `T` varsigma, `U` Upsilon, `V` Theta, `X` Xi, `Y` Psi |

---

## 14. Polish checklist

Small behaviours that make the editor feel right and that a naive implementation would miss.

Cursor and movement
1. Remember a horizontal pixel target across consecutive Up/Down presses; clear it on any horizontal move or edit.
2. Vertical moves choose the target slot by screen distance and may land inside nested structures of the target cell, not just at a top-level offset.
3. Up/Down next to a scripted atom enter the script without first entering the nucleus; verify by screen y that the move went the intended way before committing.
4. A vertical move that an inset cannot satisfy bubbles outward one level at a time and finally reaches the surrounding text line.
5. Per-structure entry cells (root enters at the index from the left and the radicand from the right; over/underset always enter the base; a multi-row grid is entered on its baseline row).
6. Fractions and scripts are left, not traversed, by Left/Right at a cell edge; Tab and Up/Down are the intra-structure keys.
7. Labelled over/underbraces are entered and left in a single keystroke despite being two nested insets.
8. Home/End escalate: cell, row, whole inset, then out.
9. Tab wraps in multi-cell insets but exits single-cell ones.
10. Word movement is defined on math classes (runs of ordinary atoms plus a trailing operator/relation run) and is symmetric.
11. The caret in an empty cell is drawn inside the placeholder box.
12. Mouse hit-testing picks the nearer edge of an atom, descends into the structure under the pointer, and never puts an intermediate (parent) position after the child.

Typing
13. `^`/`_` reuse an existing script inset on the left, or the one whose nucleus the cursor is in, and merely move into an existing script instead of nesting a second one.
14. `^` at the front of a cell creates a script with an empty base rather than doing nothing.
15. A selection followed by `^`/`_` becomes the script's content.
16. Empty scripts disappear when the cursor leaves; a script inset with no scripts left dissolves into its base, with undo support.
17. Space is context-sensitive: finish a command, grow a space, deselect, or step out of the current structure.
18. Special characters `{ } & $ # %` typed directly become escaped literals; they never produce structure.
19. Text-only Unicode typed in math is wrapped in `\text{}` and consecutive ones share one inset.
20. Double spaces are refused in text-in-math.

Macro mode
21. The half-typed command is a visible red atom in the document, so it survives redraws and is trivially cancellable.
22. A selection active when `\` is typed is stored and becomes the first argument of the command.
23. Terminating with Space enters the new structure at the first empty cell; terminating with another character enters it and types that character.
24. Commands are checked for validity in the current context, and mode mismatches are repaired by wrapping in `\text` or `\ensuremath`.
25. `\limits`, `\nolimits`, `\hline` and `\bigl(`-style sequences are interpreted as modifiers of their context, not inserted as atoms.
26. Backspace edits the command name; the whole command entry is a single undo step.
27. Arrow keys first just commit the command without also moving.
28. Completion list, inline preview, and Tab to accept, with acceptance also entering the structure.

Selection and deletion
29. Selection is always a range at one depth; leaving the anchor's structure selects that structure as a whole, and moving back shrinks it again.
30. While selecting, the cursor does not enter structures other than the anchor's.
31. Selecting across cells of one inset selects whole cells; in grids a rectangle.
32. Backspace/Delete on a structure first highlights it and deletes on the second press; plain symbols delete at once.
33. Backspace at the front of a cell removes the structure but keeps that cell's contents; in an empty one-cell structure it removes the structure; in an empty formula it removes the formula.
34. Delete at the end of a grid cell joins cells or rows; in a numbered display row it first peels off the label, then the number.
35. Wrapping commands put the selection in the first cell and move the cursor to the next empty cell, or past the structure when there is none.
36. Font commands toggle: invoked inside the same font they split or exit it.
37. Ctrl+A grows progressively from cell to structure to enclosing cell.
38. Double click selects the cell, triple click all cells of the structure.
39. Copy produces LaTeX; paste parses LaTeX; pasting `a & b \\ c & d` into a grid distributes over cells and grows the grid as needed.

Grids and hulls
40. Ctrl+Return in a one-line formula converts it to an aligned multi-line formula, keeping the cursor at the same logical spot, then breaks the line there.
41. Breaking a line moves everything after the cursor, including the later columns, to the new row.
42. Changing the hull type splits rows at the first relation and merges them back losslessly; labels and numbering follow their rows.
43. Structural commands report why they are unavailable instead of silently failing.
44. After any structural edit the cursor's (row, column) is preserved or clamped, and stale positions are repaired rather than trusted.

Undo
45. Snapshots are per cell, chosen at the right level (cell vs enclosing cell) so that undo restores both content and a valid cursor.
46. One command is one undo step even when it touches several cells; automatic cleanups ride along with the command that triggered them.
47. Autocorrect is undoable back to the literally typed characters in one step.
48. Undo restores the cursor to where it was before the command; redo to where it was after.

Known rough edges in LyX that a new editor need not copy
- Backspace at the front of a script cell drops the base, and at the front of a numerator/denominator drops the other part, without confirmation.
- Cancelling macro mode with Escape loses the selection it absorbed.
- An unfinished `\name` fragment can be abandoned in the formula by clicking elsewhere.
- Hand-typed parentheses are never treated as a group for scripts or sizing.
- Right at the end of a matrix row exits instead of advancing to the next row.
- The autocorrect rule file has duplicates and a few broken entries.
