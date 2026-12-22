//! `spec-lang`: the command line. It reads arguments and writes answers; the
//! verbs `test`, `view`, `edit` and `build` are in `spec-lang-verbs`, and `parse`,
//! `fmt` and `lir` are tools of the toolchain itself.
//!
//! Exit codes: 0 all green, 1 a refused program or a failed check, 2 usage
//! (for `parse` and `fmt`, also a path they cannot read).

mod args;
mod ask;
mod build_cmd;
mod edit_cmd;
mod fmt_cmd;
mod init_cmd;
mod lir_cmd;
mod lsp_cmd;
mod mcp_cmd;
mod parse_cmd;
mod render;
mod sources;
mod test_cmd;
mod view_cmd;

use spec_lang_world::stack::with_stack;
use std::process::ExitCode;

const USAGE: &str = "usage: spec-lang <command> [<project>] [args]

A project is a directory, or one .slg file. Without one: the nearest directory upward that holds a spec-lang.lock,
else the current directory.

  init [<dir>]                     make a directory a project: a lock file, a small green program, a guide for agents
  test [<project>] [<name>]...     run every @cases, test and law, or those a name means: a check, a module, or a
                                   declaration, for every check that reaches it
    --seed <n>                     base seed (default 0)
    --runs <n>                     runs per property test (default 100)
    --traces <n>                   traces per law (default 200)
    --steps <n>                    steps per trace (default 40)
    --jobs <n>                     worker threads (default: every core); output does not depend on it
    --since <commit>               only checks that could read something different since
    --seeds <a>..=<b>              one seed after another, up to the first that turns something red
    --on <target>                  then the same checks as that language's code, and where the two differ
    --mutate                       then small mistakes in what is named, or everywhere: which does no check notice?
    --watch                        again at every change of the project's files
    --deny warnings                lint warnings fail the run
    --no-cache                     run every check and keep no result; without it a check that passed runs again only
                                   when something it reads has changed
    --digests                      with --json: each passing check has a hash of what it saw (scripts/corpus/README.md)
  view [<project>] <decl>          a declaration: source, what it names, what names it, every check that reaches it
  view [<project>] --as pseudo [<module>]
  view [<project>] --as diagram --kind <kind> [--format mermaid|plantuml|json|markdown] [<subject>]
  edit [<project>] <what> [--base <handle>] [--reads <name>=<handle>]... [--dry-run]
                                   change a program by name; written only when the result checks (src/README.md, Editing)
    --replace <decl> [--at <part>] --with <text>
    --add <module or decl> [--at <row> | --before <part> | --after <part>] --with <text>
    --create <module> --with <text>
    --remove <module or decl> [--at <part>]
    --move <decl> --to <module>    or, beside its like: --move <decl> [--at <part>] --before | --after <part>
    --rename <decl> [--at <variant or local>] --to <name>
  edit [<project>] -               several edits, all or none: {\"edits\": [{\"op\": \"replace\", \"target\": .., \"with\": ..}, ..]}
  build [<project>] [--app <name>] --out <dir>   check, then print each app with the printer its @target names
  build [<project>] --target <t> --tests --out <dir>   print the program's checks for one target; <dir>/bin/test runs them

  mcp [<project>]                  serve view, edit, test and build as tools over standard input and output, until it ends

  lsp                              a language server on standard input and output, for an editor (editors/README.md)

  With --json, test, view, edit and build answer with one JSON object on one line (src/README.md, The reply).

  build --batch [<name>=]<project>... --target <t>|all... --out <dir>   the checks of many programs for many targets
  parse <path>...                  check the form of .slg files and ```slg fences in .md files
  fmt [--check] <path>...          rewrite .slg files in the one layout; --check only names them, fences in .md files too
  lir [<project>] [--json]         the program lowered to the LIR (crates/lir/README.md)
  lir [<project>] --eval [options] run every check on the LIR evaluator; options as `test`; --json: one object per check
";

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // A program may recurse deeper than the main thread's stack goes.
    ExitCode::from(with_stack(|| run(&argv)))
}

/// What [`USAGE`] says of one command: its lines, and those indented below them.
fn usage_of(command: &str) -> String {
    let mut of = "";
    let its = USAGE.lines().filter(|line| {
        if let Some(head) = line.strip_prefix("  ").filter(|rest| !rest.starts_with(' ')) {
            of = head.split(' ').next().unwrap_or("");
        }
        of == command && !line.is_empty()
    });
    its.map(|line| format!("{line}\n")).collect()
}

fn run(argv: &[String]) -> u8 {
    let Some((command, args)) = argv.split_first() else {
        eprint!("{USAGE}");
        return 2;
    };
    if args.iter().any(|a| a == "--help") || args.first().is_some_and(|a| a == "-h") {
        let usage = usage_of(command);
        eprint!("{}", if usage.is_empty() { USAGE } else { "" });
        render::emit(&usage);
        return if usage.is_empty() { 2 } else { 0 };
    }
    let code = match command.as_str() {
        "init" => init_cmd::run(args),
        "test" => test_cmd::run(args),
        "view" => view_cmd::run(args),
        "edit" => edit_cmd::run(args),
        "build" => build_cmd::run(args),
        "mcp" => mcp_cmd::run(args),
        "lsp" => lsp_cmd::run(args),
        "lir" => lir_cmd::run(args),
        "parse" => parse_cmd::run(args),
        "fmt" => fmt_cmd::run(args),
        "--help" | "-h" => {
            render::emit(USAGE);
            Ok(0)
        }
        _ => {
            eprint!("{USAGE}");
            Ok(2)
        }
    };
    code.unwrap_or_else(|why| {
        eprintln!("error: {why}; `spec-lang --help` has the usage");
        2
    })
}
