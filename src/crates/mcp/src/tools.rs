//! The tools: one a verb. `tools.json` says what each is for and what it takes, and every call is held against it.

use crate::brief::{Long, brief};
use crate::schema::holds;
use spec_lang_cache::Store;
use spec_lang_testing::Config;
use spec_lang_verbs::ask::ask;
use spec_lang_verbs::build::{self, Target};
use spec_lang_verbs::diff::{diff, sides};
use spec_lang_verbs::edges;
use spec_lang_verbs::edit::Request;
use spec_lang_verbs::explain::explain;
use spec_lang_verbs::land::land;
use spec_lang_verbs::session::{Asked, Session};
use spec_lang_verbs::story::{self, stories};
use spec_lang_verbs::test::{Suite, declarations};
use spec_lang_verbs::view::{Answer, DiagramKind, Format, Question, answer};
use spec_lang_verbs::{Diagnostics, Project, Reply};
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

const TOOLS: &str = include_str!("tools.json");

pub(crate) struct Tools {
    /// The project. Every call reads it anew: others write its files too.
    dir: PathBuf,
    store: Store,
    /// The protocol has no session, so a call names its own.
    sessions: BTreeMap<String, Session>,
    long: Long,
}

/// What a call gives: a reply, or why there is none as a text.
pub(crate) struct Called {
    pub(crate) said: Json,
    /// The call could not be carried out. A red check is a result, and no failure.
    pub(crate) failed: bool,
}

/// A call that has no reply, and why.
type Wrong = String;

impl Tools {
    pub(crate) fn new(dir: PathBuf, store: Store) -> Tools {
        Tools { dir, store, sessions: BTreeMap::new(), long: Long::default() }
    }

    /// What `tools/list` says of them.
    pub(crate) fn list() -> Json {
        // The file is this crate's own, and a test reads it.
        Json::parse(TOOLS).unwrap_or(Json::Null)
    }

    /// Call the tool `name`; `None` when there is no such tool.
    pub(crate) fn call(&mut self, name: &str, arguments: &Object) -> Option<Called> {
        let tools = Tools::list();
        let is_it = |t: &&Json| t.get("name").and_then(Json::as_str) == Some(name);
        let schema = tools.as_arr()?.iter().find(is_it)?.get("inputSchema")?;
        let given = holds(&arguments.clone().into(), schema, "").and_then(|()| self.run(name, &Args(arguments)));
        Some(match given {
            Ok((said, failed)) => Called { said, failed },
            Err(why) => Called { said: why.into(), failed: true },
        })
    }

    fn run(&mut self, tool: &str, args: &Args<'_>) -> Result<(Json, bool), Wrong> {
        if let Some(handle) = args.text("handle") {
            return Ok((self.long.piece(handle, args.number("from").unwrap_or(0))?, false));
        }
        // The language is the same whatever the program is, also when it has errors.
        if let Some(topic) = args.text("explain") {
            let result = explain(Some(topic), &self.dir)?.json();
            let reply = Reply { verb: "view", ok: true, program: None, result, diagnostics: Diagnostics::default() };
            return Ok((brief(reply, false, &mut self.long), false));
        }
        let name = args.text("session").map(str::to_string);
        let known = name.as_ref().and_then(|name| self.sessions.remove(name));
        if let (Some(name), None, false) = (&name, &known, args.has("edits"))
            && (args.has("undo") || args.has("write"))
        {
            return Err(format!("there is no session `{name}` here: this process has made no edit in it"));
        }
        let mut session = known.unwrap_or_else(|| Session::new(name.clone()));
        let reply = self.verb(tool, args, &mut session);
        if let Some(name) = name {
            self.sessions.insert(name, session);
        }
        let reply = reply?;
        // An edit that was refused, a question the program has no answer to.
        let has_answer = ["stage", "checks", "verdict"].iter().any(|key| reply.result.get(key).is_some());
        let failed = !reply.ok && !has_answer;
        Ok((brief(reply, args.flag("all").unwrap_or(false), &mut self.long), failed))
    }

    fn verb(&self, tool: &str, args: &Args<'_>, session: &mut Session) -> Result<Reply, Wrong> {
        let mut project = match Project::open(&self.dir) {
            Ok(project) => project,
            Err(stopped) => return Ok(stopped.reply(verb(tool))),
        };
        if tool == "edit" {
            let asked = args.asked()?;
            return Ok(session.ask(&mut project, &asked, args.config(), &self.store));
        }
        let rebased = match session.refresh(&project, verb(tool)) {
            Ok(rebased) => rebased,
            Err(reply) => return Ok(session.finish(*reply, false)),
        };
        let unwritten = session.unwritten();
        let reply = match tool {
            "view" => match project.load(&unwritten) {
                Err(stopped) => stopped.reply("view"),
                Ok(loaded) => match answer(&loaded, &args.question()?) {
                    Err(why) => Reply::unanswered(&loaded, "view", &why),
                    Ok(answer) => {
                        if let Answer::Card(card) = &answer {
                            session.saw(&card.decl, card.handle);
                        }
                        answer.reply(&loaded)
                    }
                },
            },
            "test" => match project.check_and_advise(&unwritten, args.config(), &self.store) {
                Err(stopped) => stopped.reply("test"),
                Ok(loaded) => {
                    let (config, project) = (args.config(), project.with(&unwritten)?);
                    let mut suite = Suite::of(loaded, args.flag("denyWarnings").unwrap_or(false));
                    match suite.chosen(&project, &args.texts("only"), args.text("since"), &config) {
                        Err(why) => Reply::unanswered(&suite.loaded, "test", &why),
                        Ok(chosen) => {
                            let mut tested = suite.run_some(&chosen, config, &self.store);
                            suite.explain(&project, &mut tested, config, &self.store, true);
                            suite.reply(&tested)
                        }
                    }
                }
            },
            "diff" => {
                match sides(&self.dir, &self.dir, args.text("old").unwrap_or_default(), args.text("new"), &unwritten) {
                    Err(why) => why.reply("diff"),
                    Ok(sides) => {
                        let new = &sides.loaded[1];
                        let only = args.texts("only");
                        let only = if only.is_empty() { Ok(Vec::new()) } else { declarations(new, &only) };
                        let found = only
                            .and_then(|only| diff(&sides.loaded[0], new, &only, args.config()).map_err(|d| d.message));
                        match found {
                            Ok(mut found) => {
                                if args.flag("story").unwrap_or(false) {
                                    found.retell(&sides, args.config(), &self.store);
                                }
                                found.reply(&sides)
                            }
                            Err(why) => Reply::unanswered(new, "diff", &why),
                        }
                    }
                }
            }
            "land" => {
                let base = args.text("base").unwrap_or_default();
                match land(&self.dir, base, &unwritten, args.config()) {
                    Err(why) => why.reply("land"),
                    Ok(landing) => landing.reply(),
                }
            }
            "story" => match project.check(&unwritten) {
                Err(stopped) => stopped.reply("story"),
                Ok(loaded) => match args.texts("only") {
                    none if none.is_empty() => return Err("say whose checks to tell: `only`".into()),
                    only => match stories(&loaded, &only, args.config()) {
                        Err(why) => Reply::unanswered(&loaded, "story", &why),
                        Ok(told) => story::reply(&loaded, &told),
                    },
                },
            },
            "edges" => match project.check(&unwritten) {
                Err(stopped) => stopped.reply("edges"),
                Ok(loaded) => match edges::of(&loaded, args.text("decl").unwrap_or_default(), args.config()) {
                    Err(why) => Reply::unanswered(&loaded, "edges", &why),
                    Ok(found) => found.reply(&loaded),
                },
            },
            "ask" => match project.check(&unwritten) {
                Err(stopped) => stopped.reply("ask"),
                Ok(loaded) => {
                    let project = project.with(&unwritten)?;
                    let asked = declarations(&loaded, &args.texts("only"))
                        .and_then(|decls| ask(&project, &loaded, &decls, args.config(), &self.store));
                    match asked {
                        Err(why) => Reply::unanswered(&loaded, "ask", &why),
                        Ok(asked) => asked.reply(&loaded),
                    }
                }
            },
            _ => match project.check(&unwritten) {
                Err(stopped) => stopped.reply("build"),
                Ok(loaded) => {
                    let out = self.dir.join(args.out()?);
                    let built = match args.text("checks") {
                        Some(language) => Ok(build::tests(&loaded, Target::named(language)?, &out, &self.store)),
                        None => build::apps(&loaded, args.text("app"), &out, &self.store),
                    };
                    match built {
                        Ok(built) => built.reply(&loaded),
                        Err(why) => Reply::unanswered(&loaded, "build", &why),
                    }
                }
            },
        };
        Ok(session.finish(reply, rebased))
    }
}

fn verb(tool: &str) -> &'static str {
    ["view", "edit", "test", "diff", "land", "story", "edges", "ask"]
        .into_iter()
        .find(|verb| *verb == tool)
        .unwrap_or("build")
}

/// Arguments of the right types.
struct Args<'a>(&'a Object);

impl<'a> Args<'a> {
    fn has(&self, key: &str) -> bool {
        self.0.get(key).is_some()
    }

    fn text(&self, key: &str) -> Option<&'a str> {
        self.0.get(key)?.as_str()
    }

    fn texts(&self, key: &str) -> Vec<&'a str> {
        self.0.get(key).and_then(Json::as_arr).unwrap_or_default().iter().filter_map(Json::as_str).collect()
    }

    fn flag(&self, key: &str) -> Option<bool> {
        self.0.get(key)?.as_bool()
    }

    fn number<N: TryFrom<i128>>(&self, key: &str) -> Option<N> {
        N::try_from(self.0.get(key)?.as_int()?).ok()
    }

    fn config(&self) -> Config {
        let d = Config::default();
        Config {
            seed: self.number("seed").unwrap_or(d.seed),
            runs: self.number("runs").unwrap_or(d.runs),
            traces: self.number("traces").unwrap_or(d.traces),
            steps: self.number("steps").unwrap_or(d.steps),
            ..d
        }
    }

    fn question(&self) -> Result<Question, Wrong> {
        let text = |key: &str| self.text(key).map(str::to_string);
        match (text("decl"), self.text("as")) {
            (Some(decl), None) => Ok(Question::Decl(decl)),
            (None, Some("pseudo")) => Ok(Question::Pseudo { module: text("module") }),
            (None, Some(_)) => {
                let kind = self.text("kind").ok_or("`as: diagram` needs a `kind`")?;
                let kind = DiagramKind::parse(kind).map_err(|e| e.to_string())?;
                let format = self.text("format").map_or(Ok(Format::Markdown), Format::parse);
                Ok(Question::Diagram { kind, format: format.map_err(|e| e.to_string())?, subject: text("subject") })
            }
            (None, None) => Ok(Question::All),
            (Some(_), Some(_)) => Err("`decl` and `as` are two questions: say one".into()),
        }
    }

    fn asked(&self) -> Result<Asked, Wrong> {
        let of_a_request = self.0.iter().filter(|(key, _)| ["edits", "reads"].contains(key));
        let request: Object = of_a_request.map(|(key, value)| (key, value.clone())).collect();
        let request = if self.has("edits") { Some(Request::read(&request)?) } else { None };
        let (undo, write) = (self.number("undo").unwrap_or(0), self.flag("write"));
        if self.text("session").is_none() && (request.is_none() || undo > 0) {
            return Err("without a `session` there is only the change to make: `edits`".into());
        }
        // A session that is asked for nothing says how it stands.
        Ok(Asked { undo, request, write: write.unwrap_or(self.text("session").is_none()) })
    }

    /// Below the project, wherever the server runs: what it writes stays in the project.
    fn out(&self) -> Result<&'a Path, Wrong> {
        let out = Path::new(self.text("out").unwrap_or("out"));
        let inside = out.components().all(|c| matches!(c, Component::Normal(_)));
        let some = out.components().next().is_some();
        if inside && some { Ok(out) } else { Err("`out` is a directory below the project".into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_verbs::edit::OPS;

    /// What the description offers is what there is.
    #[test]
    fn the_tools_offer_what_the_verbs_take() {
        let tools = Tools::list();
        let of = |tool: usize, path: &[&str]| -> Vec<String> {
            let properties = tools.as_arr().unwrap()[tool].get("inputSchema").unwrap().get("properties").unwrap();
            let found = path.iter().fold(properties, |j, key| j.get(key).unwrap()).get("enum").unwrap();
            found.as_arr().unwrap().iter().map(|j| j.as_str().unwrap().to_string()).collect()
        };
        assert_eq!(of(0, &["kind"]), DiagramKind::ALL.map(|k| k.as_str().to_string()));
        assert!(of(0, &["format"]).iter().all(|f| Format::parse(f).is_ok()));
        assert_eq!(of(1, &["edits", "items", "properties", "op"]), OPS.map(|(name, _)| name.to_string()));
        assert!(of(3, &["checks"]).iter().all(|t| Target::named(t).is_ok()));
    }
}
