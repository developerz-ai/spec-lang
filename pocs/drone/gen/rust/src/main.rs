//! `drone`: the app `apps.rust.DroneRust`, run by the `cli` library's runtime.

fn main() -> std::process::ExitCode {
    program::rt::budget::with_stack(|| program::libs::cli::main(&program::manifest::APP))
}
