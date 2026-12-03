//! miktexit-layout: on-screen layout and drawing of formulas.
//!
//! The on-screen rendering exists for editing. Final output is always
//! typeset by MiKTeX (see `miktexit-render`).

pub mod engine;
pub mod font;
pub mod raster;

pub use engine::{Engine, Ink, Item, Layout, RowGeom, Style};
pub use font::MathFont;
