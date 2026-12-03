//! The formula tree.
//!
//! A formula is a tree of [`Node`]s. Every place the cursor can sit in is a
//! [`Row`]: an ordered sequence of nodes. Structures such as fractions own
//! one or more rows (their "cells").
//!
//! Characters are stored one per node; numbers and identifiers are not
//! grouped. Scripts are a node of their own that follows the thing they
//! attach to, which keeps a row flat and easy to edit.

/// An editable sequence of nodes.
pub type Row = Vec<Node>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// A letter, digit or punctuation character.
    Char(char),
    /// A control sequence without arguments: `\alpha`, `\sin`, `\quad`, `\,`,
    /// and any command the editor does not know. The name has no backslash.
    Sym(String),
    /// An explicit brace group `{...}`.
    Group(Row),
    /// A command with arguments, e.g. `\frac{a}{b}` or `\sqrt[3]{x}`.
    Cmd { name: String, opt: Option<Row>, args: Vec<Row> },
    /// A user macro written with delimiters between its arguments, as
    /// defined by `\def\pair(#1,#2){...}` and used as `\pair(a,b)`.
    /// `seps` holds the text before the first argument, between each two,
    /// and after the last: one more entry than there are arguments.
    Macro { name: String, seps: Vec<String>, args: Vec<Row> },
    /// Sub- and superscript attached to the preceding node.
    Script { sub: Option<Row>, sup: Option<Row> },
    /// `\left< ... \right>` with stretchy delimiters. A delimiter is stored
    /// as LaTeX source: `(`, `\{`, `\langle`, or `.` for none.
    Delim { left: String, right: String, body: Row },
    /// Text-mode material such as `\text{if }`. The body holds one
    /// [`Node::Char`] per source character (spaces included), because math
    /// rules do not apply inside it.
    Text { name: String, body: Row },
    /// A grid environment such as `pmatrix`, `cases` or `aligned`.
    Env { name: String, arg: Option<String>, grid: Grid },
    /// Source kept verbatim because the editor cannot represent it.
    Raw(String),
}

/// Rows and columns of cells, as used by matrices and alignments.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Grid {
    pub rows: Vec<Vec<Row>>,
    /// Optional `[length]` given after the `\\` that ends each row.
    pub skips: Vec<Option<String>>,
}

impl Grid {
    pub fn new(rows: usize, cols: usize) -> Self {
        Grid { rows: vec![vec![Row::new(); cols]; rows], skips: vec![None; rows] }
    }

    pub fn single(row: Row) -> Self {
        Grid { rows: vec![vec![row]], skips: vec![None] }
    }

    pub fn ncols(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }

    pub fn nrows(&self) -> usize {
        self.rows.len()
    }

    /// Pads every row to the same number of columns.
    pub fn normalize(&mut self) {
        let n = self.ncols().max(1);
        for r in &mut self.rows {
            r.resize(n, Row::new());
        }
        self.skips.resize(self.rows.len(), None);
    }
}

/// The outer environment of a formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hull {
    /// `$...$`
    Inline,
    /// `\[...\]`
    Display,
    /// `\begin{name}...\end{name}`, e.g. `equation`, `align*`, `gather`.
    Env(String),
}

impl Hull {
    /// True for environments whose body is a grid of `&`/`\\` cells.
    pub fn is_grid(&self) -> bool {
        match self {
            Hull::Env(name) => {
                let base = name.trim_end_matches('*');
                matches!(base, "align" | "alignat" | "flalign" | "gather" | "multline" | "eqnarray")
            }
            _ => false,
        }
    }
}

/// A complete formula: its outer environment and contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formula {
    pub hull: Hull,
    /// Argument of the environment, e.g. the `{2}` of `alignat`.
    pub arg: Option<String>,
    /// A 1x1 grid for simple hulls.
    pub grid: Grid,
}

impl Formula {
    pub fn display(row: Row) -> Self {
        Formula { hull: Hull::Display, arg: None, grid: Grid::single(row) }
    }

    /// The single row of a non-grid formula.
    pub fn body(&self) -> &Row {
        &self.grid.rows[0][0]
    }

    pub fn body_mut(&mut self) -> &mut Row {
        &mut self.grid.rows[0][0]
    }
}

impl Node {
    pub fn sym(name: &str) -> Node {
        Node::Sym(name.to_string())
    }

    pub fn cmd(name: &str, args: Vec<Row>) -> Node {
        Node::Cmd { name: name.to_string(), opt: None, args }
    }

    /// Number of cells (rows the cursor can enter) this node owns.
    pub fn cell_count(&self) -> usize {
        match self {
            Node::Char(_) | Node::Sym(_) | Node::Raw(_) => 0,
            Node::Group(_) | Node::Delim { .. } | Node::Text { .. } => 1,
            Node::Cmd { opt, args, .. } => args.len() + usize::from(opt.is_some()),
            Node::Macro { args, .. } => args.len(),
            Node::Script { sub, sup } => usize::from(sub.is_some()) + usize::from(sup.is_some()),
            Node::Env { grid, .. } => grid.rows.iter().map(Vec::len).sum(),
        }
    }

    /// The `idx`-th cell. Order: optional argument first, then arguments;
    /// subscript before superscript; grids row by row.
    pub fn cell(&self, idx: usize) -> Option<&Row> {
        match self {
            Node::Group(r) | Node::Delim { body: r, .. } | Node::Text { body: r, .. } => (idx == 0).then_some(r),
            Node::Cmd { opt, args, .. } => match opt {
                Some(o) if idx == 0 => Some(o),
                Some(_) => args.get(idx - 1),
                None => args.get(idx),
            },
            Node::Macro { args, .. } => args.get(idx),
            Node::Script { sub, sup } => match (sub, sup, idx) {
                (Some(s), _, 0) => Some(s),
                (Some(_), Some(p), 1) => Some(p),
                (None, Some(p), 0) => Some(p),
                _ => None,
            },
            Node::Env { grid, .. } => grid.rows.iter().flatten().nth(idx),
            _ => None,
        }
    }

    pub fn cell_mut(&mut self, idx: usize) -> Option<&mut Row> {
        match self {
            Node::Group(r) | Node::Delim { body: r, .. } | Node::Text { body: r, .. } => (idx == 0).then_some(r),
            Node::Cmd { opt, args, .. } => match opt {
                Some(o) if idx == 0 => Some(o),
                Some(_) => args.get_mut(idx - 1),
                None => args.get_mut(idx),
            },
            Node::Macro { args, .. } => args.get_mut(idx),
            Node::Script { sub, sup } => match (sub, sup, idx) {
                (Some(s), _, 0) => Some(s),
                (Some(_), Some(p), 1) => Some(p),
                (None, Some(p), 0) => Some(p),
                _ => None,
            },
            Node::Env { grid, .. } => grid.rows.iter_mut().flatten().nth(idx),
            _ => None,
        }
    }
}

/// One step down the tree: into cell `cell` of node number `node` of the
/// current row. For the first step of a path, `node` is ignored and `cell`
/// is the index into the formula's outer grid (row by row).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Step {
    pub node: usize,
    pub cell: usize,
}

/// Address of a row inside a formula. Never empty.
pub type Path = Vec<Step>;

impl Formula {
    /// Path of the first cell of the formula.
    pub fn root_path() -> Path {
        vec![Step { node: 0, cell: 0 }]
    }

    pub fn row_at(&self, path: &[Step]) -> Option<&Row> {
        let (first, rest) = path.split_first()?;
        let mut row = self.grid.rows.iter().flatten().nth(first.cell)?;
        for step in rest {
            row = row.get(step.node)?.cell(step.cell)?;
        }
        Some(row)
    }

    pub fn row_at_mut(&mut self, path: &[Step]) -> Option<&mut Row> {
        let (first, rest) = path.split_first()?;
        let mut row = self.grid.rows.iter_mut().flatten().nth(first.cell)?;
        for step in rest {
            row = row.get_mut(step.node)?.cell_mut(step.cell)?;
        }
        Some(row)
    }

    /// The node that owns the row at `path`, or `None` for an outer cell.
    pub fn owner_at(&self, path: &[Step]) -> Option<&Node> {
        let (last, parent) = path.split_last()?;
        if parent.is_empty() {
            return None;
        }
        self.row_at(parent)?.get(last.node)
    }
}
