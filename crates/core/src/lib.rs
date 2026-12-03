//! miktexit-core: formula model, LaTeX parser and writer, and editing.
//!
//! This crate has no dependencies and does no I/O, so it can be embedded
//! anywhere.

pub mod commands;
pub mod editor;
pub mod model;
pub mod parser;
pub mod symbols;
pub mod writer;

pub use model::{Formula, Grid, Hull, Node, Path, Row, Step};
pub use parser::{parse_formula, parse_row, Parsed};
pub use writer::{write_body, write_formula, write_row};
