# miktexit window: plan and decisions

Two studies fed this plan: one of LaTeXiT's interface (from its site, changelog and third-party screenshots) and one of how LyX presents math editing (from its source). This records what was decided and why.

## What the two apps do

| | LaTeXiT | LyX |
| --- | --- | --- |
| Default window | Preview, source box, one row of controls. No toolbar, no palette, no status bar. | Math toolbar and panels appear only while the cursor is in a formula. Source pane is opt-in. |
| Symbols | Floating palette windows, opened on request | Popup grids from the panel toolbar, closing on pick |
| Formula type | One segmented control: Align, Display, Inline, Text | Menu and `Alt+M T` keys |
| Export | Default format and scale in Preferences; drag or copy the preview | Not applicable |
| Feedback | Error manager | Status line shows the key sequence in progress, the command just run with its shortcut, and where the cursor is |
| History | Automatic, searchable, click to reload | Not applicable |

## Decisions

**Default window.** Menu bar, one toolbar row, the editor, the LaTeX source beneath it, one strip of controls, and a status line. Three renderings of one formula was the main clutter, so the MiKTeX-typeset preview is no longer shown by default; typesetting still runs in the background so Copy and Save are instant, and a LaTeX error appears on the status line.

**Side panels**, ticked in the View menu. History and Typeset preview are open by default (changed at the user's request after trying the minimal window); Symbols is closed: Symbols (right), History (left), Typeset preview (right). The window widens when a panel opens and narrows when it closes. Each panel has a close button, and the choice is remembered.

**Toolbar.** Thirteen buttons on one row, down from twenty-five: fraction, square root, root, superscript, subscript; sum, integral, product; three delimiter pairs plus a dropdown for the rest; a matrix dropdown and cases; dropdowns for accents and for fonts. Row and column buttons appear only while the cursor is in a matrix. The toolbar can be hidden.

**Controls strip.** Formula type (Inline, Display, Align), export size, then Copy SVG as the primary button, Save PDF, and a menu for the other formats. This replaces four export buttons.

**Source box** shows the contents only. The outer delimiters belong to the type selector, as in LaTeXiT. Typing delimiters or an environment in the box is still accepted.

**Status line.** In order of priority: the options after a prefix key such as Alt+M; a message, shown for a few seconds; otherwise where the cursor is ("display › fraction › numerator"). A tool chosen with the mouse reports its shortcut. The popup listing Alt+M keys waits 0.6 s, so it does not flash for anyone who knows the keys.

**Focus.** The caret is drawn only while the editor has the keyboard; the selection stays, paler. Toolbar, menu and palette actions return focus to the editor.

**History.** Records an equation when it is copied, saved, replaced by a new one, replaced from the history, or on screen at exit. Newest first, no duplicates, 300 kept. Entries are drawn by the editor's own layout engine, so the list is instant and needs no MiKTeX run.

## Where the two studies disagreed

| Question | LaTeXiT study | LyX study | Chosen |
| --- | --- | --- | --- |
| LaTeX source by default | Shown | Hidden | Shown. The source is one of the app's two editing modes. |
| Typeset preview by default | Hidden | Shown | Hidden, as a panel. The editor's own rendering is close to TeX's, and errors surface on the status line. |
| Palette layout | Tabs | Collapsible sections with a Recent row | Sections. Seven tabs do not fit a side panel. |

## Not done, for later

1. Re-import: embed the LaTeX in exported files so pasting or dropping one back restores the equation. The feature LaTeXiT users rely on most.
2. Colour and export margins. (Preamble editing is done: Formula › Preamble and macros.)
3. A library of named equations alongside the history.
4. Dragging the result out to other programs.
5. Highlighting in the source box the part the cursor is in.
