# miktexit menus: LyX cut down to what a single equation needs.
#
# The edit_* submenus at the end are required by LyX's stdcontext.inc
# (right-click menus), so they must stay defined even where the menubar
# does not use them.

Format 5

Menuset

	Menubar
		Submenu "File|F" "file"
		Submenu "Edit|E" "edit"
		Submenu "Equation|q" "equation"
		Submenu "Insert|I" "insert"
		Submenu "View|V" "view"
		Submenu "Tools|T" "tools"
		Submenu "Help|H" "help"
	End

#
# FILE
#
	Menu "file"
		Item "New from Template...|N" "lyxfiles-open templates"
		Item "Open...|O" "file-open"
		Submenu "Open Recent|t" "file_lastfiles"
		Separator
		Item "Save|S" "buffer-write"
		Item "Save As...|A" "buffer-write-as"
		Item "Close|C" "buffer-close"
		Separator
		Submenu "Export|E" "file_export"
		Separator
		Item "Exit|x" "lyx-quit"
	End

	Menu "file_lastfiles"
		Lastfiles
	End

	Menu "file_export"
		Item "SVG|S" "buffer-export svg"
		Item "PDF|P" "buffer-export eqpdf"
		Item "PNG|N" "buffer-export png"
		Item "LaTeX Source|L" "buffer-export pdflatex"
		Separator
		Item "Export As...|A" "buffer-export-as"
		Item "More Formats & Options...|r" "buffer-export custom"
	End

#
# EDIT
#
	Menu "edit"
		Item "Undo|U" "undo"
		Item "Redo|R" "redo"
		Separator
		Item "Cut" "cut"
		Item "Copy" "copy"
		Item "Paste" "paste"
		Submenu "Paste Recent|e" "edit_pasterecent"
		Submenu "Paste Special" "edit_paste"
		Separator
		Item "Select All" "command-sequence buffer-begin ; buffer-end-select"
		Item "Find & Replace...|F" "dialog-show findreplace"
		Separator
		OptSubmenu "Math|M" "edit_math"
		OptSubmenu "Rows & Columns|C" "edit_tabular_features"
		OptItem "TeX Code Settings...|T" "inset-settings ert"
	End

	Menu "edit_paste"
		OptItem "Paste from LaTeX|L" "paste latex"
		Item "Plain Text|T" "clipboard-paste"
	End

	Menu "edit_pasterecent"
		PasteRecent
	End

#
# EQUATION
#
	Menu "equation"
		Item "Copy to Clipboard (SVG and PNG)|C" "buffer-update eqclip"
		Separator
		Item "Export SVG...|S" "buffer-export svg"
		Item "Export PDF...|P" "buffer-export eqpdf"
		Item "Export PNG...|N" "buffer-export png"
		Separator
		Item "Preview Typeset Result|v" "buffer-view pdf2"
		Item "LaTeX Source Pane|L" "dialog-toggle view-source"
		Item "LaTeX Log|g" "dialog-show latexlog"
		Separator
		OptSubmenu "Formula Type|F" "edit_math_mutate"
		OptItem "Number Formula|u" "math-number-toggle"
		Separator
		Item "Preamble and Settings...|r" "dialog-show document"
	End

#
# INSERT
#
	Menu "insert"
		Item "Inline Formula|I" "math-mode on"
		Item "Display Formula|D" "command-sequence math-mode on; math-mutate equation"
		Item "AMS align Environment|a" "command-sequence math-mode on; math-mutate align;"
		Item "AMS gather Environment|g" "command-sequence math-mode on; math-mutate gather;"
		Item "AMS multline Environment|m" "command-sequence math-mode on; math-mutate multline;"
		Separator
		Item "Array Environment|y" "math-matrix 2 2"
		Item "Cases Environment|C" "math-insert \cases"
		Item "Aligned Environment|l" "command-sequence math-insert \aligned; tabular-feature append-column"
		Item "Split Environment|S" "command-sequence math-insert \split; tabular-feature append-column"
		Separator
		Item "Delimiters...|r" "dialog-show mathdelimiter"
		Item "Matrix...|x" "dialog-show mathmatrix"
		Item "Macro|o" "math-macro newmacroname newcommand"
		Separator
		Item "TeX Code|T" "ert-insert"
		Item "Preview|w" "preview-insert"
	End

#
# VIEW
#
	Menu "view"
		Item "LaTeX Source Pane|S" "dialog-toggle view-source"
		Item "Messages Pane|M" "dialog-toggle progress"
		Submenu "Toolbars|T" "toolbars"
		Separator
		OptItem "Unfold Math Macro|n" "math-macro-unfold"
		OptItem "Fold Math Macro|d" "math-macro-fold"
		Separator
		Item "Fullscreen|F" "ui-toggle fullscreen"
		Separator
		Documents
	End

	Menu "toolbars"
		Toolbars
		Separator
		Item "Lock Toolbars|L" "toolbar-movable *"
		Separator
		Item "Small-sized Icons" "icon-size small"
		Item "Normal-sized Icons" "icon-size normal"
		Item "Big-sized Icons" "icon-size big"
	End

#
# TOOLS
#
	Menu "tools"
		Item "TeX Information|I" "dialog-show texinfo"
		Item "Reconfigure|R" "reconfigure"
		Item "Preferences...|P" "dialog-show prefs"
	End

#
# HELP
#
	Menu "help"
		Item "Math|M" "help-open Math"
		Item "Shortcuts|S" "help-open Shortcuts"
		Item "LyX Functions|y" "help-open LFUNs"
		Item "Customization|C" "help-open Customization"
		Separator
		Item "About LyX|X" "dialog-show aboutlyx"
	End

#
# Submenus shared with LyX's context menus
#
	Menu "edit_textprops"
		Item "Customize...|C" "dialog-show character"
		Item "Apply Last Settings|A" "textstyle-apply"
	End

	Menu "edit_textstyles"
		OptItem "Dissolve Text Style" "inset-dissolve charstyle"
		CharStyles
	End

	Menu "edit_tabular_features"
		Item "Left|L" "tabular-feature align-left"
		Item "Center|C" "tabular-feature align-center"
		Item "Right|R" "tabular-feature align-right"
		Separator
		Item "Top|T" "tabular-feature valign-top"
		Item "Middle|M" "tabular-feature valign-middle"
		Item "Bottom|B" "tabular-feature valign-bottom"
		Separator
		Item "Add Row|A" "tabular-feature append-row"
		Item "Delete Row|D" "tabular-feature delete-row"
		Item "Copy Row|o" "tabular-feature copy-row"
		Item "Move Row Up" "tabular-feature move-row-up"
		Item "Move Row Down" "tabular-feature move-row-down"
		Separator
		Item "Add Column|u" "tabular-feature append-column"
		Item "Delete Column|e" "tabular-feature delete-column"
		Item "Copy Column|p" "tabular-feature copy-column"
		Item "Move Column Right|v" "tabular-feature move-column-right"
		Item "Move Column Left" "tabular-feature move-column-left"
	End

	Menu "edit_math"
		Item "Number Whole Formula|N" "math-number-toggle"
		Item "Number This Line|u" "math-number-line-toggle"
		Submenu "Change Limits Type|L" "edit_math_limits"
		Separator
		Submenu "Change Formula Type|F" "edit_math_mutate"
		Separator
		Submenu "Text Properties|T" "edit_math_fontstyles"
		Separator
		Item "Split Cell|C" "cell-split"
		Separator
		Item "Add Line Above|A" "tabular-feature add-hline-above"
		Item "Add Line Below|B" "tabular-feature add-hline-below"
		Item "Delete Line Above|D" "tabular-feature delete-hline-above"
		Item "Delete Line Below|e" "tabular-feature delete-hline-below"
	End

	Menu "edit_math_limits"
		Item "Default|t" "math-limits empty"
		Item "Display|D" "math-limits limits"
		Item "Inline|I" "math-limits nolimits"
	End

	Menu "edit_math_fontstyles"
		Item "Math Normal Font|N" "math-font-style mathnormal"
		Separator
		Item "Math Calligraphic Family|C" "math-font-style mathcal"
		Item "Math Formal Script Family|o" "math-font-style mathscr"
		Item "Math Fraktur Family|F" "math-font-style mathfrak"
		Item "Math Roman Family|R" "math-font-style mathrm"
		Item "Math Sans Serif Family|S" "math-font-style mathsf"
		Separator
		Item "Math Bold Series|B" "math-font-style mathbf"
		Separator
		Item "Text Normal Font|T" "math-font-style textnormal"
	End

	Menu "edit_math_extern"
		Item "Octave|O" "math-extern octave"
		Item "Maxima|M" "math-extern maxima"
	End

	Menu "edit_math_mutate"
		Item "Inline Formula|I" "math-mutate simple"
		Item "Displayed Formula|D" "math-mutate equation"
		Item "AMS align Environment|a" "math-mutate align"
		Item "AMS alignat Environment|t" "math-mutate alignat"
		Item "AMS flalign Environment|f" "math-mutate flalign"
		Item "AMS gather Environment|g" "math-mutate gather"
		Item "AMS multline Environment|m" "math-mutate multline"
	End

End
