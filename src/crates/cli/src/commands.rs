//! The commands, one row each: what `spec-lang` runs, what its help says, what a shell completes.

use crate::args::{Args, SAMPLING};
use crate::{
    bench_cmd, build_cmd, completions_cmd, diff_cmd, doctor_cmd, edges_cmd, edit_cmd, explain_cmd, fmt_cmd, init_cmd,
    lir_cmd, lsp_cmd, mcp_cmd, parse_cmd, prove_cmd, questions_cmd, repl_cmd, run_cmd, story_cmd, test_cmd, view_cmd,
};
use spec_lang_ir::nearest;

pub struct Command {
    pub name: &'static str,
    /// All it takes, with examples. The first line says what it does.
    pub help: &'static str,
    /// The flags that stand alone.
    pub switches: &'static [&'static str],
    /// The flags a value follows, a list of them after another.
    pub options: &'static [&'static [&'static str]],
    pub run: fn(&Args<'_>) -> Result<u8, String>,
}

/// What people come for, and the commands that do it.
pub static GROUPS: [(&str, &[Command]); 4] = [
    (
        "Begin",
        &[
            Command {
                name: "init",
                help: include_str!("help/init.txt"),
                switches: &[],
                options: &[&["--app", "--target"]],
                run: init_cmd::run,
            },
            Command {
                name: "explain",
                help: include_str!("help/explain.txt"),
                switches: &["--write", "--json"],
                options: &[],
                run: explain_cmd::run,
            },
        ],
    ),
    (
        "Every day",
        &[
            Command {
                name: "test",
                help: include_str!("help/test.txt"),
                switches: &[
                    "--json",
                    "--stream",
                    "--digests",
                    "--no-cache",
                    "--no-mends",
                    "--watch",
                    "--mutate",
                    "--coverage",
                ],
                options: &[&SAMPLING, &["--deny", "--since", "--seeds", "--on", "--find", "--in", "--replay"]],
                run: test_cmd::run,
            },
            Command {
                name: "prove",
                help: include_str!("help/prove.txt"),
                switches: &["--json", "--check", "--all"],
                options: &[&["--budget", "--runs", "--seed", "--jobs"]],
                run: prove_cmd::run,
            },
            Command {
                name: "run",
                help: include_str!("help/run.txt"),
                switches: &["--json"],
                options: &[&["--in"]],
                run: run_cmd::run,
            },
            Command {
                name: "repl",
                help: include_str!("help/repl.txt"),
                switches: &[],
                options: &[&["--in"]],
                run: repl_cmd::run,
            },
            Command {
                name: "view",
                help: include_str!("help/view.txt"),
                switches: &["--json"],
                options: &[&["--as", "--kind", "--format"]],
                run: view_cmd::run,
            },
            Command {
                name: "edit",
                help: include_str!("help/edit.txt"),
                switches: &["--json", "--dry-run", "--no-cache"],
                options: &[&SAMPLING, &edit_cmd::DO, &edit_cmd::HOW],
                run: edit_cmd::run,
            },
            Command {
                name: "diff",
                help: include_str!("help/diff.txt"),
                switches: &["--json", "--markdown", "--story", "--no-cache"],
                options: &[&SAMPLING, &["--only"]],
                run: diff_cmd::run,
            },
            Command {
                name: "story",
                help: include_str!("help/story.txt"),
                switches: &["--json", "--markdown"],
                options: &[&SAMPLING],
                run: story_cmd::run,
            },
            Command {
                name: "edges",
                help: include_str!("help/edges.txt"),
                switches: &["--json"],
                options: &[&SAMPLING],
                run: edges_cmd::run,
            },
            Command {
                name: "ask",
                help: include_str!("help/ask.txt"),
                switches: &["--json", "--no-cache"],
                options: &[&SAMPLING],
                run: questions_cmd::run,
            },
            Command {
                name: "fmt",
                help: include_str!("help/fmt.txt"),
                switches: &["--check"],
                options: &[],
                run: fmt_cmd::run,
            },
            Command {
                name: "build",
                help: include_str!("help/build.txt"),
                switches: &["--tests", "--batch", "--json"],
                options: &[&["--app", "--target", "--out"]],
                run: build_cmd::run,
            },
            Command {
                name: "bench",
                help: include_str!("help/bench.txt"),
                switches: &["--json"],
                options: &[&["--target", "--times", "--out", "--seed", "--runs", "--traces", "--steps"]],
                run: bench_cmd::run,
            },
        ],
    ),
    (
        "For a model, an editor, a shell",
        &[
            Command {
                name: "mcp",
                help: include_str!("help/mcp.txt"),
                switches: &["--no-cache"],
                options: &[],
                run: mcp_cmd::run,
            },
            Command {
                name: "lsp",
                help: include_str!("help/lsp.txt"),
                switches: &["--no-cache", "--stdio"],
                options: &[],
                run: lsp_cmd::run,
            },
            Command {
                name: "doctor",
                help: include_str!("help/doctor.txt"),
                switches: &["--json"],
                options: &[],
                run: doctor_cmd::run,
            },
            Command {
                name: "completions",
                help: include_str!("help/completions.txt"),
                switches: &[],
                options: &[],
                run: completions_cmd::run,
            },
        ],
    ),
    (
        "For work on the toolchain itself",
        &[
            Command {
                name: "parse",
                help: include_str!("help/parse.txt"),
                switches: &[],
                options: &[],
                run: parse_cmd::run,
            },
            Command {
                name: "lir",
                help: include_str!("help/lir.txt"),
                switches: &["--eval", "--json", "--digests"],
                options: &[&SAMPLING],
                run: lir_cmd::run,
            },
        ],
    ),
];

/// What other tools call it, and what it is called here.
const ALSO: &[(&str, &str)] = &[
    ("new", "init"),
    ("create", "init"),
    ("check", "test"),
    ("lint", "test"),
    ("verify", "test"),
    ("watch", "test --watch"),
    ("show", "view"),
    ("list", "view"),
    ("ls", "view"),
    ("rename", "edit --rename"),
    ("compare", "diff"),
    ("exec", "run"),
    ("eval", "run"),
    ("try", "run"),
    ("shell", "repl"),
    ("tell", "story"),
    ("format", "fmt"),
    ("compile", "build"),
    ("generate", "build"),
    ("benchmark", "bench"),
    ("time", "bench"),
    ("completion", "completions"),
    ("learn", "explain"),
    ("tutorial", "explain"),
    ("docs", "explain"),
    ("why", "explain"),
    ("env", "doctor"),
    ("info", "doctor"),
];

/// The verb of the language that this toolchain does not have.
const PLANNED: &str = "land";

pub fn all() -> impl Iterator<Item = &'static Command> {
    GROUPS.iter().flat_map(|(_, commands)| *commands)
}

pub fn named(name: &str) -> Result<&'static Command, String> {
    all().find(|c| c.name == name).ok_or_else(|| {
        let said = format!("there is no command `{name}`");
        if name == PLANNED {
            return format!("`{name}` is a verb of the language that this toolchain does not have yet");
        }
        let names: Vec<String> = all().map(|c| c.name.to_string()).collect();
        let also = ALSO.iter().find(|(other, _)| *other == name).map(|(_, ours)| ours.to_string());
        match also.or_else(|| nearest(name, names.iter())) {
            Some(meant) => format!("{said}: did you mean `spec-lang {meant}`?"),
            None => format!("{said}; `spec-lang --help` lists them"),
        }
    })
}

impl Command {
    pub fn does(&self) -> &'static str {
        self.help.lines().next().unwrap_or("")
    }

    pub fn flags(&self) -> impl Iterator<Item = &'static str> {
        self.switches.iter().chain(self.options.iter().copied().flatten()).copied()
    }

    /// The arguments after its name.
    pub fn read<'a>(&self, args: &'a [String]) -> Result<Args<'a>, String> {
        Args::read(args, self.switches, &self.options.concat())
    }
}

/// What `spec-lang --help` says.
pub fn overview() -> String {
    let mut out = "spec-lang: write rules, tests and laws; run them at once; print the software from them\n\n\
                   usage: spec-lang <command> [<project>] [options]\n"
        .to_string();
    for (group, commands) in &GROUPS {
        out += &format!("\n{group}\n");
        for c in *commands {
            out += &format!("  {:<12} {}\n", c.name, c.does());
        }
    }
    out + "\n\
           `spec-lang help <command>` says what one takes, with examples; `spec-lang --version` which one this is.\n\
           A project is a directory, or one .slg file. A command that names none means the nearest directory upward that\n\
           holds a spec-lang.lock, else the current one. A first time: `spec-lang init hello`.\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing a command takes is missing from its help, and nothing is offered that it does not take.
    #[test]
    fn help_names_every_flag_and_no_other() {
        for c in all() {
            let own = c.help.split("\nExamples\n").next().unwrap_or("");
            let words = own.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-'));
            let mut said: Vec<&str> = words.filter(|w| w.len() > 2 && w.starts_with("--")).collect();
            let mut takes: Vec<&str> = c.flags().collect();
            for list in [&mut said, &mut takes] {
                list.sort();
                list.dedup();
            }
            assert_eq!(said, takes, "{}", c.name);
        }
    }

    #[test]
    fn a_help_text_fits_a_terminal_and_begins_with_what_the_command_does() {
        for c in all() {
            assert!(c.does().ends_with('.') && c.does().len() < 100, "{}: {}", c.name, c.does());
            let usage = c.help.lines().nth(2).unwrap_or("");
            assert!(usage.starts_with(&format!("usage: spec-lang {}", c.name)), "{}: {usage}", c.name);
            for line in c.help.lines().chain(overview().lines()) {
                assert!(line.chars().count() <= 120, "{}: {line}", c.name);
            }
        }
    }

    #[test]
    fn a_word_of_another_tool_finds_the_command() {
        let why = |name: &str| named(name).err().unwrap_or_default();
        for (other, ours) in ALSO {
            assert!(named(ours.split(' ').next().unwrap_or("")).is_ok(), "{ours}");
            assert!(why(other).ends_with(&format!("did you mean `spec-lang {ours}`?")), "{}", why(other));
        }
        assert!(why("tset").ends_with("did you mean `spec-lang test`?"), "{}", why("tset"));
        assert!(why("land").contains("does not have yet"));
        assert!(why("frobnicate").ends_with("`spec-lang --help` lists them"));
    }
}
