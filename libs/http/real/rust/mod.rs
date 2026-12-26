//! The `http` library's runtime for Rust, with the standard library alone: what `use http;` adds to an app. A thread reads
//! each connection (`serve`, `wire`), one thread has the world and makes every call (`desk`).
//! What a request may be and what its answer is, libs/http/README.md says for every language.

mod answer;
mod desk;
mod log;
mod openapi;
mod request;
mod routes;
mod serve;
mod wire;

use crate::libs::cli::shell::{Failure, emit};
use crate::libs::cli_waits::turn::App;
use crate::libs::cli_waits::{Own, main_of};
use crate::rt::app::App as Manifest;
use crate::rt::live::Waits;
use crate::rt::program::Program;
use std::process::ExitCode;

pub fn main<P: Program>(manifest: &'static Manifest<P>, waits: &'static Waits<P>) -> ExitCode {
    let own = [
        Own { name: "openapi", usage: "openapi  prints what can be asked of it, as an OpenAPI document", run: document },
        Own { name: "serve", usage: serve::USAGE, run: serve::serve },
    ];
    main_of(manifest, waits, &own)
}

fn document<P: Program>(app: &App<P>, _: &[String]) -> Result<ExitCode, Failure> {
    emit(&mut std::io::stdout(), &openapi::document(app.manifest, &routes::Routes::of(app.manifest)));
    Ok(ExitCode::SUCCESS)
}
