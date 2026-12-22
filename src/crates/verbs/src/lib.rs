//! What `spec-lang` does, whoever asks.
//!
//! A [`Project`] is a program on disk. Loaded, it is what every verb works on:
//! [`test`], [`view`], [`build`], and [`batch`] for many programs at once. A verb prints nothing and ends no process;
//! its answer turns into a [`Reply`], which has one form whatever the verb.

pub mod batch;
pub mod build;
pub mod checks;
mod files;
mod project;
mod reply;
pub mod test;
pub mod view;

pub use project::{Loaded, Overlay, Project, Stage, Stopped};
pub use reply::Reply;
