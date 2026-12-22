//! `raft`: the app `apps.rust.RaftRust`, run by the `peer` library's runtime.

fn main() -> std::process::ExitCode {
    program::libs::peer::main(&program::manifest::APP)
}
