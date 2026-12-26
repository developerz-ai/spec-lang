//! Reading what follows a command: words, flags and their values, the same way for every command.

use spec_lang_ir::nearest as nearest_word;
use spec_lang_testing::Config;
use spec_lang_verbs::Project;
use std::path::{Path, PathBuf};

/// The flags that say how much a run samples.
pub const SAMPLING: [&str; 5] = ["--seed", "--runs", "--traces", "--steps", "--jobs"];

#[derive(Clone, Debug, Default)]
pub struct Args<'a> {
    pub words: Vec<&'a str>,
    flags: Vec<(&'a str, &'a str)>,
}

/// A command line that cannot be read.
#[derive(Debug, PartialEq, Eq)]
pub struct Wrong<'a> {
    pub why: String,
    /// The flag that the command does not have.
    pub unknown: Option<&'a str>,
}

impl<'a> Args<'a> {
    /// `switches` are the flags that stand alone, `options` those a value follows, behind a space or a `=`. Any other
    /// flag is an error. A `-` alone is a word, and a number below zero is.
    pub fn read(args: &'a [String], switches: &[&str], options: &[&str]) -> Result<Args<'a>, Wrong<'a>> {
        let mut read = Args::default();
        let mut rest = args.iter().map(String::as_str);
        while let Some(arg) = rest.next() {
            let is_flag = arg.strip_prefix('-').is_some_and(|flag| flag.starts_with(|c: char| !c.is_ascii_digit()));
            if !is_flag {
                read.words.push(arg);
            } else if switches.contains(&arg) {
                read.flags.push((arg, ""));
            } else if options.contains(&arg) {
                let value = rest.next().filter(|v| !v.starts_with("--"));
                let missing = || Wrong { why: format!("{arg} needs a value"), unknown: None };
                read.flags.push((arg, value.ok_or_else(missing)?));
            } else if let Some((flag, value)) = arg.split_once('=').filter(|(flag, _)| options.contains(flag)) {
                read.flags.push((flag, value));
            } else {
                let takes: Vec<String> = switches.iter().chain(options).map(|f| f.to_string()).collect();
                let near = nearest_word(arg, takes.iter()).map(|f| format!(": did you mean {f}?"));
                let why = format!("unknown flag {arg}{}", near.unwrap_or_default());
                return Err(Wrong { why, unknown: Some(arg) });
            }
        }
        Ok(read)
    }

    /// Take the word out, and say whether it was there.
    pub fn take(&mut self, word: &str) -> bool {
        let before = self.words.len();
        self.words.retain(|w| *w != word);
        self.words.len() < before
    }

    pub fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|(f, _)| *f == flag)
    }

    /// Every value of a flag that may come several times.
    pub fn values(&self, flag: &str) -> Vec<&'a str> {
        self.flags.iter().filter(|(f, _)| *f == flag).map(|(_, v)| *v).collect()
    }

    /// The value of a flag; the last one counts.
    pub fn value(&self, flag: &str) -> Option<&'a str> {
        self.values(flag).pop()
    }

    /// How much a law or a property is tried. None at all would pass whatever it says.
    pub fn tries(&self, flag: &str, default: u32) -> Result<u32, String> {
        match self.number(flag, default)? {
            0 => Err(format!("{flag}: at least 1, or nothing is tried")),
            n => Ok(n),
        }
    }

    /// The number behind a flag.
    pub fn number<N: TryFrom<u64>>(&self, flag: &str, default: N) -> Result<N, String> {
        let Some(text) = self.value(flag) else { return Ok(default) };
        let n: u64 = text.parse().map_err(|_| format!("{flag}: not a number: {text}"))?;
        N::try_from(n).map_err(|_| format!("{flag}: too large: {text}"))
    }

    /// How much a run samples: the values of [`SAMPLING`], and the switch `--digests`.
    pub fn config(&self) -> Result<Config, String> {
        let digests = self.has("--digests");
        if digests && !self.has("--json") {
            return Err("--digests needs --json: no other output has them".into());
        }
        let d = Config::default();
        Ok(Config {
            seed: self.number("--seed", d.seed)?,
            runs: self.tries("--runs", d.runs)?,
            traces: self.tries("--traces", d.traces)?,
            steps: self.number("--steps", d.steps)?,
            prefix: d.prefix,
            reached_only: d.reached_only,
            verdict_only: d.verdict_only,
            jobs: self.number("--jobs", d.jobs)?.max(1),
            closures_after: d.closures_after,
            kept: d.kept,
            digests,
        })
    }

    /// The project of a command that names none, as a path from here: [`Project::nearest`].
    pub fn nearest(&self) -> Result<PathBuf, String> {
        let here = std::env::current_dir().map_err(|e| format!("the current directory: {e}"))?;
        let up = here.strip_prefix(Project::nearest(&here)).map_or(0, |below| below.components().count());
        Ok(if up == 0 { PathBuf::from(".") } else { std::iter::repeat_n("..", up).collect() })
    }

    /// The project, and the words after it, of a command that takes any number.
    pub fn project_and_names(&self) -> Result<(PathBuf, &[&'a str]), String> {
        self.project(usize::MAX)
    }

    /// The project, and the words after it, of a command that takes up to `others` more. The first word is the
    /// project when it says so, as a directory, a path or a `.slg` file, and when there is one word too many without
    /// it. A command that names no project means [`Project::nearest`].
    pub fn project(&self, others: usize) -> Result<(PathBuf, &[&'a str]), String> {
        let is_project =
            |word: &str| word.contains(std::path::is_separator) || word.ends_with(".slg") || Path::new(word).is_dir();
        let (project, rest) = match self.words.split_first() {
            Some((first, rest)) if self.words.len() > others || is_project(first) => (PathBuf::from(first), rest),
            _ => (self.nearest()?, self.words.as_slice()),
        };
        match rest.get(others) {
            Some(extra) => Err(format!("unexpected argument {extra:?}")),
            None => Ok((project, rest)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn the_first_word_is_the_project_when_it_says_so_or_must_be() {
        let project = |line: &str, others: usize| {
            let line = words(line);
            let args = Args::read(&line, &[], &[]).unwrap();
            args.project(others).map(|(p, rest)| (p.display().to_string(), rest.join(" ")))
        };
        let is = |p: &str, rest: &str| Ok((p.to_string(), rest.to_string()));
        assert_eq!(project("src board.done", 1), is("src", "board.done"));
        assert_eq!(project("board.done", 1), is(".", "board.done"));
        assert_eq!(project("src", 1), is("src", ""), "a directory of this crate");
        assert_eq!(project("no/such", 1), is("no/such", ""));
        assert_eq!(project("gone.slg", 1), is("gone.slg", ""));
        assert_eq!(project("gone", 0), is("gone", ""));
        assert_eq!(project("", 0), is(".", ""));
        assert_eq!(project("a b", 0), Err("unexpected argument \"b\"".into()));
        assert_eq!(project("src b c", 1), Err("unexpected argument \"c\"".into()));
    }

    #[test]
    fn a_flag_is_no_value() {
        let line = words("--out --json");
        assert_eq!(Args::read(&line, &["--json"], &["--out"]).unwrap_err().why, "--out needs a value");
    }

    #[test]
    fn a_value_behind_an_equals_sign() {
        let line = words("--out=a=b --json --out= x");
        let args = Args::read(&line, &["--json"], &["--out"]).unwrap();
        assert_eq!((args.values("--out"), args.words.as_slice()), (vec!["a=b", ""], &["x"][..]));
        let line = words("--json=1");
        let wrong = Args::read(&line, &["--json"], &["--out"]).unwrap_err();
        assert_eq!(wrong.why, "unknown flag --json=1: did you mean --json?");
    }

    #[test]
    fn what_is_never_tried_is_no_pass() {
        let config = |line: &str| Args::read(&words(line), &[], &SAMPLING).unwrap().config();
        assert!(config("--runs 0").unwrap_err().contains("at least 1"));
        assert!(config("--traces 0").unwrap_err().contains("at least 1"));
        assert_eq!(config("--steps 0").unwrap().steps, 0, "a law of the start worlds alone");
    }

    #[test]
    fn digests_are_asked_for_with_json_or_not_at_all() {
        let config = |line: &str| Args::read(&words(line), &["--json", "--digests"], &SAMPLING).unwrap().config();
        assert!(!config("--json").unwrap().digests);
        assert!(config("--digests --json").unwrap().digests);
        assert!(config("--digests").unwrap_err().contains("--json"));
    }
}
