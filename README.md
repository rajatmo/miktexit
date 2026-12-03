# miktexit

A LaTeXiT-style equation editor for Windows, built on MiKTeX.

Type or build an equation, get a typeset result from your real MiKTeX installation, and copy or drag it into other apps as SVG, PDF or PNG.

## Two modes, one equation

- **Equation mode**: a LaTeX source editor with live compiled preview.
- **WYSIWYG mode**: structural math editing in the style of the LyX math editor.

Both modes edit the same LaTeX string. The source is always the truth; the output is always typeset by MiKTeX.

## Requirements

- Windows 10 or 11
- MiKTeX (no other TeX distribution is supported)

## Roadmap

| Milestone | Outcome |
| --- | --- |
| 0. Spike | Prove the MiKTeX compile-to-SVG pipeline and the WYSIWYG-to-LaTeX round trip |
| 1. Equation mode | Source editor, live preview, error reporting, export and copy |
| 2. MiKTeX integration | Detection, engine choice, missing-package handling, fast preamble caching |
| 3. WYSIWYG mode | Visual editor, symbol palette, two-way sync with source |
| 4. Library | History, saved equations, re-open an exported equation from its embedded source |
| 5. Packaging | Installer, signing, updates |

## Status

Planning. No code yet.
