//! Libraries: finding `libs/<name>/`, reading its `vocab.slg` and
//! `pretend.slg` into the data of [`crate::library`], and checking a note
//! or trigger written in a program against what its library declares.
//!
//! Nothing here knows a library by name: every note, trigger, handler and app
//! shape comes from the files.

mod find;
mod handlers;
mod uses;
mod words;

pub(crate) use find::{LibSource, find_libraries, searched};
pub(crate) use words::form;
