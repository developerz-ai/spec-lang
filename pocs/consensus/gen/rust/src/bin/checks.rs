//! Runs every check of the program: `bin/test`.

fn main() -> std::process::ExitCode {
    program::rt::report::main::<program::machine::Machine>(false)
}
