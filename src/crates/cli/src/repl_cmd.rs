//! `spec-lang repl`: `run`, line after line. Each line is tried behind those before it, from the initial world on, on
//! the program as its files are now: an edit in another window counts at the next line.

use crate::args::Args;
use crate::render::{self, complain, emit};
use crate::run_cmd::{say, show};
use spec_lang_testing::Config;
use spec_lang_verbs::Project;
use spec_lang_verbs::run::{Line, Ran, read, run as look};
use std::io::{BufRead, IsTerminal, stdin};
use std::path::PathBuf;

const HELP: &str = "\
A line is a call as a shell has it, `buy ana`, statements of a test, `buy(Ana); buy(Bob) -> 1`, or a question, `cards`.

  :undo    take the last line back
  :again   try all lines anew, on the program as it is now
  :test    the lines as a test to paste
  :reset   begin at the initial world
  :quit    or the end of the input
";

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let (root, _) = args.project(0)?;
    let mut session = Session { root, module: args.value("--in"), lines: Vec::new() };
    let asks = stdin().is_terminal();
    let prompt = || {
        if asks {
            emit("> ");
        }
    };
    if asks {
        emit("Calls and questions, tried from the initial world on. `:help` has the rest.\n");
    }
    prompt();
    for line in stdin().lock().lines() {
        let line = line.map_err(|e| format!("standard input: {e}"))?;
        if !session.take(line.trim()) || render::nobody_reads() {
            break;
        }
        prompt();
    }
    Ok(0)
}

struct Session<'a> {
    root: PathBuf,
    module: Option<&'a str>,
    lines: Vec<Line>,
}

impl Session<'_> {
    /// Do what a line says, and say whether another may follow.
    fn take(&mut self, line: &str) -> bool {
        match line {
            "" => {}
            ":quit" | ":q" => return false,
            ":help" => emit(HELP),
            ":reset" => self.lines.clear(),
            ":undo" => match self.lines.pop() {
                Some(gone) => emit(&format!("without: {}\n", gone.text)),
                None => emit("there is no line to take back\n"),
            },
            ":again" => {
                self.tried(|_| 0);
            }
            ":test" => {
                if let Some(ran) = self.ran() {
                    let steps: String = ran.did.iter().map(|d| format!("  {}\n", d.step)).collect();
                    emit(&format!("test tried = {{\n{steps}}}\n"));
                }
            }
            _ if line.starts_with(':') => emit(&format!("there is no {line}\n{HELP}")),
            typed => self.add(typed),
        }
        true
    }

    /// Try a line behind the others. One that goes wrong is not kept; a refusal is an answer.
    fn add(&mut self, typed: &str) {
        let Some(project) = self.opened() else { return };
        match read(&project, &[typed], self.module) {
            Err(why) => say(why, false),
            Ok(line) => {
                let new = line.statements;
                self.lines.push(line);
                if !self.tried(|did| did.saturating_sub(new)) {
                    self.lines.pop();
                }
            }
        }
    }

    /// Run all lines and show them from the statement that `from` gives for their number.
    fn tried(&self, from: impl Fn(usize) -> usize) -> bool {
        let count = self.lines.iter().map(|l| l.statements).sum();
        self.ran().is_some_and(|ran| show(&ran, from(count)))
    }

    fn ran(&self) -> Option<Ran> {
        if self.lines.is_empty() {
            emit("there is no line yet\n");
            return None;
        }
        look(&self.opened()?, &self.lines, Config::default()).map_err(|why| say(why, false)).ok()
    }

    fn opened(&self) -> Option<Project> {
        Project::open(&self.root).map_err(|s| complain(&render::diags(s.errors(), s.sources()))).ok()
    }
}
