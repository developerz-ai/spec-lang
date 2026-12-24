//! `spec-lang`: the command line. It reads arguments and writes answers; the
//! verbs are in `spec-lang-verbs`, and `parse`, `fmt` and `lir` are tools of the toolchain itself.
//!
//! Exit codes: 0 all green, 1 a refused program or a failed check, 2 usage
//! (for `parse` and `fmt`, also a path they cannot read), 3 `land` waits for somebody's word.

mod args;
mod ask;
mod bench_cmd;
mod build_cmd;
mod colour;
mod commands;
mod completions_cmd;
mod diff_cmd;
mod doctor_cmd;
mod edges_cmd;
mod edit_cmd;
mod explain_cmd;
mod fill_cmd;
mod fmt_cmd;
mod init_cmd;
mod land_cmd;
mod laws_cmd;
mod lir_cmd;
mod lsp_cmd;
mod mcp_cmd;
mod parse_cmd;
mod prove_cmd;
mod questions_cmd;
mod render;
mod repl_cmd;
mod retrace_cmd;
mod run_cmd;
mod screen;
mod sources;
mod story_cmd;
mod test_cmd;
mod view_cmd;
mod watch;

use spec_lang_world::stack::with_stack;
use std::process::ExitCode;

#[cfg(all(target_env = "musl", feature = "mimalloc"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // A program may recurse deeper than the main thread's stack goes.
    ExitCode::from(with_stack(|| run(&argv)))
}

fn run(argv: &[String]) -> u8 {
    let Some((name, args)) = argv.split_first() else {
        eprint!("{}", commands::overview());
        return 2;
    };
    let answered = match name.as_str() {
        "--help" | "-h" => help(&[]),
        "help" => help(args),
        "--version" | "-V" => {
            render::emit(&format!("spec-lang {}\n", version()));
            Ok(0)
        }
        _ => match commands::named(name) {
            Err(why) => Err(why),
            Ok(command) if args.iter().any(|a| a == "--help" || a == "-h") => {
                render::emit(command.help);
                Ok(0)
            }
            Ok(command) => command
                .read(args)
                .and_then(|args| (command.run)(&args))
                .map_err(|why| format!("{why}\n`spec-lang help {name}` says what it takes")),
        },
    };
    answered.unwrap_or_else(|why| {
        eprintln!("error: {why}");
        2
    })
}

/// `spec-lang help [<command>]`.
fn help(args: &[String]) -> Result<u8, String> {
    match args {
        [] => render::emit(&commands::overview()),
        [name, ..] => render::emit(commands::named(name)?.help),
    }
    Ok(0)
}

/// The release, and the commit it was built from where the build says so.
pub fn version() -> String {
    let commit = option_env!("SPEC_LANG_COMMIT").map(|c| format!(" ({})", c.get(..12).unwrap_or(c)));
    env!("CARGO_PKG_VERSION").to_string() + &commit.unwrap_or_default()
}
