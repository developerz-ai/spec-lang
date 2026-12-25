//! `spec-lang.ledger`: how each claim of the program is known.

use spec_lang_wire::{Json, Object};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// One JSON object a line, so that a claim that changes is a line that changes: what the evidence was taken with, then
/// each claim, by its name. It holds no line number, no time and no hash of the whole program: an edit elsewhere leaves
/// it as it is. `by` is the version of spec-lang that wrote it, for whoever cannot read it: two files that differ in
/// nothing else say the same.
///
/// ```json
/// {"ledger":3,"by":"0.1.0","kernel":2,"encode":1,"steps":4000,"runs":100,"seed":0}
/// {"claim":"m.go#claims","kind":"claims","static":"proven","count":3,"hash":"9f...","trusts":["encode@1:sampled","kernel@2:assumed"]}
/// {"claim":"m.width#Ends.lo","kind":"type","static":"sampled","runs":100,"hash":"9f...","trusts":[]}
/// {"claim":"m.turns","kind":"law","static":"bounded","steps":4,"values":12,"hash":"9f...","trusts":[],"beside":{"m.tick":["n"]}}
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger {
    pub with: With,
    /// By the claim's name.
    pub rows: BTreeMap<String, Row>,
}

/// What the evidence was taken with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct With {
    /// The versions of the checker of proofs and of the translation into what it checks.
    pub kernel: u32,
    pub encode: u32,
    pub steps: u32,
    pub runs: u32,
    pub seed: u64,
}

/// How one claim is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// `type`, `need`, `arm`; `claims` for all of a declaration that are proven; `law`.
    pub kind: String,
    pub level: Level,
    /// Of the declaration and everything it reaches.
    pub hash: String,
    /// What the level leans on, each with a level of its own: `kernel@2:assumed`, or `m.fast#post:assumed`, a promise that
    /// is not proven.
    pub trusts: BTreeSet<String>,
    /// What a law with an answer leaves out: who else writes a state that it speaks of, and which. Not in the line when
    /// nobody does.
    pub beside: BTreeMap<String, BTreeSet<String>>,
}

/// The first part of the evidence of a claim: `docs/idea/04-evidence.md`, The scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Of this many claims.
    Proven {
        count: u32,
    },
    /// It held of every trace of up to `steps` calls from this many starts, each with each set of values of its other
    /// parameters: all there are.
    Bounded {
        steps: u32,
        values: u64,
    },
    /// It held on this many runs that came to it.
    Sampled {
        runs: u32,
    },
    Stated,
}

/// The number of the format. It is another one whenever a file may hold what a reader of this one does not know.
const FORMAT: i128 = 3;
const BY: &str = env!("CARGO_PKG_VERSION");

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Proven { .. } => "proven",
            Level::Bounded { .. } => "bounded",
            Level::Sampled { .. } => "sampled",
            Level::Stated => "stated",
        }
    }
}

impl Ledger {
    /// The file, in the directory that is the project.
    pub const FILE: &str = "spec-lang.ledger";

    /// Whether a later version wrote it, in a format that this one does not know: nothing of it can be told, and it is not
    /// this version's to write over.
    pub fn is_later(text: &str) -> bool {
        let first = text.lines().next().and_then(|line| object(line).ok());
        first.is_some_and(|of| number::<i128>(&of, "ledger").is_ok_and(|n| n > FORMAT))
    }

    /// Read the file's text. The error says what is wrong with it, and in which line.
    pub fn read(text: &str) -> Result<Ledger, String> {
        let mut lines = (1..).zip(text.lines());
        let (_, first) = lines.next().ok_or("it is empty")?;
        let with = With::read(first).map_err(|why| format!("line 1: {why}"))?;
        let mut rows = BTreeMap::new();
        for (n, line) in lines {
            let (claim, row) = Row::read(line).map_err(|why| format!("line {n}: {why}"))?;
            if rows.insert(claim.clone(), row).is_some() {
                return Err(format!("line {n}: `{claim}` stands here twice"));
            }
        }
        Ok(Ledger { with, rows })
    }
}

fn object(line: &str) -> Result<Object, String> {
    let json = Json::parse(line).map_err(|e| e.to_string())?;
    json.as_obj().cloned().ok_or_else(|| "not an object".to_string())
}

/// A key that nobody knows was not written by `prove`: what it says would stand there as if somebody had looked.
fn only(of: &Object, known: &[&str]) -> Result<(), String> {
    let other = of.iter().map(|(key, _)| key).find(|key| !known.contains(key));
    other.map_or(Ok(()), |key| Err(format!("nobody knows `{key}`")))
}

fn text(of: &Object, key: &str) -> Result<String, String> {
    of.get(key).and_then(Json::as_str).map(str::to_string).ok_or_else(|| format!("no `{key}`"))
}

fn texts(of: Option<&Json>, key: &str) -> Result<BTreeSet<String>, String> {
    let of = of.and_then(Json::as_arr).ok_or_else(|| format!("no list `{key}`"))?;
    let texts = of.iter().map(|t| t.as_str().map(str::to_string)).collect::<Option<_>>();
    texts.ok_or_else(|| format!("`{key}` holds what is no text"))
}

fn number<N: TryFrom<i128>>(of: &Object, key: &str) -> Result<N, String> {
    let n = of.get(key).and_then(Json::as_int).ok_or_else(|| format!("no number `{key}`"))?;
    N::try_from(n).map_err(|_| format!("`{key}` is out of range"))
}

impl With {
    fn read(line: &str) -> Result<With, String> {
        let of = object(line)?;
        match number::<i128>(&of, "ledger")? {
            FORMAT => {}
            other => {
                let (when, way) = if other < FORMAT {
                    ("an earlier", "`spec-lang prove` writes it anew")
                } else {
                    ("a later", "that version reads it")
                };
                let by = of.get("by").and_then(Json::as_str).map(|by| format!("spec-lang {by}"));
                let by = by.unwrap_or_else(|| format!("{when} spec-lang"));
                return Err(format!(
                    "this is ledger {other}, written by {by}, and spec-lang {BY} reads ledger {FORMAT}: {way}"
                ));
            }
        }
        only(&of, &["ledger", "by", "kernel", "encode", "steps", "runs", "seed"])?;
        Ok(With {
            kernel: number(&of, "kernel")?,
            encode: number(&of, "encode")?,
            steps: number(&of, "steps")?,
            runs: number(&of, "runs")?,
            seed: number(&of, "seed")?,
        })
    }

    fn json(&self) -> Object {
        Object::new()
            .set("ledger", FORMAT)
            .set("by", BY)
            .set("kernel", self.kernel)
            .set("encode", self.encode)
            .set("steps", self.steps)
            .set("runs", self.runs)
            .set("seed", i128::from(self.seed))
    }
}

impl Row {
    fn read(line: &str) -> Result<(String, Row), String> {
        let of = object(line)?;
        let level = match text(&of, "static")?.as_str() {
            "proven" => Level::Proven { count: number(&of, "count")? },
            "bounded" => Level::Bounded { steps: number(&of, "steps")?, values: number(&of, "values")? },
            "sampled" => Level::Sampled { runs: number(&of, "runs")? },
            "stated" => Level::Stated,
            other => return Err(format!("`{other}` is no level")),
        };
        let counted: &[&str] = match level {
            Level::Proven { .. } => &["count"],
            Level::Bounded { .. } => &["steps", "values"],
            Level::Sampled { .. } => &["runs"],
            Level::Stated => &[],
        };
        only(&of, &[&["claim", "kind", "static", "hash", "trusts", "beside"], counted].concat())?;
        let trusts = texts(of.get("trusts"), "trusts")?;
        let beside = match of.get("beside") {
            None => BTreeMap::new(),
            Some(all) => {
                let all = all.as_obj().ok_or("`beside` is no object")?;
                let one = |(who, what): (&str, &Json)| Ok((who.to_string(), texts(Some(what), "beside")?));
                all.iter().map(one).collect::<Result<_, String>>()?
            }
        };
        Ok((text(&of, "claim")?, Row { kind: text(&of, "kind")?, level, hash: text(&of, "hash")?, trusts, beside }))
    }

    fn json(&self, claim: &str) -> Object {
        let out = Object::new().set("claim", claim).set("kind", &self.kind).set("static", self.level.as_str());
        let out = match self.level {
            Level::Proven { count } => out.set("count", count),
            Level::Bounded { steps, values } => out.set("steps", steps).set("values", i128::from(values)),
            Level::Sampled { runs } => out.set("runs", runs),
            Level::Stated => out,
        };
        let beside = self.beside.iter().fold(Object::new(), |o, (who, what)| o.set(who, what.iter().collect::<Json>()));
        let out = out.set("hash", &self.hash).set("trusts", self.trusts.iter().collect::<Json>());
        out.set_opt("beside", (!self.beside.is_empty()).then_some(beside))
    }
}

/// The file's text.
impl fmt::Display for Ledger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.with.json())?;
        self.rows.iter().try_for_each(|(claim, row)| writeln!(f, "{}", row.json(claim)))
    }
}
