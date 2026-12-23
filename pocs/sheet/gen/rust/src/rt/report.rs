//! `bin/test`: runs the checks and prints one JSON line for each.

use super::budget::with_stack;
use super::program::Program;
use super::runner::{Config, Shard, Verdict, run};
use std::io::Write;
use std::process::ExitCode;

const HIDDEN: &str = "not said, for the program has values with a label: `spec-lang test` says it without them";
const USAGE: &str = "usage: test [--shard I/N] [--seed N] [--runs N] [--traces N] [--steps N] [--prefix N]";

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `{"check": .., "status": .., ..}`. With `hides` a failure does not say what it saw: a value in it may have a label.
fn line(name: &str, verdict: &Verdict, hides: bool) -> String {
    let (status, rest) = match verdict {
        Verdict::Pass { digest } => ("pass", format!("\"digest\": \"{digest:016x}\"")),
        Verdict::Fail(n) => {
            let message = if hides { HIDDEN } else { &n.message };
            ("fail", format!("\"code\": {}, \"message\": {}", quoted(n.code), quoted(message)))
        }
        Verdict::Blocked(n) => {
            ("blocked", format!("\"code\": {}, \"message\": {}", quoted(n.code), quoted(&n.message)))
        }
    };
    format!("{{\"check\": {}, \"status\": \"{status}\", {rest}}}\n", quoted(name))
}

fn shard(text: &str) -> Option<Shard> {
    let (index, of) = text.split_once('/')?;
    let shard = Shard { index: index.parse().ok()?, of: of.parse().ok()? };
    (shard.index < shard.of).then_some(shard)
}

fn options(args: &[String]) -> Option<(Config, Shard)> {
    let (mut cfg, mut part) = (Config::default(), Shard::ALL);
    for pair in args.chunks(2) {
        let [flag, value] = pair else { return None };
        match flag.as_str() {
            "--shard" => part = shard(value)?,
            "--seed" => cfg.seed = value.parse().ok()?,
            "--runs" => cfg.runs = value.parse().ok()?,
            "--traces" => cfg.traces = value.parse().ok()?,
            "--steps" => cfg.steps = value.parse().ok()?,
            "--prefix" => cfg.prefix = value.parse().ok()?,
            _ => return None,
        }
    }
    Some((cfg, part))
}

/// Exit 1 when a check fails or a blocked check is not blocked by a foreign body, 2 on usage.
pub fn main<P: Program>(hides: bool) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((cfg, part)) = options(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let green = with_stack(|| {
        let mut green = true;
        run::<P>(cfg, part, |name, verdict| {
            green &= verdict.is_green();
            // A reader that has gone away has seen all it wanted.
            green &= std::io::stdout().write_all(line(name, &verdict, hides).as_bytes()).is_ok();
        });
        green
    });
    if green { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> Option<(u64, Shard)> {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        options(&args).map(|(cfg, part)| (cfg.seed, part))
    }

    #[test]
    fn a_shard_is_a_place_among_its_equals() {
        assert_eq!(parsed(""), Some((0, Shard::ALL)));
        assert_eq!(parsed("--shard 2/3 --seed 7"), Some((7, Shard { index: 2, of: 3 })));
        for bad in ["--shard 3/3", "--shard 0/0", "--shard -1/2", "--shard 1", "--shard", "--seed x", "--jobs 1"] {
            assert_eq!(parsed(bad), None, "{bad}");
        }
        let third = Shard { index: 1, of: 3 };
        assert_eq!((0..8).filter(|k| third.has(*k)).collect::<Vec<_>>(), [1, 4, 7]);
    }

    #[test]
    fn a_line_is_json() {
        let n = super::super::runner::Note { code: "F-TEST", message: "gave \"a\\b\"\n".into() };
        assert_eq!(
            line("m.t case[0]", &Verdict::Fail(n.clone()), false),
            "{\"check\": \"m.t case[0]\", \"status\": \"fail\", \"code\": \"F-TEST\", \"message\": \"gave \\\"a\\\\b\\\"\\u000a\"}\n"
        );
        assert_eq!(
            line("m.t", &Verdict::Pass { digest: 0xab }, true),
            "{\"check\": \"m.t\", \"status\": \"pass\", \"digest\": \"00000000000000ab\"}\n"
        );
        let hidden = line("m.t", &Verdict::Fail(n), true);
        assert!(hidden.contains("\"code\": \"F-TEST\"") && !hidden.contains("gave"), "{hidden}");
    }
}
