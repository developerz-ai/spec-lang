//! The tools: one a verb. `tools.json` says what each is for and what it takes, and every call is held against it.

use crate::kept::Kept;
use crate::lay::lay;
use crate::say::About;
use crate::schema::holds;
use spec_lang_cache::{Follow, Store};
use spec_lang_testing::Config;
use spec_lang_verbs::ask::ask;
use spec_lang_verbs::build::{self, Target};
use spec_lang_verbs::diff::{diff, sides};
use spec_lang_verbs::edges;
use spec_lang_verbs::edit::Request;
use spec_lang_verbs::explain::explain;
use spec_lang_verbs::fill;
use spec_lang_verbs::land::land;
use spec_lang_verbs::laws::laws;
use spec_lang_verbs::session::{Asked, Session};
use spec_lang_verbs::story::{self, stories};
use spec_lang_verbs::test::{Suite, declarations};
use spec_lang_verbs::view::{Answer, DiagramKind, Format, Question, answer};
use spec_lang_verbs::{Overlay, Project, Reply, Stopped};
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
    kept: Kept,
}

/// What a call gives: a reply, or why there is none.
pub(crate) struct Called {
    pub(crate) said: String,
    /// The call could not be carried out. A red check is a result, and no failure.
    pub(crate) failed: bool,
}

/// A call that has no reply, and why.
type Wrong = String;

impl Tools {
    pub(crate) fn new(dir: PathBuf, store: Store) -> Tools {
        Tools { dir, store, sessions: BTreeMap::new(), kept: Kept::default() }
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
            Err(why) => Called { said: why, failed: true },
        })
    }

    fn run(&mut self, tool: &str, args: &Args<'_>) -> Result<(String, bool), Wrong> {
        if let Some(cursor) = args.text("more") {
            return Ok((self.kept.more(cursor)?, false));
        }
        // The language is the same whatever the program is, also when it has errors.
        if tool == "explain" {
            return Ok((explained(args.text("topic"), &self.dir)?, false));
        }
        let name = args.text("session").map(str::to_string);
        let known = name.as_ref().and_then(|name| self.sessions.remove(name));
        let is_new = !args.has("edits") && !args.has("fix");
        if let (Some(name), None, true) = (&name, &known, is_new)
            && (args.has("undo") || args.has("write"))
        {
            return Err(format!("there is no session `{name}` here: this process has made no edit in it"));
        }
        let mut session = known.unwrap_or_else(|| Session::new(name.clone()));
        let reply = self.verb(tool, args, &mut session);
        let seen = session.unwritten();
        // A session without a name ends here, and what it has with it.
        let unwritten = if name.is_some() { seen.clone() } else { Overlay::new() };
        if let Some(name) = name {
            self.sessions.insert(name, session);
        }
        let reply = reply?;
        // An edit that was refused, a question the program has no answer to.
        let has_answer = ["stage", "checks", "verdict", "looked"].iter().any(|key| reply.result.get(key).is_some());
        let failed = !reply.ok && !has_answer;
        // The program as it is after the call: a fix is of what is said to be wrong now.
        let said = match Project::open(&self.dir) {
            Ok(project) => {
                About { project: &project, seen: &seen, unwritten: &unwritten, kept: &mut self.kept }.say(reply)
            }
            Err(stopped) => said_of_none(&stopped),
        };
        Ok((said, failed))
    }

    fn verb(&self, tool: &str, args: &Args<'_>, session: &mut Session) -> Result<Reply, Wrong> {
        let mut project = match Project::open(&self.dir) {
            Ok(project) => project,
            Err(stopped) => return Ok(stopped.reply(verb(tool))),
        };
        if tool == "edit" {
            let asked = args.asked(&self.kept)?;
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
                    let mut suite = Suite::of(loaded, false);
                    match suite.chosen(&project, &args.texts("only"), args.text("since"), &config) {
                        Err(why) => Reply::unanswered(&suite.loaded, "test", &why),
                        Ok(chosen) => {
                            let fail_fast = args.flag("fail_fast").unwrap_or(false);
                            let follow = Follow { fail_fast, ..Follow::default() };
                            let mut tested = suite.run_heard(&chosen, config, &self.store, follow);
                            suite.explain(&project, &mut tested, config, &self.store, Some(&|| false));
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
                Ok(loaded) => match edges::of(&loaded, args.text("name").unwrap_or_default(), args.config()) {
                    Err(why) => Reply::unanswered(&loaded, "edges", &why),
                    Ok(found) => found.reply(&loaded),
                },
            },
            "fill" => match project.check(&unwritten) {
                Err(stopped) => stopped.reply("fill"),
                Ok(loaded) => {
                    let (hole, holes) = (args.text("hole"), fill::missing(&loaded));
                    let tries = fill::Tries::default();
                    let steps = args.number("budget").unwrap_or(tries.steps);
                    let tries = fill::Tries { steps, config: args.config(), ..tries };
                    if hole.is_none() && holes.len() != 1 {
                        fill::reply_of(&loaded, &holes)
                    } else {
                        match fill::fill(&project, &unwritten, &loaded, hole, tries, &self.store) {
                            Err(why) => Reply::unanswered(&loaded, "fill", &why),
                            Ok(filled) => filled.reply(&loaded, None),
                        }
                    }
                }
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
            "laws" => match project.check(&unwritten) {
                Err(stopped) => stopped.reply("laws"),
                Ok(loaded) => {
                    let project = project.with(&unwritten)?;
                    let offered = declarations(&loaded, &args.texts("only"))
                        .and_then(|decls| laws(&project, &loaded, &decls, args.config(), &self.store, &|_, _| {}));
                    match offered {
                        Err(why) => Reply::unanswered(&loaded, "laws", &why),
                        Ok(offered) => offered.reply(&loaded),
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

/// The page of a topic. A model that asks for the language wants all of it at once.
fn explained(topic: Option<&str>, dir: &Path) -> Result<String, Wrong> {
    let page = explain(topic, dir).map_err(|why| why.replace("`explain` alone", "`explain {}`"))?;
    let mut out = format!("{}: {}\n", page.topic, page.says.trim_end());
    for shown in &page.programs {
        out.push('\n');
        lay(&mut out, &shown.title, &shown.source.as_str().into(), 0);
        lay(&mut out, "gets", &shown.answer.as_deref().into(), 0);
    }
    lay(&mut out, "gets it too", &Json::from(&page.also), 0);
    lay(&mut out, "see", &Json::from(&page.more), 0);
    // What a command line is told to type is a topic here.
    Ok(out.replace("`spec-lang explain ", "`explain "))
}

/// Of a project that cannot be read there is only this to say.
fn said_of_none(stopped: &Stopped) -> String {
    let why: Vec<&str> = stopped.errors().iter().map(|d| d.message.as_str()).collect();
    why.join("\n")
}

fn verb(tool: &str) -> &'static str {
    ["view", "edit", "test", "diff", "land", "story", "edges", "fill", "ask", "laws"]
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
        let name = self.text("name").map(str::to_string);
        Ok(match (self.text("as"), name) {
            (None, None) => Question::All,
            (None, Some(name)) => Question::Decl(name),
            (Some("pseudo"), module) => Question::Pseudo { module },
            (Some(kind), subject) => {
                let kind = DiagramKind::parse(kind).map_err(|e| e.to_string())?;
                Question::Diagram { kind, format: Format::Markdown, subject }
            }
        })
    }

    fn asked(&self, kept: &Kept) -> Result<Asked, Wrong> {
        let request = match (self.text("fix"), self.has("edits")) {
            (Some(_), true) => return Err("`fix` and `edits` are two calls: first the fix".into()),
            (Some(handle), false) => Some(kept.fix(handle)?),
            (None, false) => None,
            (None, true) => {
                let of_a_request = self.0.iter().filter(|(key, _)| ["edits", "reads"].contains(key));
                let request: Object = of_a_request.map(|(key, value)| (key, value.clone())).collect();
                Some(Request::read(&request)?)
            }
        };
        let (undo, write) = (self.number("undo").unwrap_or(0), self.flag("write"));
        if self.text("session").is_none() && (request.is_none() || undo > 0) {
            return Err("without a `session` there is only the change to make: `edits`, or the `fix` of a reply".into());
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
        let of = |name: &str, path: &[&str]| -> Vec<String> {
            let is_it = |t: &&Json| t.get("name").and_then(Json::as_str) == Some(name);
            let tool = tools.as_arr().unwrap().iter().find(is_it).unwrap();
            let properties = tool.get("inputSchema").unwrap().get("properties").unwrap();
            let found = path.iter().fold(properties, |j, key| j.get(key).unwrap()).get("enum").unwrap();
            found.as_arr().unwrap().iter().map(|j| j.as_str().unwrap().to_string()).collect()
        };
        assert_eq!(of("view", &["as"])[1..], DiagramKind::ALL.map(|k| k.as_str().to_string()));
        assert_eq!(of("edit", &["edits", "items", "properties", "op"]).len(), OPS.len());
        assert!(of("edit", &["edits", "items", "properties", "op"]).iter().all(|op| OPS.iter().any(|(o, _)| o == op)));
        assert!(of("build", &["checks"]).iter().all(|t| Target::named(t).is_ok()));
    }
}
