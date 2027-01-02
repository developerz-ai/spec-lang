//! What is worth keeping of a run: what its report says that the program and the settings do not.

use crate::pending::Pending;
use crate::plan::Check;
use crate::report::{Begun, Calls, CheckResult, Evidence, Pairs, Traces};
use spec_lang_engine::watch::Took;
use spec_lang_ir::Program;
use spec_lang_wire::{Json, Object};
use spec_lang_world::{Config, Digest};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The traces of a law.
    traces: Traces,
    digest: Option<Digest>,
    /// The premises no run met.
    unmet: Vec<u32>,
    vacuous: bool,
    took: Took,
    /// The started tasks a test left waiting.
    pending: Vec<Pending>,
}

impl Seen {
    pub fn of(result: &CheckResult) -> Seen {
        let traces = if let Evidence::Traces(traces) = &result.evidence { traces.clone() } else { Traces::default() };
        let (unmet, pending) = (result.unmet.clone(), result.pending.clone());
        let (vacuous, took) = (result.vacuous, result.took);
        Seen { traces, digest: result.digest, unmet, vacuous, pending, took }
    }

    /// The same of a law, but for the runs that drew its starts.
    pub fn without(self, starts: Took) -> Seen {
        Seen { took: self.took.without(starts), ..self }
    }

    /// The same with other runs that draw the same starts.
    pub fn and(self, starts: Took) -> Seen {
        Seen { took: self.took.and(starts), ..self }
    }

    pub fn evidence(&self, prog: &Program, check: Check, config: &Config) -> Evidence {
        Evidence::of(prog, check, config, self.traces.clone())
    }

    /// The result again of the check, which passed, under the same settings. `None` when they ask for the digest of a
    /// run that gave none.
    pub fn passed(&self, prog: &Program, check: Check, config: &Config) -> Option<CheckResult> {
        let digest = self.digest.filter(|_| config.digests);
        let unmet = self.unmet.clone();
        (digest.is_some() == config.digests).then(|| CheckResult {
            digest,
            unmet,
            vacuous: self.vacuous,
            took: self.took,
            pending: self.pending.clone(),
            ..CheckResult::passed(prog, check, self.evidence(prog, check, config))
        })
    }

    pub fn json(&self) -> Object {
        let Traces {
            judged,
            steps,
            lasted,
            lawful,
            faults,
            fair: _,
            prompt: _,
            given,
            refused_by,
            calls,
            pairs,
            begun: _,
        } = &self.traces;
        let refused_by: Vec<Json> = refused_by.iter().map(|law| Json::from(law.as_str())).collect();
        let counted = Object::new()
            .set("judged", *judged)
            .set("steps", *steps)
            .set("lasted", *lasted)
            .set("lawful", *lawful)
            .set("faults", *faults);
        let of_rule =
            |c: &Calls| -> Json { std::iter::once(&c.accepted).chain(&c.refused).map(|n| Json::from(*n)).collect() };
        let calls: Json = calls.iter().map(of_rule).collect();
        let counted = counted.set_opt("given", given.as_deref()).set("refusedBy", refused_by).set("calls", calls);
        let counted = counted.set_opt("pairs", pairs.map(|pairs| Object::new().set_opt("met", pairs.met)));
        let unmet: Vec<Json> = self.unmet.iter().map(|i| Json::from(*i)).collect();
        let took = vec![self.took.steps, self.took.longest, self.took.rest];
        let seen = Object::new().set("traces", counted).set("unmet", unmet).set("vacuous", self.vacuous);
        let seen = seen.set("pending", self.pending.iter().map(pending_json).collect::<Json>()).set("took", took);
        seen.set_opt("digest", self.digest.map(|d| d.to_string()))
    }

    /// `None` when it is not what [`Seen::json`] writes.
    pub fn read(json: &Json) -> Option<Seen> {
        let digest = match json.get("digest") {
            Some(written) => Some(written.as_str()?.parse().ok()?),
            None => None,
        };
        let traces = json.get("traces")?;
        let counted = |what| traces.get(what)?.as_int()?.try_into().ok();
        let refused_by = traces.get("refusedBy")?.as_arr()?.iter().map(|law| Some(law.as_str()?.to_string()));
        let calls = traces.get("calls")?.as_arr()?.iter().map(|c| {
            let numbers = c.as_arr()?.iter().map(|n| n.as_int()?.try_into().ok()).collect::<Option<Vec<u32>>>()?;
            let (accepted, refused) = numbers.split_first()?;
            Some(Calls { accepted: *accepted, refused: refused.to_vec() })
        });
        let traces = Traces {
            judged: counted("judged")?,
            steps: counted("steps")?,
            lasted: traces.get("lasted")?.as_int()?,
            lawful: counted("lawful")?,
            faults: counted("faults")?,
            fair: false,
            prompt: false,
            given: match traces.get("given") {
                Some(written) => Some(written.as_str()?.to_string()),
                None => None,
            },
            begun: Begun::default(),
            refused_by: refused_by.collect::<Option<_>>()?,
            calls: calls.collect::<Option<_>>()?,
            pairs: match traces.get("pairs") {
                Some(pairs) => {
                    let met = pairs.get("met").map(|met| u32::try_from(met.as_int()?).ok());
                    Some(Pairs { met: if let Some(met) = met { Some(met?) } else { None } })
                }
                None => None,
            },
        };
        let unmet = json.get("unmet")?.as_arr()?.iter().map(|i| i.as_int()?.try_into().ok());
        let vacuous = json.get("vacuous")?.as_bool()?;
        let pending = json.get("pending")?.as_arr()?.iter().map(read_pending).collect::<Option<_>>()?;
        let took = json.get("took")?.as_arr()?;
        let took = |i: usize| took.get(i)?.as_int()?.try_into().ok();
        let took = Took { steps: took(0)?, longest: took(1)?, rest: took(2)? };
        Some(Seen { traces, digest, unmet: unmet.collect::<Option<_>>()?, vacuous, pending, took })
    }
}

fn pending_json(one: &Pending) -> Object {
    let Pending { task, step, tries, due, end } = one;
    Object::new().set("task", task).set("step", *step).set("tries", *tries).set("due", *due).set("end", *end)
}

fn read_pending(json: &Json) -> Option<Pending> {
    let number = |what| json.get(what)?.as_int();
    Some(Pending {
        task: json.get("task")?.as_str()?.to_string(),
        step: number("step")?.try_into().ok()?,
        tries: number("tries")?.try_into().ok()?,
        due: number("due")?,
        end: number("end")?,
    })
}
