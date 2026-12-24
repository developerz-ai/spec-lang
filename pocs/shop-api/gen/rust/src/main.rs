//! `shop`: the app `apps.rust.ShopRust`, run by the `http` library's runtime.

fn main() -> std::process::ExitCode {
    program::libs::http::main(&program::manifest::APP, &program::manifest::WAITS)
}
