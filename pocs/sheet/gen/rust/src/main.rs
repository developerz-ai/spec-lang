//! `sheet`: the app `apps.rust.SheetRust`, run by the `pipe` library's runtime.

fn main() -> std::process::ExitCode {
    program::rt::budget::with_stack(|| program::libs::pipe::main(&program::manifest::APP))
}
