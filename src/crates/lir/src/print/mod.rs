//! Renderings of the LIR: readable text and JSON.

pub mod json;
mod pass;
pub mod text;

pub use pass::{pass, pass_hash};
