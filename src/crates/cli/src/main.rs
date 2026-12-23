//! `spec-lang`: the command line.
//!
//! ```text
//! spec-lang parse <path>...          form check of .slg files and ```slg fences in .md files
//! spec-lang fmt [--check] <path>...  .slg files in the one layout
//! spec-lang test <dir|file> [--seed N] [--runs N] [--traces N] [--steps N] [--json [--digests]] [--deny warnings]
//! spec-lang view <dir|file> <decl> [--json] | --as pseudo|diagram ...
//! spec-lang build <dir|file> [--app <name>] --out <dir>
//! spec-lang build <dir|file> --target <t> --tests --out <dir>
//! spec-lang build --batch [<name>=]<dir|file>... --target <t>|all... --out <dir>
//! spec-lang lir <dir|file> [--json] [--eval [--seed N] ...]
//! ```
//! Exit codes: 0 all green, 1 a refused program or a failed check, 2 usage
//! (for `parse` and `fmt`, also a path they cannot read).

mod args;
mod build_cmd;
mod fmt_cmd;
mod lir_cmd;
mod output;
mod parse_cmd;
mod sources;
mod test_cmd;
mod view_cmd;

use spec_lang_world::stack::with_stack;
use std::process::ExitCode;

const USAGE: &str = "usage: spec-lang <command> [args]

commands:
  parse <path>...                  check the form of .slg files and ```slg fences in .md files
  fmt [--check] <path>...          rewrite .slg files in the one layout; --check only names them, fences in .md files too
  test <project> [options]         run every @cases, test and law of a project directory or file
    --seed <n>                     base seed (default 0)
    --runs <n>                     runs per property test (default 100)
    --traces <n>                   traces per law (default 200)
    --steps <n>                    steps per trace (default 40)
    --jobs <n>                     worker threads (default: every core); output does not depend on it
    --json                         one JSON object per line
    --digests                      with --json: each passing check has a hash of what it saw (scripts/corpus/README.md)
    --deny warnings                lint warnings fail the run
  view <project> <decl> [--json]   a declaration: source, what names it, every check that reaches it
  build <project> [--app <name>] --out <dir>   check, then print each app with the printer its @target names
  build <project> --target <t> --tests --out <dir>   print the program's checks for one target; <dir>/bin/test runs them
  build --batch [<name>=]<project>... --target <t>|all... --out <dir>   the checks of many programs for many targets
  lir <project> [--json]           the program lowered to the LIR (crates/lir/README.md)
  lir <project> --eval [options]   run every check on the LIR evaluator; options as `test`; --json: one object per check
  view <project> --as pseudo [<module>]
  view <project> --as diagram --kind <kind> [--format mermaid|plantuml|json|markdown] [<subject>]
";

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // A program may recurse deeper than the main thread's stack goes.
    ExitCode::from(with_stack(|| run(&argv)))
}

fn run(argv: &[String]) -> u8 {
    match argv.first().map(String::as_str) {
        Some("parse") => parse_cmd::run(argv.get(1..).unwrap_or(&[])),
        Some("fmt") => fmt_cmd::run(argv.get(1..).unwrap_or(&[])),
        Some("test") => test_cmd::run(argv.get(1..).unwrap_or(&[])),
        Some("view") => view_cmd::run(argv.get(1..).unwrap_or(&[])),
        Some("build") => build_cmd::run(argv.get(1..).unwrap_or(&[])),
        Some("lir") => lir_cmd::run(argv.get(1..).unwrap_or(&[])),
        Some("--help" | "-h") => {
            print!("{USAGE}");
            0
        }
        _ => {
            eprint!("{USAGE}");
            2
        }
    }
}
