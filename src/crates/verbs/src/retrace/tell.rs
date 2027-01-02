//! What came of the calls of a log, as text and as JSON.

use super::{Broken, Differs, Gap, Retraced};
use crate::Loaded;
use crate::edit::Request;
use crate::pin::written;
use crate::reply::{Diagnostics, Reply};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};

/// How a log is to be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The app did what the program says, in every call.
    Agrees,
    /// A reply differs, or a law is broken.
    Wrong,
    /// Nothing was found wrong, and some calls were not made again.
    Partly,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Agrees => "agrees",
            Verdict::Wrong => "wrong",
            Verdict::Partly => "partly",
        }
    }
}

/// `1 call`, `3 calls`.
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

impl Differs {
    fn text(&self) -> String {
        let mut out = format!("line {}: {}\n  app    {}\n  here   {}\n", self.line, self.call, self.app, self.program);
        out.extend(self.test.iter().map(|test| format!("  test   {}", written(test, 9))));
        out
    }

    fn json(&self) -> Object {
        let json = Object::new().set("line", self.line).set("call", &self.call);
        let json = json.set("app", &self.app).set("program", &self.program);
        json.set_opt("test", self.test.as_ref().map(Request::json))
    }
}

impl Broken {
    fn json(&self) -> Object {
        Object::new().set("law", &self.law).set("line", self.line).set("call", self.call.as_ref())
    }

    fn text(&self, loaded: &Loaded<Checked>) -> String {
        let of = match &self.call {
            Some(call) => format!("after {call}"),
            None => "in the store".into(),
        };
        let mut out = format!("line {}: {of} the law {} is false\n", self.line, self.law);
        let sources = &loaded.program.prog.sources;
        out.extend(self.diag.iter().flat_map(|d| {
            d.human(sources).lines().map(|l| format!("  {l}").trim_end().to_string() + "\n").collect::<Vec<_>>()
        }));
        out
    }
}

impl Gap {
    fn json(&self) -> Object {
        Object::new().set("line", self.line).set("why", &self.why).set("calls", self.calls)
    }
}

impl Retraced {
    pub fn verdict(&self) -> Verdict {
        if !self.differs.is_empty() || !self.broken.is_empty() {
            Verdict::Wrong
        } else if self.made < self.calls || self.ran_out {
            Verdict::Partly
        } else {
            Verdict::Agrees
        }
    }

    /// What was looked at, in a line.
    fn says(&self) -> String {
        let made = match self.made == self.calls {
            true => format!("{} made again", count(self.calls, "call")),
            false => format!("{} of {} made again", self.made, count(self.calls, "call")),
        };
        if self.made == 0 && self.calls > 0 {
            return format!("{made}: nothing was compared");
        }
        let differs = match self.differs.len() {
            0 => "every reply is the program's".into(),
            1 => "1 reply is not the program's".into(),
            n => format!("{n} replies are not the program's"),
        };
        let laws = match (self.laws, self.broken.len()) {
            (0, 0) => "no law speaks of calls".into(),
            (of, 0) => format!("{} held", count(of, "law")),
            (_, n) => format!("{} broken", count(n, "law")),
        };
        format!("{made}: {differs}, {laws}")
    }

    pub fn text(&self, loaded: &Loaded<Checked>) -> String {
        let mut parts: Vec<String> = self.differs.iter().map(Differs::text).collect();
        parts.extend(self.broken.iter().map(|b| b.text(loaded)));
        let mut notes: Vec<String> = self
            .gaps
            .iter()
            .map(|gap| {
                let not = if gap.calls == 0 {
                    String::new()
                } else {
                    format!("; {} not made again", count(gap.calls, "call"))
                };
                format!("line {}: {}{not}", gap.line, gap.why)
            })
            .collect();
        notes.extend(self.cut.then(|| "the last line has no end, and was left out".into()));
        notes.extend(self.ran_out.then(|| "the laws were not asked of all the calls: it took too long".into()));
        if !notes.is_empty() {
            parts.push(notes.iter().map(|n| format!("{n}\n")).collect());
        }
        parts.push(self.says() + "\n");
        parts.join("\n")
    }

    pub fn reply(&self, loaded: &Loaded<Checked>) -> Reply {
        let result = Object::new()
            .set("verdict", self.verdict().as_str())
            .set("calls", self.calls)
            .set("made", self.made)
            .set("differs", self.differs.iter().map(Differs::json).collect::<Json>())
            .set("laws", Object::new().set("asked", self.laws).set("unasked", self.unasked))
            .set("broken", self.broken.iter().map(Broken::json).collect::<Json>())
            .set("gaps", self.gaps.iter().map(Gap::json).collect::<Json>())
            .set("cut", self.cut)
            .set("ranOut", self.ran_out);
        let said: Vec<_> = self.broken.iter().filter_map(|b| b.diag.clone()).collect();
        let diagnostics = Diagnostics::of(&said, &loaded.program.prog.sources);
        Reply::about(loaded, "retrace", self.verdict() == Verdict::Agrees, result, diagnostics)
    }
}
