//! `spec-lang completions`: the commands, their flags and the words these take, as a shell reads them. Everything is of
//! the table in `commands`; where any text may stand, the shell offers files.

use crate::args::Args;
use crate::commands::{Command, all, values};
use crate::render::emit;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let text = match args.words.as_slice() {
        ["bash"] => bash(),
        ["zsh"] => zsh(),
        ["fish"] => fish(),
        [] => return Err("which shell? bash, zsh or fish".into()),
        [other, ..] => return Err(format!("no completions for {other:?}: one of bash, zsh, fish")),
    };
    emit(&text);
    Ok(0)
}

fn names() -> String {
    all().map(|c| c.name).chain(["help"]).collect::<Vec<_>>().join(" ")
}

fn flags(c: &Command) -> String {
    c.offered().chain(["--help"]).collect::<Vec<_>>().join(" ")
}

/// Each flag that takes one of a few words, once, with these words.
fn chosen() -> Vec<(&'static str, String)> {
    let mut out: Vec<(&str, String)> = Vec::new();
    for flag in all().flat_map(Command::offered) {
        if let Some(words) = values(flag).filter(|_| !out.iter().any(|(f, _)| *f == flag)) {
            out.push((flag, words.join(" ")));
        }
    }
    out
}

fn bash() -> String {
    let cases: String = all().map(|c| format!("    {}) words=\"{}\" ;;\n", c.name, flags(c))).collect();
    let chosen: String = chosen().iter().map(|(flag, words)| format!("    {flag}) words=\"{words}\" ;;\n")).collect();
    format!(
        "_spec_lang() {{\n  local cur=${{COMP_WORDS[COMP_CWORD]}} prev= words=\n  if [[ $COMP_CWORD == 1 || \
         ${{COMP_WORDS[1]}} == help ]]; then\n    COMPREPLY=($(compgen -W \"{}\" -- \"$cur\"))\n    return\n  fi\n  \
         prev=${{COMP_WORDS[COMP_CWORD-1]}}\n  case $prev in\n{chosen}  esac\n  if [[ -n $words ]]; then\n    \
         COMPREPLY=($(compgen -W \"$words\" -- \"$cur\"))\n    return\n  fi\n  case ${{COMP_WORDS[1]}} in\n{cases}  \
         esac\n  if [[ $cur == -* ]]; then\n    COMPREPLY=($(compgen -W \"$words\" -- \"$cur\"))\n  fi\n}}\ncomplete \
         -o default -F _spec_lang spec-lang\n",
        names()
    )
}

fn zsh() -> String {
    let quoted = |text: &str| text.replace('\'', "'\\''");
    let commands: String =
        all().map(|c| format!("    '{}:{}'\n", c.name, quoted(&c.does().replace(':', "\\:")))).collect();
    let cases: String = all().map(|c| format!("    {}) compadd -- {} ;;\n", c.name, flags(c))).collect();
    let chosen: String =
        chosen().iter().map(|(flag, words)| format!("    {flag}) compadd -- {words}; return ;;\n")).collect();
    format!(
        "#compdef spec-lang\n_spec_lang() {{\n  local -a commands=(\n{commands}  )\n  if (( CURRENT == 2 )) || [[ \
         $words[2] == help ]]; then\n    _describe command commands\n    return\n  fi\n  case $words[CURRENT-1] \
         in\n{chosen}  esac\n  if [[ $words[CURRENT] != -* ]]; then\n    _files\n    return\n  fi\n  case $words[2] \
         in\n{cases}  esac\n}}\ncompdef _spec_lang spec-lang\n"
    )
}

fn fish() -> String {
    let quoted = |text: &str| text.replace('\\', "\\\\").replace('\'', "\\'");
    let mut out = String::new();
    for c in all() {
        out +=
            &format!("complete -c spec-lang -n '__fish_use_subcommand' -f -a {} -d '{}'\n", c.name, quoted(c.does()));
        for flag in c.offered() {
            let takes = match values(flag) {
                Some(words) => format!(" -x -a '{}'", words.join(" ")),
                None if c.switches.contains(&flag) => String::new(),
                None => " -r".into(),
            };
            out += &format!(
                "complete -c spec-lang -n '__fish_seen_subcommand_from {}' -l {}{takes}\n",
                c.name,
                flag.trim_start_matches('-')
            );
        }
    }
    out
}
