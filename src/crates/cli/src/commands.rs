//! The commands, one row each: what `spec-lang` runs, what its help says, what a shell completes.

use crate::args::{Args, SAMPLING, Wrong};
use crate::{
    bench_cmd, build_cmd, completions_cmd, diff_cmd, doctor_cmd, edges_cmd, edit_cmd, explain_cmd, fill_cmd, fmt_cmd,
    init_cmd, land_cmd, laws_cmd, lir_cmd, lsp_cmd, mcp_cmd, parse_cmd, prove_cmd, questions_cmd, repl_cmd,
    retrace_cmd, run_cmd, story_cmd, test_cmd, view_cmd,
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
pub static GROUPS: [(&str, &[Command]); 6] = [
    (
        "Write it",
        &[
            Command {
                name: "init",
                help: include_str!("help/init.txt"),
                switches: &[],
                options: &[&["--app", "--target", "--ci"]],
                run: init_cmd::run,
            },
            Command {
                name: "test",
                help: include_str!("help/test.txt"),
                switches: &[
                    "--json",
                    "--stream",
                    "--digests",
                    "--no-cache",
                    "--no-mends",
                    "--fail-fast",
                    "--watch",
                    "--mutate",
                    "--coverage",
                ],
                options: &[&SAMPLING, &["--deny", "--since", "--seeds", "--on", "--find", "--in", "--replay"]],
                run: test_cmd::run,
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
                name: "edit",
                help: include_str!("help/edit.txt"),
                switches: &["--json", "--dry-run", "--no-cache"],
                options: &[&SAMPLING, &edit_cmd::DO, &edit_cmd::HOW],
                run: edit_cmd::run,
            },
            Command {
                name: "fill",
                help: include_str!("help/fill.txt"),
                switches: &["--json", "--no-cache"],
                options: &[&SAMPLING, &["--write", "--budget"]],
                run: fill_cmd::run,
            },
            Command {
                name: "fmt",
                help: include_str!("help/fmt.txt"),
                switches: &["--check"],
                options: &[],
                run: fmt_cmd::run,
            },
        ],
    ),
    (
        "Read it",
        &[
            Command {
                name: "view",
                help: include_str!("help/view.txt"),
                switches: &["--json"],
                options: &[&["--as", "--kind", "--format"]],
                run: view_cmd::run,
            },
            Command {
                name: "explain",
                help: include_str!("help/explain.txt"),
                switches: &["--write", "--json"],
                options: &[],
                run: explain_cmd::run,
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
        ],
    ),
    (
        "Before it goes in",
        &[
            Command {
                name: "diff",
                help: include_str!("help/diff.txt"),
                switches: &["--json", "--markdown", "--story", "--no-cache"],
                options: &[&SAMPLING, &["--only"]],
                run: diff_cmd::run,
            },
            Command {
                name: "land",
                help: include_str!("help/land.txt"),
                switches: &["--json", "--markdown"],
                options: &[&SAMPLING],
                run: land_cmd::run,
            },
            Command {
                name: "ask",
                help: include_str!("help/ask.txt"),
                switches: &["--json", "--no-cache"],
                options: &[&SAMPLING],
                run: questions_cmd::run,
            },
            Command {
                name: "laws",
                help: include_str!("help/laws.txt"),
                switches: &["--json", "--no-cache"],
                options: &[&SAMPLING, &["--write", "--why"]],
                run: laws_cmd::run,
            },
            Command {
                name: "retrace",
                help: include_str!("help/retrace.txt"),
                switches: &["--json"],
                options: &[&["--seed"]],
                run: retrace_cmd::run,
            },
            Command {
                name: "prove",
                help: include_str!("help/prove.txt"),
                switches: &["--json", "--check", "--all", "--self-check"],
                options: &[&["--budget", "--runs", "--seed", "--jobs"]],
                run: prove_cmd::run,
            },
        ],
    ),
    (
        "Print it",
        &[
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
            Command {
                name: "doctor",
                help: include_str!("help/doctor.txt"),
                switches: &["--json"],
                options: &[],
                run: doctor_cmd::run,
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

/// What stands above the flags of [`OWN`] in the help of their command.
#[cfg(test)]
const OWN_HEAD: &str = "\nFor the toolchain's own tests: no shell completes these, and they may go in any version\n";

/// Switches for the toolchain's own tests, each with its command. No version promises them (docs/STABILITY.md).
const OWN: [(&str, &str); 3] = [("test", "--digests"), ("prove", "--self-check"), ("build", "--batch")];

/// The words a flag takes, where they are few.
const VALUES: [(&str, &[&str]); 6] = [
    ("--as", &["pseudo", "diagram"]),
    ("--deny", &["warnings"]),
    ("--format", &["markdown", "mermaid", "plantuml", "json"]),
    ("--kind", &["class", "state", "sequence", "modules", "effects", "calls", "impact"]),
    ("--on", &["rust", "ts", "ruby", "cpp"]),
    ("--target", &["rust", "ts", "ruby", "cpp"]),
];

/// The words that `flag` takes; `None` for one that takes any text, or none.
pub fn values(flag: &str) -> Option<&'static [&'static str]> {
    VALUES.iter().find(|(f, _)| *f == flag).map(|(_, words)| *words)
}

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
    ("merge", "land"),
    ("gate", "land"),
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

pub fn all() -> impl Iterator<Item = &'static Command> {
    GROUPS.iter().flat_map(|(_, commands)| *commands)
}

pub fn named(name: &str) -> Result<&'static Command, String> {
    all().find(|c| c.name == name).ok_or_else(|| {
        let said = format!("there is no command `{name}`");
        if name.starts_with('-') {
            return format!("{said}: what a command takes stands behind it, `spec-lang test {name}`");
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

    /// The flags that a shell offers.
    pub fn offered(&self) -> impl Iterator<Item = &'static str> {
        self.flags().filter(|flag| !OWN.contains(&(self.name, flag)))
    }

    /// The arguments after its name.
    pub fn read<'a>(&self, args: &'a [String]) -> Result<Args<'a>, String> {
        Args::read(args, self.switches, &self.options.concat()).map_err(|Wrong { why, unknown }| {
            let flag = unknown.map(|flag| flag.split('=').next().unwrap_or_default());
            let others = all().filter(|c| flag.is_some_and(|flag| c.flags().any(|f| f == flag)));
            let others: Vec<String> = others.map(|c| format!("`{}`", c.name)).collect();
            if others.is_empty() || others.len() > 3 {
                why
            } else {
                format!("{why}; it is one of {}", others.join(", "))
            }
        })
    }
}

/// What `spec-lang --help` says: how to begin, and what there is, on one screen.
pub fn overview() -> String {
    let mut out = "\
spec-lang: say what must hold, see at once what breaks it, print the software from it

  spec-lang init hello      a small program, with a test and a law
  spec-lang test --watch    run them again at every save, what is wrong first (in `hello/`)
  spec-lang explain 1       the language, in ten short lessons

usage: spec-lang <command> [<project>] [options]
"
    .to_string();
    let (own, groups) = GROUPS.split_last().map_or((&[][..], &[][..]), |((_, own), groups)| (*own, groups));
    for (group, commands) in groups {
        out += &format!("\n{group}\n");
        for c in *commands {
            out += &format!("  {:<12} {}\n", c.name, c.does());
        }
    }
    let own: Vec<&str> = own.iter().map(|c| c.name).collect();
    out + &format!(
        "\n\
         `spec-lang help <command>` says what one takes, with examples. A project is a directory, or one .slg file; without\n\
         one it is the nearest directory upward with a spec-lang.lock, else the current one. For work on the toolchain\n\
         itself: {}.\n",
        own.join(", ")
    )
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

    /// Whoever reads a help text sees which flags are not for them, and what is marked there is marked here.
    #[test]
    fn the_flags_for_our_own_tests_stand_under_a_heading() {
        let mut said = Vec::new();
        for c in all() {
            let Some((_, below)) = c.help.split_once(OWN_HEAD) else { continue };
            let rows = below.lines().take_while(|line| !line.is_empty());
            said.extend(rows.filter_map(|row| Some((c.name, row.strip_prefix("  --")?.split(' ').next()?))));
        }
        let marked = OWN.map(|(command, flag)| (command, flag.trim_start_matches('-')));
        assert_eq!(said, marked);
        for (command, flag) in OWN {
            assert!(named(command).is_ok_and(|c| c.flags().any(|f| f == flag)), "{command} {flag}");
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
    fn the_overview_fits_a_screen() {
        let lines = overview().lines().count();
        assert!(lines <= 45, "{lines} lines");
    }

    /// A shell offers what the help of each command says, and the command takes.
    #[test]
    fn the_words_of_a_flag_are_in_the_help() {
        for (c, flag) in all().flat_map(|c| c.flags().map(move |flag| (c, flag))) {
            for word in values(flag).unwrap_or_default() {
                assert!(c.help.contains(word), "{} {flag} {word}", c.name);
            }
        }
        for target in values("--target").unwrap_or_default() {
            assert!(spec_lang_verbs::build::Target::named(target).is_ok(), "{target}");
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
        assert!(why("frobnicate").ends_with("`spec-lang --help` lists them"));
    }
}
