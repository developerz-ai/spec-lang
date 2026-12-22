//! One writer for both renderings: text for people, JSON lines for agents.

use spec_lang_diag::Diag;
use spec_lang_syntax::SourceMap;
use spec_lang_testing::{CheckResult, Report, Status};
use spec_lang_wire::Object;
use std::io::Write;

pub struct Out {
    json: bool,
}

impl Out {
    pub fn new(json: bool) -> Self {
        Out { json }
    }

    /// A stage's verdict: `check   ok   ...`.
    pub fn stage(&mut self, stage: &str, status: &str, detail: &str) {
        if self.json {
            let j = Object::new().set("stage", stage).set("status", status).set("detail", detail);
            emit(&format!("{j}\n"));
        } else {
            emit(&format!("{stage:<7} {status:<8} {detail}\n"));
        }
    }

    pub fn diags(&mut self, stage: &str, diags: &[Diag], map: &SourceMap) {
        for d in diags {
            if self.json {
                let fields = d.json(map);
                let j = fields.iter().fold(Object::new().set("stage", stage), |j, (key, v)| j.set(key, v.clone()));
                emit(&format!("{j}\n"));
            } else {
                emit(&indent(&d.human(map)));
            }
        }
    }

    pub fn report(&mut self, r: &Report, map: &SourceMap) {
        if self.json {
            for c in &r.checks {
                emit(&format!("{}\n", check(c, map)));
            }
            let s = Object::new()
                .set("stage", "summary")
                .set("checks", r.checks.len())
                .set("passed", r.count(Status::Pass))
                .set("failed", r.count(Status::Fail))
                .set("blocked", r.count(Status::Blocked))
                .set("micros", r.micros as i128);
            emit(&format!("{s}\n"));
        } else {
            emit(&r.human(map));
            emit(&format!("{}\n", r.summary()));
        }
    }
}

fn check(c: &CheckResult, map: &SourceMap) -> Object {
    Object::new()
        .set("stage", "test")
        .set("kind", c.kind.as_str())
        .set("decl", &c.decl)
        .set("label", &c.label)
        .set("status", c.status.as_str().to_lowercase())
        .set("evidence", c.evidence.to_string())
        .set("micros", c.micros as i128)
        .set("diagnostic", c.diag.as_ref().map(|d| d.json(map)))
        .set_opt("digest", c.digest.map(|d| d.to_string()))
}

fn indent(s: &str) -> String {
    s.lines().map(|l| format!("  {l}\n")).collect()
}

/// Write to standard output; a reader that went away (`| head`) is not an error.
pub fn emit(s: &str) {
    let _ = std::io::stdout().lock().write_all(s.as_bytes());
}
