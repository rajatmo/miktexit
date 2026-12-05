//! The delimiter and matrix dialogs: the choices the toolbar's quick
//! buttons do not offer.

use super::*;

/// The delimiters on offer: what is shown, and its LaTeX. The last one
/// stands for no delimiter on that side.
const DELIMITERS: &[(&str, &str)] = &[
    ("(", "("),
    (")", ")"),
    ("[", "["),
    ("]", "]"),
    ("{", "\\{"),
    ("}", "\\}"),
    ("|", "|"),
    ("‖", "\\|"),
    ("⟨", "\\langle"),
    ("⟩", "\\rangle"),
    ("⌊", "\\lfloor"),
    ("⌋", "\\rfloor"),
    ("⌈", "\\lceil"),
    ("⌉", "\\rceil"),
    ("/", "/"),
    ("\\", "\\backslash"),
    ("↑", "\\uparrow"),
    ("↓", "\\downarrow"),
    ("↕", "\\updownarrow"),
    ("none", "."),
];

/// The delimiter that closes `left`, as an index into [`DELIMITERS`].
fn partner(left: usize) -> usize {
    match DELIMITERS[left].1 {
        "(" | "[" | "\\{" | "\\langle" | "\\lfloor" | "\\lceil" => left + 1,
        ")" | "]" | "\\}" | "\\rangle" | "\\rfloor" | "\\rceil" => left - 1,
        _ => left,
    }
}

/// Sizes: growing with the contents, then TeX's four fixed ones.
const SIZES: &[(&str, &str)] = &[
    ("Grows with the contents", ""),
    ("big", "big"),
    ("Big", "Big"),
    ("bigg", "bigg"),
    ("Bigg", "Bigg"),
];

/// What the delimiter dialog is set to.
pub struct DelimiterChoice {
    pub left: usize,
    pub right: usize,
    /// Choosing one side sets the other to its partner.
    pub matched: bool,
    pub size: usize,
}

impl Default for DelimiterChoice {
    fn default() -> Self {
        DelimiterChoice { left: 0, right: 1, matched: true, size: 0 }
    }
}

/// Matrix kinds: the label, the environment, and whether it takes a
/// column specification.
const MATRICES: &[(&str, &str)] = &[
    ("( )  pmatrix", "pmatrix"),
    ("[ ]  bmatrix", "bmatrix"),
    ("{ }  Bmatrix", "Bmatrix"),
    ("| |  vmatrix", "vmatrix"),
    ("‖ ‖  Vmatrix", "Vmatrix"),
    ("No delimiters  matrix", "matrix"),
    ("Small, for text  smallmatrix", "smallmatrix"),
    ("With alignment and lines  array", "array"),
];

/// What the matrix dialog is set to.
pub struct MatrixChoice {
    pub rows: usize,
    pub cols: usize,
    pub kind: usize,
    /// Column specification of an `array`: `l`, `c`, `r` and `|`.
    pub columns: String,
    /// `'c'`, `'t'` or `'b'`: which row of an `array` sits on the line.
    pub valign: char,
}

impl Default for MatrixChoice {
    fn default() -> Self {
        MatrixChoice { rows: 2, cols: 2, kind: 0, columns: String::new(), valign: 'c' }
    }
}

impl App {
    /// Inserts what the delimiter dialog is set to, around the selection.
    pub(super) fn insert_chosen_delimiters(&mut self) {
        let (left, right) = (DELIMITERS[self.delimiters.left].1, DELIMITERS[self.delimiters.right].1);
        match SIZES[self.delimiters.size].1 {
            "" => self.editor.insert_delimiters(left, right),
            size => self.editor.insert_big_delimiters(size, left, right),
        }
        self.focus_canvas = true;
    }

    /// Inserts what the matrix dialog is set to.
    pub(super) fn insert_chosen_matrix(&mut self) {
        let m = &self.matrix;
        match MATRICES[m.kind].1 {
            "array" => {
                let valign = (m.valign != 'c').then_some(m.valign);
                self.editor.insert_array(m.rows, m.cols, valign, &m.columns.clone());
            }
            name => self.editor.insert_matrix(name, m.rows, m.cols),
        }
        self.focus_canvas = true;
    }

    pub(super) fn delimiter_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_delimiters;
        let mut insert = false;
        egui::Window::new("Delimiters")
            .collapsible(false)
            .open(&mut open)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.screen_rect().center())
            .show(ctx, |ui| {
                let choice = &mut self.delimiters;
                for (label, left_side) in [("Left", true), ("Right", false)] {
                    // One line for each side, however many choices: the
                    // window grows to hold it.
                    ui.horizontal(|ui| {
                        ui.add_sized([44.0, 20.0], egui::Label::new(label));
                        for (i, (shown, _)) in DELIMITERS.iter().enumerate() {
                            let current = if left_side { choice.left } else { choice.right };
                            let text = egui::RichText::new(*shown).size(if *shown == "none" { 13.0 } else { 17.0 });
                            if ui.add(egui::SelectableLabel::new(current == i, text)).clicked() {
                                if left_side {
                                    choice.left = i;
                                } else {
                                    choice.right = i;
                                }
                                if choice.matched {
                                    let other = partner(i);
                                    if left_side {
                                        choice.right = other;
                                    } else {
                                        choice.left = other;
                                    }
                                }
                            }
                        }
                    });
                }
                ui.checkbox(&mut choice.matched, "Keep the two sides matched");
                ui.horizontal(|ui| {
                    ui.label("Size");
                    egui::ComboBox::from_id_salt("delimiter-size").selected_text(SIZES[choice.size].0).show_ui(ui, |ui| {
                        for (i, (label, _)) in SIZES.iter().enumerate() {
                            ui.selectable_value(&mut choice.size, i, *label);
                        }
                    });
                });
                ui.add_space(4.0);
                let (l, r) = (DELIMITERS[choice.left].1, DELIMITERS[choice.right].1);
                let preview = match SIZES[choice.size].1 {
                    "" => format!("\\left{l} … \\right{r}"),
                    size => {
                        let side = |tag: &str, d: &str| if d == "." { String::new() } else { format!("\\{size}{tag}{d}") };
                        format!("{} … {}", side("l", l), side("r", r))
                    }
                };
                ui.label(egui::RichText::new(preview).monospace().weak());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    insert = ui.button("Insert").on_hover_text_at_pointer("Around the selection, if there is one").clicked();
                });
            });
        self.show_delimiters = open;
        if insert {
            self.insert_chosen_delimiters();
        }
    }

    pub(super) fn matrix_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_matrix;
        let mut insert = false;
        egui::Window::new("Matrix")
            .collapsible(false)
            .open(&mut open)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.screen_rect().center())
            .show(ctx, |ui| {
                let m = &mut self.matrix;
                egui::Grid::new("matrix-grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Rows");
                    ui.add(egui::DragValue::new(&mut m.rows).range(1..=30));
                    ui.end_row();
                    ui.label("Columns");
                    ui.add(egui::DragValue::new(&mut m.cols).range(1..=30));
                    ui.end_row();
                    ui.label("Kind");
                    egui::ComboBox::from_id_salt("matrix-kind").width(230.0).selected_text(MATRICES[m.kind].0).show_ui(
                        ui,
                        |ui| {
                            for (i, (label, _)) in MATRICES.iter().enumerate() {
                                ui.selectable_value(&mut m.kind, i, *label);
                            }
                        },
                    );
                    ui.end_row();
                    if MATRICES[m.kind].1 == "array" {
                        ui.label("Columns as");
                        ui.add(egui::TextEdit::singleline(&mut m.columns).desired_width(120.0).hint_text("c|cc"))
                            .on_hover_text_at_pointer("l, c or r for each column, | for a line between two.\nLeft empty, every column is centred.");
                        ui.end_row();
                        ui.label("On the line");
                        ui.horizontal(|ui| {
                            for (label, value) in [("Middle", 'c'), ("Top row", 't'), ("Bottom row", 'b')] {
                                ui.radio_value(&mut m.valign, value, label);
                            }
                        });
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                insert = ui.button("Insert").clicked();
            });
        self.show_matrix = open;
        if insert {
            self.insert_chosen_matrix();
        }
    }
}
