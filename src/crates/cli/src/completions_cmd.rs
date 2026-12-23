//! `spec-lang completions`: the commands and their flags as a shell reads them. What a flag takes is left to the
//! shell, which offers files.

use crate::args::Args;
use crate::commands::{Command, all};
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
    c.flags().chain(["--help"]).collect::<Vec<_>>().join(" ")
}

fn bash() -> String {
    let cases: String = all().map(|c| format!("    {}) words=\"{}\" ;;\n", c.name, flags(c))).collect();
    format!(
        "_spec_lang() {{\n  local cur=${{COMP_WORDS[COMP_CWORD]}} words=\n  if [[ $COMP_CWORD == 1 || ${{COMP_WORDS[1]}} == \
         help ]]; then\n    COMPREPLY=($(compgen -W \"{}\" -- \"$cur\"))\n    return\n  fi\n  case ${{COMP_WORDS[1]}} \
         in\n{cases}  esac\n  if [[ $cur == -* ]]; then\n    COMPREPLY=($(compgen -W \"$words\" -- \"$cur\"))\n  \
         fi\n}}\ncomplete -o default -F _spec_lang spec-lang\n",
        names()
    )
}

fn zsh() -> String {
    let quoted = |text: &str| text.replace('\'', "'\\''");
    let commands: String =
        all().map(|c| format!("    '{}:{}'\n", c.name, quoted(&c.does().replace(':', "\\:")))).collect();
    let cases: String = all().map(|c| format!("    {}) compadd -- {} ;;\n", c.name, flags(c))).collect();
    format!(
        "#compdef spec-lang\n_spec_lang() {{\n  local -a commands=(\n{commands}  )\n  if (( CURRENT == 2 )) || [[ \
         $words[2] == help ]]; then\n    _describe command commands\n    return\n  fi\n  if [[ $words[CURRENT] != -* \
         ]]; then\n    _files\n    return\n  fi\n  case $words[2] in\n{cases}  esac\n}}\ncompdef _spec_lang spec-lang\n"
    )
}

fn fish() -> String {
    let quoted = |text: &str| text.replace('\\', "\\\\").replace('\'', "\\'");
    let mut out = String::new();
    for c in all() {
        out +=
            &format!("complete -c spec-lang -n '__fish_use_subcommand' -f -a {} -d '{}'\n", c.name, quoted(c.does()));
        let takes_a_value = |f: &&str| !c.switches.contains(f);
        for flag in c.flags() {
            let value = if takes_a_value(&flag) { " -r" } else { "" };
            out += &format!(
                "complete -c spec-lang -n '__fish_seen_subcommand_from {}' -l {}{value}\n",
                c.name,
                flag.trim_start_matches('-')
            );
        }
    }
    out
}
