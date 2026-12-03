//! Editing tests: keystrokes in, LaTeX out.

use miktexit_core::editor::Editor;
use miktexit_core::write_row;

fn run(ed: &mut Editor, script: &str) {
    ed.apply_keys(script);
}

fn typed(script: &str) -> String {
    let mut ed = Editor::default();
    run(&mut ed, script);
    ed.commit_command();
    write_row(ed.formula().body())
}

fn edited(start: &str, script: &str) -> String {
    let (mut ed, _) = Editor::from_latex(start);
    run(&mut ed, script);
    ed.commit_command();
    write_row(ed.formula().body())
}

#[test]
fn plain_typing() {
    assert_eq!(typed("a+b=c"), "a+b=c");
    assert_eq!(typed("E=mc^2"), "E=mc^{2}");
}

#[test]
fn scripts() {
    assert_eq!(typed("x^2 +y"), "x^{2}+y");
    assert_eq!(typed("x_i<R>^2"), "x_{i}^{2}");
    assert_eq!(typed("x^2<R>_i"), "x_{i}^{2}");
    assert_eq!(typed("x^a^b"), "x^{a^{b}}");
    assert_eq!(typed("e^-x^2"), "e^{-x^{2}}");
    // A selection becomes the script's content.
    assert_eq!(edited("xab", "<SL><SL>^"), "x^{ab}");
}

#[test]
fn empty_scripts_disappear_when_left() {
    assert_eq!(typed("x^<R>+"), "x+");
    assert_eq!(typed("x^<L>y"), "xy");
    assert_eq!(typed("x_i<R>^<R>+"), "x_{i}+");
    assert_eq!(typed("x^2<R>_<R>+"), "x^{2}+");
}

#[test]
fn primes() {
    assert_eq!(typed("f'"), "f^{\\prime}");
    assert_eq!(typed("f''(x)"), "f^{\\prime\\prime}(x)");
    assert_eq!(typed("f'^2"), "f^{\\prime2}");
}

#[test]
fn commands_after_backslash() {
    assert_eq!(typed("\\alpha+\\beta "), "\\alpha+\\beta");
    assert_eq!(typed("\\alpha x"), "\\alpha x");
    assert_eq!(typed("\\sin x"), "\\sin x");
    assert_eq!(typed("\\sqrt x"), "\\sqrt{x}");
    assert_eq!(typed("\\sqrt x y"), "\\sqrt{x}y");
    assert_eq!(typed("a\\,b"), "a\\,b");
    // As in LyX: `\{` is a TeX group (around the selection, if any), a
    // brace typed on its own is the visible one, `\\` is a backslash to be
    // seen, `\^` a circumflex, `\ ` the space TeX keeps, and `~` is \sim.
    assert_eq!(typed("\\{a<R>b"), "{a}b");
    assert_eq!(edited("xab", "<SL><SL>\\{"), "x{ab}");
    assert_eq!(typed("{a}"), "\\{a\\}");
    assert_eq!(typed("a\\\\b"), "a\\backslash b");
    assert_eq!(typed("a\\^b"), "a\\mathcircumflex b");
    assert_eq!(typed("a\\ b"), "a\\ b");
    assert_eq!(typed("a~b"), "a\\sim b");
    assert_eq!(typed("\\notacommand x"), "\\notacommand x");
    // A brace straight after a name opens the argument: the command's own
    // if it has one, otherwise a TeX group as in LyX. Never a literal `\{`.
    assert_eq!(typed("\\mathrm{d<R>x"), "\\mathrm{d}x");
    assert_eq!(typed("\\frac{a<TAB>b<R>c"), "\\frac{a}{b}c");
    assert_eq!(typed("\\text{if<R>x"), "\\text{if}x");
    assert_eq!(typed("\\notacommand{x<R>y"), "\\notacommand{x}y");
    assert_eq!(typed("\\alpha{x<R>y"), "\\alpha{x}y");
    assert_eq!(typed("\\sin{x<R>y"), "\\sin{x}y");
    assert_eq!(typed("\\notacommand{<U>"), "\\notacommand{}");
    // A brace typed on its own is still the literal one.
    assert_eq!(typed("{a}"), "\\{a\\}");
    // Backspace edits the name; Escape abandons it.
    assert_eq!(typed("\\alpx<BS>ha "), "\\alpha");
    assert_eq!(typed("a\\alp<ESC>b"), "ab");
}

#[test]
fn fractions() {
    assert_eq!(typed("\\frac a<D>b"), "\\frac{a}{b}");
    assert_eq!(typed("\\frac a<D>b<R>+c"), "\\frac{a}{b}+c");
    assert_eq!(typed("\\frac 1<D>2<U>x"), "\\frac{1x}{2}");
    // Right at the end of the numerator leaves the fraction (as in LyX).
    assert_eq!(typed("\\frac a<R>+"), "\\frac{a}{}+");
    // Tab cycles through the cells.
    assert_eq!(typed("\\frac a<TAB>b<TAB>c"), "\\frac{ca}{b}");
    // Typing \frac with a selection wraps it.
    assert_eq!(edited("ab", "<ALL>\\frac c"), "\\frac{ab}{c}");
}

#[test]
fn nested_structures() {
    assert_eq!(typed("\\frac 1<D>1+\\frac 1<D>x"), "\\frac{1}{1+\\frac{1}{x}}");
    assert_eq!(typed("\\sqrt \\frac a<D>b"), "\\sqrt{\\frac{a}{b}}");
    assert_eq!(typed("x^\\frac 1<D>2"), "x^{\\frac{1}{2}}");
    assert_eq!(typed("\\sum _i=1<R>^n<R>x_i"), "\\sum_{i=1}^{n}x_{i}");
    assert_eq!(typed("\\int _0<R>^\\infty <R>f"), "\\int_{0}^{\\infty}f");
    // Up and Down move between the two scripts.
    assert_eq!(edited("x_{i}^{2}", "<U>a<D>b"), "x_{ib}^{2a}");
}

#[test]
fn space_key() {
    // Leaves a structure.
    assert_eq!(typed("\\sqrt x +1"), "\\sqrt{x}+1");
    // At the top level it does nothing, as in LyX.
    assert_eq!(typed("a b"), "ab");
    // After a space (Ctrl+Space inserts a thin one) it widens that space,
    // through LyX's sequence.
    assert_eq!(typed("a\\, b"), "a\\:b");
    assert_eq!(typed("a\\,   b"), "a\\quad b");
    assert_eq!(typed("a\\,     b"), "a\\ b");
    assert_eq!(typed("a\\,      b"), "a\\!b");
    assert_eq!(typed("a\\,        b"), "a\\negthickspace b");
    assert_eq!(typed("a\\,         b"), "a\\,b");
}

#[test]
fn text_mode() {
    assert_eq!(typed("\\text if x=0<R>y"), "\\text{if x=0}y");
    // TeX's text font has other signs where < > | are, so they are
    // written by name.
    assert_eq!(typed("\\text a<b>c|"), "\\text{a\\textless{}b\\textgreater{}c\\textbar{}}");
    // As in LyX: ^ and ~ become their text forms, and a second space in a
    // row is dropped.
    assert_eq!(typed("\\text a^b~c"), "\\text{a\\textasciicircum{}b\\textasciitilde{}c}");
    assert_eq!(typed("\\text a  b"), "\\text{a b}");
    // A backslash still starts a command; it is math, so it goes into an
    // \ensuremath. A symbol leaves the cursor in the text, a structure
    // takes it inside.
    assert_eq!(typed("\\text if \\alpha  holds"), "\\text{if \\ensuremath{\\alpha} holds}");
    assert_eq!(typed("\\text a\\frac 1<TAB>2<R><R>b"), "\\text{a\\ensuremath{\\frac{1}{2}}b}");
    // Asking for text inside text gives math (Ctrl+M).
    let mut ed = Editor::default();
    run(&mut ed, "\\text if ");
    ed.insert_command("text");
    run(&mut ed, "x>0<R> then");
    assert_eq!(write_row(ed.formula().body()), "\\text{if \\ensuremath{x>0} then}");
    // Read from LaTeX, dollars in text are the same thing, and the math
    // in them is math: three nodes, not characters.
    let (ed, warnings) = Editor::from_latex("\\text{if $x^2$ and \\ensuremath{y}}");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(write_row(ed.formula().body()), "\\text{if \\ensuremath{x^{2}} and \\ensuremath{y}}");
    let miktexit_core::Node::Text { body, .. } = &ed.formula().body()[0] else { panic!("not text") };
    assert_eq!(body.iter().filter(|n| n.cell_count() == 1).count(), 2);
    // What is not understood in text stays exactly as written.
    let (ed, _) = Editor::from_latex("\\text{a\\,b \\$5 {c}}");
    assert_eq!(write_row(ed.formula().body()), "\\text{a\\,b \\$5 {c}}");
}

#[test]
fn backspace() {
    assert_eq!(typed("abc<BS>"), "ab");
    assert_eq!(typed("\\alpha<BS>"), "\\alph");
    assert_eq!(typed("\\alpha <BS>"), "");
    // A structure is selected first, then deleted.
    assert_eq!(edited("a\\frac{1}{2}", "<BS>"), "a\\frac{1}{2}");
    assert_eq!(edited("a\\frac{1}{2}", "<BS><BS>"), "a");
    // At the front of a cell the structure dissolves. As in LyX the cell
    // the cursor is in is what remains.
    assert_eq!(edited("\\sqrt{xy}", "<L><HOME><BS>"), "xy");
    assert_eq!(edited("\\frac{a}{b}", "<L><HOME><BS>"), "a");
    assert_eq!(edited("\\frac{a}{b}", "<L><D><HOME><BS>"), "b");
    // An empty script is removed; a full one is just left.
    assert_eq!(typed("x^<BS>y"), "xy");
    assert_eq!(typed("x^2<L><BS>y"), "xy^{2}");
}

#[test]
fn delete_key() {
    assert_eq!(edited("abc", "<HOME><DEL>"), "bc");
    assert_eq!(edited("\\frac{1}{2}a", "<HOME><DEL>"), "\\frac{1}{2}a");
    assert_eq!(edited("\\frac{1}{2}a", "<HOME><DEL><DEL>"), "a");
}

#[test]
fn selection_across_levels() {
    // Shift-right past the end of a cell selects the whole structure.
    assert_eq!(edited("a\\sqrt{x}b", "<L><L><SR><BS>"), "ab");
    assert_eq!(edited("abc", "<SL><SL>x"), "ax");
    assert_eq!(edited("abc", "<ALL>x"), "x");
}

#[test]
fn undo_and_redo() {
    assert_eq!(typed("ab<UNDO>"), "a");
    assert_eq!(typed("ab<UNDO><UNDO>"), "");
    assert_eq!(typed("ab<UNDO><REDO>"), "ab");
    assert_eq!(typed("x^2<UNDO><UNDO>"), "x");
    assert_eq!(edited("\\frac{a}{b}", "<BS><BS><UNDO>"), "\\frac{a}{b}");
}

#[test]
fn matrices() {
    assert_eq!(typed("\\pmatrix a<TAB>b<TAB>c<TAB>d"), "\\begin{pmatrix}a & b\\\\ c & d\\end{pmatrix}");
    assert_eq!(typed("\\pmatrix a<D>c"), "\\begin{pmatrix}a & \\\\ c & \\end{pmatrix}");
    assert_eq!(
        typed("\\cases x<R>y<ROW>z"),
        "\\begin{cases}x & y\\\\  & z\\\\  & \\end{cases}"
    );
    // A new line takes what is right of the cursor with it: the rest of
    // the cell and the cells after it.
    assert_eq!(
        edited("\\begin{matrix}ab&c\\\\d&e\\end{matrix}", "<HOME><R><R><ROW>"),
        "\\begin{matrix}a & \\\\ b & c\\\\ d & e\\end{matrix}"
    );
    assert_eq!(
        edited("\\begin{matrix}a&b\\end{matrix}", "<L><COL>c"),
        "\\begin{matrix}a & b & c\\end{matrix}"
    );
}

#[test]
fn rows_at_top_level() {
    let mut ed = Editor::default();
    // As in LyX, a one-line formula becomes an align, split at its first
    // relation; the cursor stays in the column it was in.
    run(&mut ed, "a=b<ROW>=c");
    assert_eq!(ed.latex(), "\\begin{align*}\na & =b\\\\\n & =c\n\\end{align*}");
    // Breaking in the middle moves the rest of the line down.
    let (mut ed, _) = Editor::from_latex("\\[a=b+c\\]");
    run(&mut ed, "<L><L><ROW>");
    assert_eq!(ed.latex(), "\\begin{align*}\na & =b\\\\\n & +c\n\\end{align*}");
    // Before the relation, the relation's side moves down too.
    let (mut ed, _) = Editor::from_latex("\\[ab=c\\]");
    run(&mut ed, "<HOME><R><ROW>");
    assert_eq!(ed.latex(), "\\begin{align*}\na & \\\\\nb & =c\n\\end{align*}");
    // A numbered equation gives a numbered align; undo restores it.
    let (mut ed, _) = Editor::from_latex("\\begin{equation}x\\end{equation}");
    run(&mut ed, "<ROW>");
    assert_eq!(ed.latex(), "\\begin{align}\nx & \\\\\n & \n\\end{align}");
    run(&mut ed, "<UNDO>");
    assert_eq!(ed.latex(), "\\begin{equation}\nx\n\\end{equation}");
}

#[test]
fn sized_delimiters() {
    // The size command and the delimiter typed after it are one thing.
    assert_eq!(typed(r"\bigl(a\bigr)"), r"\bigl(a\bigr)");
    assert_eq!(typed(r"\Bigl\langle x\Bigr\rangle "), r"\Bigl\langle x\Bigr\rangle");
    assert_eq!(typed(r"\biggl{a\biggr}"), r"\biggl\{a\biggr\}");
    assert_eq!(typed(r"a\bigm|b"), r"a\bigm|b");
    // One Backspace takes the whole delimiter.
    assert_eq!(typed(r"a\bigl(<BS>"), "a");
    // Read from LaTeX the same way, a space between the two included.
    let (ed, _) = Editor::from_latex(r"\bigl (x\bigr )");
    assert_eq!(ed.formula().body().len(), 3);
    assert_eq!(write_row(ed.formula().body()), r"\bigl(x\bigr)");
    // Not followed by a delimiter, the command stays as it is.
    assert_eq!(typed(r"\bigl x"), r"\bigl x");

    // Around a selection, from the delimiter dialog.
    let (mut ed, _) = Editor::from_latex("xab");
    run(&mut ed, "<SL><SL>");
    ed.insert_big_delimiters("Big", "[", r"\rangle");
    run(&mut ed, "c");
    assert_eq!(write_row(ed.formula().body()), r"x\Bigl[abc\Bigr\rangle");
    let mut ed = Editor::default();
    ed.insert_big_delimiters("bigg", ".", ")");
    run(&mut ed, "y");
    assert_eq!(write_row(ed.formula().body()), r"y\biggr)");
}

#[test]
fn arrays_of_any_size() {
    let mut ed = Editor::default();
    ed.insert_array(2, 3, Some('t'), "l|c");
    run(&mut ed, "a<TAB>b<TAB>c<TAB>d");
    assert_eq!(write_row(ed.formula().body()), r"\begin{array}[t]{l|cc}a & b & c\\ d &  & \end{array}");
    let mut ed = Editor::default();
    ed.insert_array(1, 2, None, "xyz");
    assert_eq!(write_row(ed.formula().body()), r"\begin{array}{cc} & \end{array}");
    let mut ed = Editor::default();
    ed.insert_matrix("bmatrix", 3, 1);
    run(&mut ed, "a<D>b<D>c");
    assert_eq!(write_row(ed.formula().body()), r"\begin{bmatrix}a\\ b\\ c\end{bmatrix}");
}

#[test]
fn limits_numbering_and_swaps() {
    // The operator after the cursor, else the one before, else the last.
    let (mut ed, _) = Editor::from_latex("a\\sum_{i}");
    assert!(ed.set_limits(Some(Some(false))));
    assert_eq!(write_row(ed.formula().body()), "a\\sum\\nolimits_{i}");
    assert!(ed.set_limits(Some(Some(true))));
    assert_eq!(write_row(ed.formula().body()), "a\\sum\\limits_{i}");
    assert!(ed.set_limits(Some(None)));
    assert_eq!(write_row(ed.formula().body()), "a\\sum_{i}");
    let (mut ed, _) = Editor::from_latex("\\int x");
    run(&mut ed, "<HOME>");
    assert!(ed.toggle_limits());
    assert_eq!(write_row(ed.formula().body()), "\\int\\limits x");
    let (mut ed, _) = Editor::from_latex("x+y");
    assert!(!ed.toggle_limits());

    // Numbers: display and equation, starred and unstarred.
    let (mut ed, _) = Editor::from_latex("\\[x\\]");
    assert!(ed.toggle_numbering() && ed.is_numbered());
    assert_eq!(ed.latex(), "\\begin{equation}\nx\n\\end{equation}");
    assert!(ed.toggle_numbering() && !ed.is_numbered());
    assert_eq!(ed.latex(), "\\[\nx\n\\]");
    let (mut ed, _) = Editor::from_latex("\\begin{align*}a&b\\end{align*}");
    ed.toggle_numbering();
    assert_eq!(ed.latex(), "\\begin{align}\na & b\n\\end{align}");
    let (mut ed, _) = Editor::from_latex("$x$");
    assert!(!ed.toggle_numbering());

    // Swapping takes the cursor along.
    let (mut ed, _) = Editor::from_latex("\\begin{matrix}a&b\\\\c&d\\end{matrix}");
    run(&mut ed, "<L>");
    ed.set_cursor(vec![miktexit_core::Step { node: 0, cell: 0 }, miktexit_core::Step { node: 0, cell: 0 }], 0, false);
    ed.swap_column();
    assert_eq!(write_row(ed.formula().body()), "\\begin{matrix}b & a\\\\ d & c\\end{matrix}");
    ed.swap_row();
    assert_eq!(write_row(ed.formula().body()), "\\begin{matrix}d & c\\\\ b & a\\end{matrix}");
    ed.swap_row();
    ed.swap_column();
    assert_eq!(write_row(ed.formula().body()), "\\begin{matrix}d & c\\\\ b & a\\end{matrix}");
}

#[test]
fn clipboard() {
    let (mut ed, _) = Editor::from_latex("a\\frac{1}{2}b");
    run(&mut ed, "<L><SL>");
    assert_eq!(ed.copy().as_deref(), Some("\\frac{1}{2}"));
    assert_eq!(ed.cut().as_deref(), Some("\\frac{1}{2}"));
    assert_eq!(write_row(ed.formula().body()), "ab");
    ed.paste("\\sqrt{x}");
    assert_eq!(write_row(ed.formula().body()), "a\\sqrt{x}b");
    ed.paste("$y^2$");
    assert_eq!(write_row(ed.formula().body()), "a\\sqrt{x}y^{2}b");
}

#[test]
fn completions_are_ranked_short_first() {
    let c = Editor::completions("in", 5);
    assert_eq!(c[0], "in");
    assert!(c.contains(&"inf") && c.contains(&"int"));
    assert!(Editor::completions("zzz", 5).is_empty());
}

/// Every corpus formula can be walked end to end with the arrow keys, and
/// deleting everything with Backspace never panics.
#[test]
fn corpus_survives_navigation_and_deletion() {
    let corpus = include_str!("corpus.tex").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('%'));
    for src in corpus {
        let (mut ed, _) = Editor::from_latex(src);
        let before = ed.latex();
        ed.move_home(false);
        for _ in 0..400 {
            ed.move_left(false);
        }
        // Walk right to the very end.
        let mut steps = 0;
        loop {
            let at = ed.cursor().clone();
            ed.move_right(false);
            if *ed.cursor() == at {
                break;
            }
            steps += 1;
            assert!(steps < 5000, "cursor never reaches the end: {src}");
        }
        // Then wander about in every direction.
        for i in 0..400 {
            match i % 7 {
                0 | 3 => ed.move_left(false),
                1 => {
                    ed.move_vertical(true);
                }
                2 | 5 => {
                    ed.move_vertical(false);
                }
                4 => ed.next_cell(false),
                _ => ed.move_left(true),
            }
        }
        ed.escape();
        assert_eq!(ed.latex(), before, "navigation changed the formula: {src}");
        for _ in 0..600 {
            ed.backspace();
        }
        for _ in 0..50 {
            ed.move_left(false);
            ed.backspace();
            ed.delete();
        }
    }
}

#[test]
fn lyx_shortcut_operations() {
    // Root with an index: the cursor starts in the index.
    let mut ed = Editor::default();
    ed.insert_root();
    ed.apply_keys("3<R>x");
    assert_eq!(write_row(ed.formula().body()), "\\sqrt[3]{x}");

    // Limits cycle: default, \limits, \nolimits, default.
    let (mut ed, _) = Editor::from_latex("\\int_{a}^{b}");
    assert!(ed.toggle_limits());
    assert_eq!(write_row(ed.formula().body()), "\\int\\limits_{a}^{b}");
    assert!(ed.toggle_limits());
    assert_eq!(write_row(ed.formula().body()), "\\int\\nolimits_{a}^{b}");
    assert!(ed.toggle_limits());
    assert_eq!(write_row(ed.formula().body()), "\\int_{a}^{b}");
    let (mut ed, _) = Editor::from_latex("x^{2}");
    assert!(!ed.toggle_limits());

    // Moving by words without entering anything, and deleting whole nodes.
    let (mut ed, _) = Editor::from_latex("a+\\frac{1}{2}=b");
    ed.step_over(false, false);
    ed.step_over(false, false);
    ed.type_char('x');
    assert_eq!(write_row(ed.formula().body()), "a+x\\frac{1}{2}=b");
    ed.delete_node(true);
    assert_eq!(write_row(ed.formula().body()), "a+x=b");
    ed.delete_node(false);
    assert_eq!(write_row(ed.formula().body()), "a+=b");
    ed.move_home(false);
    ed.delete_to_end();
    assert_eq!(write_row(ed.formula().body()), "");

    // Row and column copies.
    let (mut ed, _) = Editor::from_latex("\\begin{matrix}a&b\\end{matrix}");
    ed.apply_keys("<L>");
    ed.copy_row();
    assert_eq!(write_row(ed.formula().body()), "\\begin{matrix}a & b\\\\ a & b\\end{matrix}");
    ed.copy_column();
    assert_eq!(write_row(ed.formula().body()), "\\begin{matrix}a & b & b\\\\ a & b & b\\end{matrix}");
}

#[test]
fn selection_between_two_places_in_the_tree() {
    use miktexit_core::model::Step;
    let root = vec![Step { node: 0, cell: 0 }];
    let inside = |node: usize, cell: usize| vec![Step { node: 0, cell: 0 }, Step { node, cell }];

    // a \frac{12}{34} b : drag from inside the numerator to after `b`.
    let (mut ed, _) = Editor::from_latex("a\\frac{12}{34}b");
    ed.set_cursor(inside(1, 0), 1, false);
    ed.select_to(root.clone(), 3);
    assert_eq!(ed.copy().as_deref(), Some("\\frac{12}{34}b"));
    // Dragging back inside the numerator narrows to plain characters.
    ed.select_to(inside(1, 0), 2);
    assert_eq!(ed.copy().as_deref(), Some("2"));
    // Numerator to denominator: the fraction as a whole.
    ed.select_to(inside(1, 1), 1);
    assert_eq!(ed.copy().as_deref(), Some("\\frac{12}{34}"));
    // Leftwards past the fraction.
    ed.select_to(root.clone(), 0);
    assert_eq!(ed.copy().as_deref(), Some("a\\frac{12}{34}"));
    // The same position as the start: nothing selected.
    ed.select_to(inside(1, 0), 1);
    assert_eq!(ed.copy(), None);

    // Shift+click after an ordinary cursor placement.
    let (mut ed, _) = Editor::from_latex("abcd");
    ed.set_cursor(root.clone(), 1, false);
    ed.set_cursor(root.clone(), 3, true);
    assert_eq!(ed.copy().as_deref(), Some("bc"));
    ed.type_char('x');
    assert_eq!(write_row(ed.formula().body()), "axd");

    // Selecting a row, and Home/End stepping out of a cell.
    let (mut ed, _) = Editor::from_latex("a\\sqrt{xy}b");
    ed.set_cursor(inside(1, 0), 1, false);
    ed.select_row();
    assert_eq!(ed.copy().as_deref(), Some("xy"));
    ed.set_cursor(inside(1, 0), 1, false);
    ed.move_home(false);
    assert_eq!((ed.cursor().path.len(), ed.cursor().pos), (2, 0));
    // Out in front of the root, as in LyX, then to the start of the line.
    ed.move_home(false);
    assert_eq!((ed.cursor().path.len(), ed.cursor().pos), (1, 1));
    ed.move_home(false);
    assert_eq!((ed.cursor().path.len(), ed.cursor().pos), (1, 0));
    ed.set_cursor(inside(1, 0), 2, false);
    ed.move_end(false);
    assert_eq!((ed.cursor().path.len(), ed.cursor().pos), (1, 2));
    ed.move_end(false);
    assert_eq!((ed.cursor().path.len(), ed.cursor().pos), (1, 3));
}

#[test]
fn moving_by_words() {
    // A run of one kind, then the operators or relations next to it.
    let (mut ed, _) = Editor::from_latex("ab+cd=\\frac{1}{2}e");
    let pos = |ed: &Editor| (ed.cursor().path.len(), ed.cursor().pos);
    ed.move_home(false);
    let mut stops = Vec::new();
    for _ in 0..4 {
        ed.step_over(true, false);
        stops.push(pos(&ed));
    }
    // After "ab+", after "cd=", after the fraction and e, then nowhere.
    assert_eq!(stops, [(1, 3), (1, 6), (1, 8), (1, 8)]);
    let mut stops = Vec::new();
    for _ in 0..3 {
        ed.step_over(false, false);
        stops.push(pos(&ed));
    }
    assert_eq!(stops, [(1, 6), (1, 3), (1, 0)]);
    // Forward, back, forward ends where forward alone does.
    ed.step_over(true, false);
    let once = pos(&ed);
    ed.step_over(false, false);
    ed.step_over(true, false);
    assert_eq!(pos(&ed), once);
    // With Shift it selects.
    ed.move_home(false);
    ed.step_over(true, true);
    assert_eq!(ed.copy().as_deref(), Some("ab+"));

    // The first and last cell of the structure the cursor is in.
    let (mut ed, _) = Editor::from_latex("\\begin{matrix}ab&c\\\\d&ef\\end{matrix}");
    ed.set_cursor(vec![miktexit_core::Step { node: 0, cell: 0 }, miktexit_core::Step { node: 0, cell: 1 }], 1, false);
    ed.move_to_structure_edge(true, false);
    assert_eq!((ed.cursor().path[1].cell, ed.cursor().pos), (3, 2));
    ed.move_to_structure_edge(false, false);
    assert_eq!((ed.cursor().path[1].cell, ed.cursor().pos), (0, 0));
}

#[test]
fn home_and_end_step_through_a_grid() {
    let (mut ed, _) = Editor::from_latex("\\begin{matrix}ab&cd\\\\ef&gh\\end{matrix}");
    let cell = |n: usize| vec![miktexit_core::Step { node: 0, cell: 0 }, miktexit_core::Step { node: 0, cell: n }];
    let at = |ed: &Editor| (ed.cursor().path.len(), ed.cursor().path.last().map(|s| s.cell), ed.cursor().pos);
    // From inside the last cell: its start, the row's first cell, the
    // grid's first cell, then out in front.
    ed.set_cursor(cell(3), 1, false);
    ed.move_home(false);
    assert_eq!(at(&ed), (2, Some(3), 0));
    ed.move_home(false);
    assert_eq!(at(&ed), (2, Some(2), 0));
    ed.move_home(false);
    assert_eq!(at(&ed), (2, Some(0), 0));
    ed.move_home(false);
    assert_eq!((ed.cursor().path.len(), ed.cursor().pos), (1, 0));
    // And the other way.
    ed.set_cursor(cell(0), 1, false);
    ed.move_end(false);
    assert_eq!(at(&ed), (2, Some(0), 2));
    ed.move_end(false);
    assert_eq!(at(&ed), (2, Some(1), 2));
    ed.move_end(false);
    assert_eq!(at(&ed), (2, Some(3), 2));
    ed.move_end(false);
    assert_eq!((ed.cursor().path.len(), ed.cursor().pos), (1, 1));
}

#[test]
fn delete_at_the_end_of_a_cell_joins_cells_and_rows() {
    let grid = |src: &str, cell: usize, pos: usize| {
        let (mut ed, _) = Editor::from_latex(src);
        ed.set_cursor(vec![miktexit_core::Step { node: 0, cell: 0 }, miktexit_core::Step { node: 0, cell }], pos, false);
        ed.delete();
        write_row(ed.formula().body())
    };
    let m = "\\begin{matrix}a&b&c\\\\d&e&f\\end{matrix}";
    // The next cell is joined on and the rest of the row moves up.
    assert_eq!(grid(m, 0, 1), "\\begin{matrix}ab & c & \\\\ d & e & f\\end{matrix}");
    // From the last column the whole next row is taken up.
    assert_eq!(grid(m, 2, 1), "\\begin{matrix}a & b & cdef\\end{matrix}");
    // At the very end there is nothing to join.
    assert_eq!(grid(m, 5, 1), "\\begin{matrix}a & b & c\\\\ d & e & f\\end{matrix}");
    // An empty stretch from here to the same place in the next row: the
    // two rows become one. This undoes a line break.
    assert_eq!(
        grid("\\begin{matrix}a&&\\\\&b&c\\end{matrix}", 1, 0),
        "\\begin{matrix}a & b & c\\end{matrix}"
    );
    // An empty last row goes.
    assert_eq!(grid("\\begin{matrix}a&b\\\\&\\end{matrix}", 2, 0), "\\begin{matrix}a & b\\end{matrix}");
    // Ctrl+Enter and Delete are opposites.
    let (mut ed, _) = Editor::from_latex("\\begin{align*}a&=b+c\\end{align*}");
    ed.set_cursor(vec![miktexit_core::Step { node: 0, cell: 1 }], 2, false);
    run(&mut ed, "<ROW>");
    assert_eq!(ed.latex(), "\\begin{align*}\na & =b\\\\\n & +c\n\\end{align*}");
    ed.set_cursor(vec![miktexit_core::Step { node: 0, cell: 1 }], 2, false);
    run(&mut ed, "<DEL>");
    assert_eq!(ed.latex(), "\\begin{align*}\na & =b+c\n\\end{align*}");
    // An empty structure of one cell is deleted from inside.
    assert_eq!(typed("a\\sqrt <DEL>b"), "ab");
    // A fraction is not: its cells are not joined.
    assert_eq!(typed("\\frac a<DEL>"), "\\frac{a}{}");
}

#[test]
fn lines_and_alignment_of_an_array() {
    use miktexit_core::editor::GridFeature::*;
    let (mut ed, _) = Editor::from_latex("\\begin{array}{cc}a&b\\\\c&d\\end{array}");
    let cell = |n: usize| vec![miktexit_core::Step { node: 0, cell: 0 }, miktexit_core::Step { node: 0, cell: n }];
    ed.set_cursor(cell(0), 1, false);
    assert_eq!(ed.grid_feature(VlineRight(true)), Ok(()));
    assert_eq!(ed.grid_feature(VlineLeft(true)), Ok(()));
    assert_eq!(ed.grid_feature(Align('l')), Ok(()));
    assert_eq!(ed.grid_feature(Valign('t')), Ok(()));
    assert_eq!(write_row(ed.formula().body()), "\\begin{array}[t]{|l|c}a & b\\\\ c & d\\end{array}");
    // Lines above and below a row; the cursor keeps its place in the cell.
    assert_eq!(ed.grid_feature(HlineAbove(true)), Ok(()));
    assert_eq!(ed.cursor().pos, 2);
    assert_eq!(ed.grid_feature(HlineBelow(true)), Ok(()));
    ed.set_cursor(cell(3), 1, false);
    assert_eq!(ed.grid_feature(HlineBelow(true)), Ok(()));
    assert_eq!(
        write_row(ed.formula().body()),
        "\\begin{array}[t]{|l|c}\\hline a & b\\\\ \\hline c & d\\\\ \\hline & \\end{array}"
    );
    // Taking them away again, and asking for one that is not there.
    assert_eq!(ed.grid_feature(HlineBelow(false)), Ok(()));
    assert_eq!(ed.grid_feature(HlineBelow(false)), Err("There is no line there"));
    assert_eq!(ed.grid_feature(VlineRight(false)), Err("There is no line there"));
    assert_eq!(ed.grid_feature(Valign('c')), Ok(()));
    ed.set_cursor(cell(0), 0, false);
    assert_eq!(ed.grid_feature(HlineAbove(false)), Ok(()));
    assert_eq!(ed.grid_feature(VlineLeft(false)), Ok(()));
    assert_eq!(write_row(ed.formula().body()), "\\begin{array}{l|c}a & b\\\\ \\hline c & d\\end{array}");
    // Each change is one step of undo.
    run(&mut ed, "<UNDO>");
    assert_eq!(write_row(ed.formula().body()), "\\begin{array}{|l|c}a & b\\\\ \\hline c & d\\end{array}");

    // A matrix takes horizontal lines but has no column specification.
    let (mut ed, _) = Editor::from_latex("\\begin{pmatrix}a\\\\b\\end{pmatrix}");
    ed.set_cursor(cell(1), 0, false);
    assert_eq!(ed.grid_feature(HlineAbove(true)), Ok(()));
    assert!(ed.grid_feature(Align('r')).is_err());
    assert_eq!(write_row(ed.formula().body()), "\\begin{pmatrix}a\\\\ \\hline b\\end{pmatrix}");
    // Outside any grid nothing happens.
    let (mut ed, _) = Editor::from_latex("x");
    assert!(ed.grid_feature(HlineAbove(true)).is_err());
}

// ---- the user's macros ------------------------------------------------------

fn with_macros(preamble: &str) -> Editor {
    let mut ed = Editor::default();
    ed.set_macros(std::sync::Arc::new(miktexit_core::Macros::parse(preamble)));
    ed
}

fn typed_with(preamble: &str, script: &str) -> String {
    let mut ed = with_macros(preamble);
    run(&mut ed, script);
    ed.commit_command();
    write_row(ed.formula().body())
}

const PREAMBLE: &str = r"\newcommand{\R}{\mathbb{R}}
\newcommand{\norm}[1]{\left\lVert #1\right\rVert}
\newcommand{\pair}[2]{(#1,#2)}
\newcommand{\pow}[2][2]{#2^{#1}}";

#[test]
fn a_macro_with_arguments_is_a_structure() {
    // The cursor goes into the first argument; Tab moves to the next.
    assert_eq!(typed_with(PREAMBLE, r"\norm x<R>+1"), r"\norm{x}+1");
    assert_eq!(typed_with(PREAMBLE, r"\pair a<TAB>b<R>c"), r"\pair{a}{b}c");
    // A brace after the name opens the argument, it does not add a group.
    assert_eq!(typed_with(PREAMBLE, r"\norm{x<R>y"), r"\norm{x}y");
    // A macro without arguments is a symbol.
    assert_eq!(typed_with(PREAMBLE, r"x\in \R y"), r"x\in\R y");
    // The optional argument is left out when typing.
    assert_eq!(typed_with(PREAMBLE, r"\pow x<R>y"), r"\pow{x}y");
}

#[test]
fn a_macro_defined_with_delimiters_is_typed_like_any_other() {
    let preamble = r"\def\pair(#1,#2){\langle #1,#2\rangle}
\let\half\frac";
    // The delimiters are written for the user; Tab moves between cells.
    assert_eq!(typed_with(preamble, r"\pair a<TAB>b<R>+c"), r"\pair(a,b)+c");
    // Left and Right walk through the cells in order.
    assert_eq!(typed_with(preamble, r"\pair a<R>b<R>c<L><L><L>x"), r"\pair(a,xb)c");
    // A comma typed into the first cell does not end it.
    assert_eq!(typed_with(preamble, r"\pair a,b<TAB>c<R>"), r"\pair({a,b},c)");
    // A name given with \let behaves as what it stands for.
    assert_eq!(typed_with(preamble, r"\half 1<TAB>2<R>x"), r"\half{1}{2}x");
}

#[test]
fn a_selection_becomes_a_macros_argument() {
    let mut ed = with_macros(PREAMBLE);
    ed.set_latex("ab");
    run(&mut ed, r"<SL><SL>\norm ");
    assert_eq!(write_row(ed.formula().body()), r"\norm{ab}");
}

#[test]
fn macros_are_read_from_latex_and_offered_for_completion() {
    let mut ed = with_macros(PREAMBLE);
    ed.set_latex(r"\pow[3]{x}+\pair{a}{b}");
    assert_eq!(write_row(ed.formula().body()), r"\pow[3]{x}+\pair{a}{b}");
    assert_eq!(ed.formula().body()[0].cell_count(), 2);
    assert_eq!(ed.complete("no", 2), ["norm", "notin"]);
    assert_eq!(ed.complete("pa", 2), ["pair", "partial"]);
    // The user's own macro comes before a shorter built-in name.
    assert_eq!(ed.complete("p", 3), ["pow", "pair", "pi"]);
}

#[test]
fn changing_the_macros_rereads_the_formula() {
    let mut ed = Editor::default();
    ed.set_latex(r"\norm{x}");
    // Unknown: a name followed by a group.
    assert_eq!(ed.formula().body().len(), 2);
    ed.set_macros(std::sync::Arc::new(miktexit_core::Macros::parse(PREAMBLE)));
    assert_eq!(ed.formula().body().len(), 1);
    ed.set_macros(std::sync::Arc::new(miktexit_core::Macros::none()));
    assert_eq!(ed.formula().body().len(), 2);
    assert_eq!(write_row(ed.formula().body()), r"\norm{x}");
}
