//! `doctor`: whether this machine has what the printed languages need, and what the project here needs of it.

use crate::Loaded;
use crate::build::Target;
use spec_lang_ir::Program;
use spec_lang_wire::{Json, Object};
use std::borrow::Borrow;
use std::io::Read;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// What a printed project of one language is built and tested with.
struct Kit {
    target: &'static str,
    tools: &'static [Tool],
}

struct Tool {
    name: &'static str,
    /// The least version that builds what is printed and passes its checks, by the first word here that is in what the tool
    /// says of itself. Once a week scripts/weekly/oldest.ts builds printed projects with exactly these.
    least: &'static [(&'static str, &'static [u32])],
    get: &'static str,
}

const KITS: &[Kit] = &[
    Kit { target: "ts", tools: &[Tool { name: "bun", least: &[("", &[1, 4])], get: "https://bun.sh" }] },
    Kit {
        target: "rust",
        tools: &[
            Tool { name: "cargo", least: &[("", &spec_lang_emit_rust::LEAST)], get: "https://rustup.rs" },
            // It links what cargo has built; on Windows rustup asks for the one of Visual Studio.
            #[cfg(unix)]
            Tool { name: "cc", least: &[], get: "gcc or clang, from the packages of your system" },
        ],
    },
    Kit { target: "ruby", tools: &[Tool { name: "ruby", least: &[("", &[4, 0])], get: "https://www.ruby-lang.org" }] },
    Kit {
        target: "cpp",
        tools: &[
            Tool { name: "cmake", least: &[("", &[3, 28])], get: "https://cmake.org/download" },
            Tool {
                name: "c++",
                // Apple counts its own versions.
                least: &[("Apple", &[]), ("clang", &[19]), ("", &[13])],
                get: "g++ 13 or clang 19, from the packages of your system",
            },
            // `build` itself asks for it: without it nothing is printed.
            Tool {
                name: "clang-format",
                least: &[],
                get: "from the packages of your system, or `uv tool install clang-format`",
            },
        ],
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub target: &'static str,
    pub tool: &'static str,
    /// The first line of what it says of itself; `None` when it is not there.
    pub version: Option<String>,
    /// Why it will not do, and where a better one is.
    pub lacks: Option<String>,
    /// It is there, and has not said its version in time.
    pub silent: bool,
}

/// How long a tool may take to say its version. `cargo` of rustup fetches a whole toolchain first where a project names one that
/// is not there, and waits for as long as the network does.
const PATIENCE: Duration = Duration::from_secs(20);

enum Said {
    Version(String),
    Nothing,
    NotInTime,
}

/// Every tool of every language, asked for its version, all at once.
pub fn tools() -> Vec<Found> {
    let all = KITS.iter().flat_map(|kit| kit.tools.iter().map(|tool| (kit.target, tool)));
    thread::scope(|s| {
        let asked: Vec<_> = all
            .map(|(target, tool)| {
                let mut version = Command::new(tool.name);
                version.arg("--version");
                (target, tool, s.spawn(|| said(version, PATIENCE)))
            })
            .collect();
        asked
            .into_iter()
            .map(|(target, tool, said)| found(target, tool, said.join().unwrap_or(Said::Nothing)))
            .collect()
    })
}

fn found(target: &'static str, tool: &Tool, said: Said) -> Found {
    let silent = matches!(said, Said::NotInTime);
    let version = if let Said::Version(version) = said { Some(version) } else { None };
    let lacks = match &version {
        None if silent => {
            Some(format!("`{} --version` said nothing for {} s: try it by hand", tool.name, PATIENCE.as_secs()))
        }
        None => Some(format!("not found: {}", tool.get)),
        Some(said) => {
            let least = tool.least.iter().find(|(word, _)| said.contains(word)).map_or(&[][..], |(_, least)| least);
            number(said).filter(|n| n.as_slice() < least).map(|_| {
                let least = least.iter().map(u32::to_string).collect::<Vec<_>>().join(".");
                format!("{least} or newer is needed: {}", tool.get)
            })
        }
    };
    Found { target, tool: tool.name, version, lacks, silent }
}

/// The first line that a tool says, if it ends well and in time. One that does not is ended.
fn said(mut tool: Command, patience: Duration) -> Said {
    let over = Instant::now() + patience;
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut tool, 0);
    let started = tool.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut running) = started else { return Said::Nothing };
    let Some(mut out) = running.stdout.take() else { return Said::Nothing };
    let (tell, heard) = mpsc::channel();
    thread::spawn(move || {
        let mut text = Vec::new();
        // Nobody listens any more where the time was over.
        let _ = tell.send(out.read_to_end(&mut text).map(|_| text));
    });
    let Ok(text) = heard.recv_timeout(patience) else {
        end(&mut running);
        // Whoever reads hears the end now. What has left the group may still hold it back, and nobody waits for that.
        let _ = heard.recv_timeout(Duration::from_secs(1));
        return Said::NotInTime;
    };
    match (text, ended(&mut running, over)) {
        (_, None) => Said::NotInTime,
        (Ok(text), Some(status)) if status.success() => {
            Said::Version(String::from_utf8_lossy(&text).lines().next().unwrap_or_default().trim().to_string())
        }
        _ => Said::Nothing,
    }
}

/// Ends a tool, and on Unix what it has started too: a script waits for another program. It may have ended by itself just
/// now: then there is nothing to end.
fn end(running: &mut Child) {
    #[cfg(unix)]
    {
        let id = running.id().to_string();
        // Nothing of the standard library ends a group. Each shell knows `kill`, also where no program is called so.
        let _ = Command::new("sh").args(["-c", "kill -s KILL \"$0\" \"-$0\"", &id]).stderr(Stdio::null()).status();
    }
    let _ = running.kill();
    let _ = running.wait();
}

/// How it ended. One that has said all and still runs when the time is over is ended, and that is no answer.
fn ended(running: &mut Child, over: Instant) -> Option<ExitStatus> {
    loop {
        if let Ok(Some(status)) = running.try_wait() {
            return Some(status);
        }
        if Instant::now() >= over {
            end(running);
            return None;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// The first number with a dot in it: `cmake version 3.28.3` is 3, 28, 3.
fn number(said: &str) -> Option<Vec<u32>> {
    let words = said.split(|c: char| !(c.is_ascii_digit() || c == '.'));
    let parts = words.map(|w| w.split('.').map_while(|part| part.parse().ok()).collect::<Vec<u32>>());
    parts.into_iter().find(|parts| parts.len() > 1)
}

/// The apps of a program and the languages they are printed in, by the name a [`Found`] has.
pub fn apps(loaded: &Loaded<impl Borrow<Program>>) -> Vec<(String, &'static str)> {
    let p: &Program = loaded.program.borrow();
    let target = |t: &Option<String>| Some(Target::named(t.as_deref()?).ok()?.first_name().name);
    let named =
        |t: &str| KITS.iter().map(|k| k.target).find(|k| Target::named(k).is_ok_and(|k| k.first_name().name == t));
    p.apps.iter().filter_map(|a| Some((p.qualified(&a.info), named(target(&a.target)?)?))).collect()
}

/// Whether a printed app runs on this system: its store asks for `flock`, `fsync` of a folder and signals that Windows lacks.
pub const APPS_RUN: bool = cfg!(unix);
/// Where they do not, why nothing is compared with them.
pub(crate) const RUN_ELSEWHERE: &str = "what is printed runs on Linux and macOS, not on Windows";

/// What the apps need and is not there: these cannot be built here.
pub fn unmet<'a>(tools: &'a [Found], apps: &'a [(String, &'static str)]) -> impl Iterator<Item = (&'a str, &'a Found)> {
    let lacking = tools.iter().filter(|f| f.lacks.is_some());
    lacking.flat_map(|f| apps.iter().filter(|(_, target)| *target == f.target).map(move |(app, _)| (app.as_str(), f)))
}

pub fn json(tools: &[Found], apps: &[(String, &'static str)]) -> Json {
    let tool = |f: &Found| {
        Object::new()
            .set("target", f.target)
            .set("tool", f.tool)
            .set("ok", f.lacks.is_none())
            .set_opt("version", f.version.as_ref())
            .set_opt("lacks", f.lacks.as_ref())
    };
    let app = |(name, target): &(String, &'static str)| Object::new().set("app", name).set("target", *target);
    Object::new()
        .set("ok", unmet(tools, apps).next().is_none() && (APPS_RUN || apps.is_empty()))
        .set("tools", tools.iter().map(tool).collect::<Json>())
        .set("apps", apps.iter().map(app).collect::<Json>())
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_its_tools_here() {
        let kits: Vec<&str> = KITS.iter().map(|k| Target::named(k.target).unwrap().first_name().name).collect();
        let mut targets: Vec<&str> = Target::all().map(|t| t.name).collect();
        let mut kits = kits;
        targets.sort_unstable();
        kits.sort_unstable();
        assert_eq!(kits, targets);
    }

    #[test]
    fn an_old_one_and_none_are_told_apart() {
        let cmake = &Tool { name: "cmake", least: &[("", &[3, 28])], get: "there" };
        let lacks = |said: Option<&str>| {
            found("cpp", cmake, said.map_or(Said::Nothing, |said| Said::Version(said.to_string()))).lacks
        };
        assert_eq!(lacks(Some("cmake version 3.28.3")), None);
        assert_eq!(lacks(Some("cmake version 4.0")), None);
        assert_eq!(lacks(Some("cmake version 3.9.6")).unwrap(), "3.28 or newer is needed: there");
        assert_eq!(lacks(None).unwrap(), "not found: there");
        let cxx = KITS.iter().flat_map(|k| k.tools).find(|t| t.name == "c++").unwrap();
        let lacks = |said: &str| found("cpp", cxx, Said::Version(said.to_string())).lacks;
        assert_eq!(lacks("c++ (Ubuntu 13.3.0-6ubuntu2~24.04) 13.3.0"), None);
        assert!(lacks("g++ (GCC) 12.4.0").unwrap().starts_with("13 or newer is needed: "));
        assert_eq!(lacks("Ubuntu clang version 19.1.1 (1ubuntu1~24.04.2)"), None);
        assert!(lacks("Ubuntu clang version 18.1.3 (1ubuntu1)").unwrap().starts_with("19 or newer is needed: "));
        assert_eq!(lacks("Apple clang version 15.0.0 (clang-1500.3.9.4)"), None);
        assert_eq!(number("Homebrew clang-format version 22.1.8"), Some(vec![22, 1, 8]));
        assert_eq!(number("ruby 4.0.1 (2026-01-13 revision 2) +PRISM"), Some(vec![4, 0, 1]));
        assert_eq!(number("a tool"), None);
    }

    #[cfg(unix)]
    #[test]
    fn one_that_never_answers_is_ended_and_told() {
        let begun = Instant::now();
        // One that has closed what it says and goes on is no better than one that says nothing.
        let mut closed = Command::new("sh");
        closed.args(["-c", "echo 1.2.3; exec sleep 600 >&-"]);
        assert!(matches!(said(closed, Duration::from_millis(500)), Said::NotInTime));
        let mut never = Command::new("sleep");
        never.arg("600");
        let said = said(never, Duration::from_millis(50));
        assert!(matches!(said, Said::NotInTime) && begun.elapsed() < Duration::from_secs(60));
        let cargo = &Tool { name: "cargo", least: &[], get: "there" };
        let found = found("rust", cargo, said);
        assert!(found.silent && found.version.is_none());
        assert_eq!(found.lacks.unwrap(), "`cargo --version` said nothing for 20 s: try it by hand");
    }

    /// A tool may be a script that starts another one and waits for it.
    #[cfg(unix)]
    #[test]
    fn what_it_has_started_ends_with_it() {
        let dir = spec_lang_wire::Scratch::new("doctor").unwrap();
        let beats = dir.join("beats");
        let count = || std::fs::read(&beats).map_or(0, |all| all.len());
        let mut wrapper = Command::new("sh");
        // It ends by itself after ten seconds, whatever becomes of it here.
        let inner = "i=0; while [ $i -lt 200 ]; do i=$((i + 1)); printf x >> \"$0\"; sleep 0.05; done";
        wrapper.args(["-c", "sh -c \"$1\" \"$0\"; echo 1.2.3"]).arg(&beats).arg(inner);
        assert!(matches!(said(wrapper, Duration::from_millis(500)), Said::NotInTime));
        let then = count();
        thread::sleep(Duration::from_millis(400));
        assert!(then > 0 && count() == then, "{then} beats, and then {}", count());
    }
}
