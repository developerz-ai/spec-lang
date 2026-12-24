//! The methods of the protocol.

use crate::checks::NEWS;
use crate::navigate::{Word, hover_story, hover_type, word};
use crate::state::Answer;
use crate::workspace::{Doc, Workspace};
use crate::{act, calls, colour, complete, diagnose, hint, lens, outline, panel, place, shape, signature, uri};
use spec_lang_cache::Store;
use spec_lang_wire::rpc::{Fault, Message, Service, notification};
use spec_lang_wire::{Json, Object};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

/// The commands that only an editor with a place for their answer gives.
const COVER: &str = "spec-lang.cover";
const STORY: &str = "spec-lang.story";
const DIAGRAM: &str = "spec-lang.diagram";
const COMMANDS: [&str; 7] = [lens::RUN, act::PIN, act::FILL, act::TO_MODULE, COVER, STORY, DIAGRAM];

const NOT_INITIALIZED: i64 = -32002;
const CANCELLED: i64 = -32800;
/// The request is well formed, and cannot be done: the editor shows why.
const FAILED: i64 = -32803;
/// The text has changed since it was asked: the editor asks again.
const MODIFIED: i64 = -32801;

/// What an editor asks for by itself after each change, to draw: an answer about a text that is no longer there is
/// thrown away. What somebody asked for with a key is answered.
const DRAWN: [&str; 9] = [
    "textDocument/semanticTokens/full",
    "textDocument/inlayHint",
    "textDocument/codeLens",
    "textDocument/foldingRange",
    "textDocument/documentSymbol",
    "textDocument/documentLink",
    "textDocument/documentHighlight",
    "textDocument/codeAction",
    "textDocument/signatureHelp",
];

pub(crate) struct Server {
    workspace: Workspace,
    phase: Phase,
    /// What the client says it can do.
    client: Object,
    /// What a command has the client do, once it is answered.
    unsent: Vec<Json>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    Serving,
    ShutDown,
    /// After `exit`, and whether `shutdown` came before it.
    Over {
        shut_down: bool,
    },
}

impl Server {
    /// What is sent through `tell` comes back to it as a message.
    pub(crate) fn new(store: Store, tell: Sender<Option<String>>) -> Server {
        Server { workspace: Workspace::new(store, tell), phase: Phase::New, client: Object::new(), unsent: Vec::new() }
    }

    pub(crate) fn was_shut_down(&self) -> bool {
        matches!(self.phase, Phase::ShutDown | Phase::Over { shut_down: true })
    }

    fn initialize(&mut self, params: &Object) -> Json {
        self.client = params.get("capabilities").and_then(Json::as_obj).cloned().unwrap_or_default();
        let folders = params.get("workspaceFolders").and_then(Json::as_arr).unwrap_or_default();
        let folders = folders.iter().filter_map(|f| text(f, "uri"));
        self.workspace.folders = folders.filter_map(uri::path).collect();
        if self.workspace.folders.is_empty() {
            self.workspace.folders.extend(params.get("rootUri").and_then(Json::as_str).and_then(uri::path));
        }
        self.phase = Phase::Serving;
        let info = Object::new().set("name", "spec-lang").set("version", env!("CARGO_PKG_VERSION"));
        Object::new().set("capabilities", capabilities()).set("serverInfo", info).into()
    }

    /// Whether the client can do what this path of its capabilities names.
    fn can(&self, path: &[&str]) -> Option<&Json> {
        let (first, rest) = path.split_first()?;
        rest.iter().try_fold(self.client.get(first)?, |j, key| j.get(key))
    }

    /// Whether the client has said that it takes something that is no part of the protocol.
    fn hears(&self, what: &str) -> bool {
        self.can(&["experimental", "specLang", what]).and_then(Json::as_bool) == Some(true)
    }

    /// The document of a request, and the byte its position is.
    fn at<'a>(&self, params: &'a Object) -> Option<(&'a str, u32)> {
        let uri = document(params)?;
        Some((uri, place::offset(&self.workspace.doc(uri)?.text, params.get("position")?)?))
    }

    fn word(&self, params: &Object) -> Option<Word<'_>> {
        let (uri, offset) = self.at(params)?;
        word(&self.workspace, uri, offset)
    }

    fn rename(&self, params: &Object) -> Result<Json, Fault> {
        let failed = |why: String| Fault::new(FAILED, why);
        let to = params.get("newName").and_then(Json::as_str).unwrap_or_default();
        let word = self.word(params).ok_or_else(|| failed("no name of the program stands here".into()))?;
        word.rename(&self.workspace, to).map_err(failed)
    }

    /// The bytes of a document that a request is about.
    fn range(&self, uri: &str, params: &Object) -> Option<(u32, u32)> {
        let text = &self.workspace.doc(uri)?.text;
        let bound = |key: &str| place::offset(text, params.get("range")?.get(key)?);
        Some((bound("start")?, bound("end")?))
    }

    fn actions(&self, doc: &Doc, params: &Object) -> Json {
        let Some((lo, hi)) = self.range(&doc.uri, params) else { return Json::Null };
        let only = params.get("context").and_then(|c| c.get("only")).and_then(Json::as_arr).unwrap_or_default();
        let only = only.iter().filter_map(Json::as_str).collect();
        act::actions(&self.workspace, doc, &act::Asked { lo, hi, only, shows_stories: self.hears("story") })
    }

    /// The answer to what the text of a document alone tells: nobody waits for a program to be read. `None` for any other
    /// method.
    fn of_the_text(&self, method: &str, params: &Object) -> Option<Json> {
        let doc = || self.workspace.doc(document(params)?);
        let answer = match method {
            "textDocument/documentSymbol" => doc().map(|doc| outline::symbols(&doc.text)),
            "textDocument/formatting" => doc().map(|doc| outline::laid_out(&doc.text)),
            "textDocument/foldingRange" => doc().map(|doc| shape::folds(&doc.text)),
            "textDocument/selectionRange" => doc().and_then(|doc| {
                let all = params.get("positions").and_then(Json::as_arr)?;
                let places: Option<Vec<u32>> = all.iter().map(|at| place::offset(&doc.text, at)).collect();
                Some(shape::selections(&doc.text, &places?))
            }),
            "textDocument/documentLink" => doc().map(|doc| shape::links(doc, self.workspace.state(doc))),
            _ => return None,
        };
        Some(answer.unwrap_or(Json::Null))
    }

    /// What the editor is to show of a project.
    fn publish(&mut self, dir: &Path) -> Vec<Json> {
        let wrong = self.workspace.wrong(dir);
        let of_file = |(path, found): (PathBuf, Vec<&diagnose::Found>)| {
            let all: Json = found.iter().map(|f| f.diagnostic.clone()).collect();
            (path, all)
        };
        let files: Vec<(PathBuf, Json)> = wrong.into_iter().map(of_file).collect();
        let message = |(path, all): (PathBuf, Json)| {
            let uri = self.workspace.text(&path).map_or_else(|| uri::uri(&path), |(uri, _)| uri);
            notification("textDocument/publishDiagnostics", Object::new().set("uri", uri).set("diagnostics", all))
        };
        files.into_iter().map(message).collect()
    }
}

fn capabilities() -> Object {
    let sync = Object::new()
        .set("openClose", true)
        // The whole text each time: a project is read whole too.
        .set("change", 1)
        .set("save", Object::new().set("includeText", false));
    Object::new()
        .set("positionEncoding", "utf-16")
        .set("textDocumentSync", sync)
        .set("hoverProvider", true)
        .set("definitionProvider", true)
        .set("referencesProvider", true)
        .set("documentHighlightProvider", true)
        .set("documentSymbolProvider", true)
        .set("workspaceSymbolProvider", true)
        .set("foldingRangeProvider", true)
        .set("selectionRangeProvider", true)
        .set("documentLinkProvider", Object::new())
        .set("callHierarchyProvider", true)
        .set("inlayHintProvider", true)
        .set("semanticTokensProvider", Object::new().set("legend", colour::legend()).set("full", true))
        .set("signatureHelpProvider", Object::new().set("triggerCharacters", Json::from_iter(["(", ","])))
        .set("documentFormattingProvider", true)
        .set("renameProvider", Object::new().set("prepareProvider", true))
        .set("codeLensProvider", Object::new())
        .set("executeCommandProvider", Object::new().set("commands", Json::from_iter(COMMANDS)))
        .set("codeActionProvider", Object::new().set("codeActionKinds", Json::from_iter(act::KINDS)))
        .set("completionProvider", Object::new().set("triggerCharacters", Json::from_iter([".", "@"])))
}

fn text<'a>(json: &'a Json, key: &str) -> Option<&'a str> {
    json.get(key)?.as_str()
}

fn document(params: &Object) -> Option<&str> {
    text(params.get("textDocument")?, "uri")
}

impl Service for Server {
    const CANCEL: (&'static str, &'static str) = ("$/cancelRequest", "id");

    fn cancelled() -> Option<Fault> {
        Some(Fault::new(CANCELLED, "taken back"))
    }

    fn outdated(method: &str, params: &Object, later: &Message) -> Option<Fault> {
        let Message::Notification { method: told, params: of } = later else { return None };
        let changes = told == "textDocument/didChange" && document(of) == document(params);
        (changes && DRAWN.contains(&method)).then(|| Fault::new(MODIFIED, "the text has changed"))
    }

    fn request(&mut self, method: &str, params: &Object) -> Result<Json, Fault> {
        match (self.phase, method) {
            (Phase::New, "initialize") => return Ok(self.initialize(params)),
            (Phase::New, _) => return Err(Fault::new(NOT_INITIALIZED, "begin with `initialize`")),
            (Phase::Serving, "shutdown") => {
                self.phase = Phase::ShutDown;
                return Ok(Json::Null);
            }
            (Phase::Serving, _) => {}
            _ => return Err(Fault::new(Fault::REQUEST, "the server is shut down")),
        }
        if let Some(answer) = self.of_the_text(method, params) {
            return Ok(answer);
        }
        // An answer is about the texts the editor has now. What is found on the way is published with the next work.
        self.workspace.catch_up();
        let doc = document(params).and_then(|uri| self.workspace.doc(uri));
        let view = || self.workspace.view(document(params)?);
        let item = params.get("item");
        let answer = match method {
            "textDocument/hover" => self.word(params).and_then(|word| word.hover(&self.workspace)).or_else(|| {
                let (uri, offset) = self.at(params)?;
                let of_a_type = hover_type(&self.workspace, uri, offset);
                of_a_type.or_else(|| hover_story(&self.workspace, uri, offset))
            }),
            "textDocument/codeLens" => doc.map(|doc| lens::lenses(&self.workspace, doc)),
            "workspace/executeCommand" => Some(self.command(params).map_err(|why| Fault::new(FAILED, why))?),
            "textDocument/definition" => self.word(params).and_then(|word| word.definition(&self.workspace)),
            "textDocument/references" => {
                let context = params.get("context").and_then(|c| c.get("includeDeclaration"));
                let with_declaration = context.and_then(Json::as_bool).unwrap_or(true);
                match self.word(params).map(|word| word.references(&self.workspace, with_declaration)) {
                    Some(found) => Some(found.map_err(|why| Fault::new(FAILED, why))?),
                    None => None,
                }
            }
            "textDocument/prepareRename" => self.word(params).and_then(|word| word.to_rename(&self.workspace)),
            "textDocument/rename" => Some(self.rename(params)?),
            "textDocument/completion" => {
                self.at(params).map(|(uri, offset)| complete::offers(&self.workspace, uri, offset))
            }
            "textDocument/codeAction" => doc.map(|doc| self.actions(doc, params)),
            "textDocument/documentHighlight" => {
                let word = self.word(params);
                word.and_then(|word| word.highlights(&self.workspace, document(params)?))
            }
            "textDocument/semanticTokens/full" => view().map(|v| colour::tokens(&v)),
            "textDocument/inlayHint" => view().and_then(|v| {
                let (lo, hi) = self.range(document(params)?, params)?;
                Some(hint::hints(&v, lo, hi))
            }),
            "textDocument/signatureHelp" => {
                self.at(params).and_then(|(uri, offset)| signature::help(&self.workspace, uri, offset))
            }
            "textDocument/prepareCallHierarchy" => {
                self.word(params).and_then(|word| calls::prepare(&self.workspace, &word))
            }
            "callHierarchy/incomingCalls" => item.and_then(|item| calls::incoming(&self.workspace, item)),
            "callHierarchy/outgoingCalls" => item.and_then(|item| calls::outgoing(&self.workspace, item)),
            "workspace/symbol" => {
                let query = params.get("query").and_then(Json::as_str).unwrap_or_default();
                Some(outline::found(&self.workspace, query))
            }
            _ => return Err(Fault::no_method(method)),
        };
        Ok(answer.unwrap_or(Json::Null))
    }

    fn notified(&mut self, method: &str, params: &Object) -> Vec<Json> {
        if method == "exit" {
            self.phase = Phase::Over { shut_down: self.phase == Phase::ShutDown };
        }
        if self.phase != Phase::Serving {
            return Vec::new();
        }
        let uri = document(params).unwrap_or_default();
        match method {
            "initialized" => return self.watch(),
            "textDocument/didOpen" => {
                let opened = params.get("textDocument").and_then(|d| text(d, "text"));
                self.workspace.set(uri, opened.unwrap_or_default(), true);
            }
            "textDocument/didChange" => {
                let changes = params.get("contentChanges").and_then(Json::as_arr).unwrap_or_default();
                if let Some(now) = changes.last().and_then(|change| text(change, "text")) {
                    self.workspace.set(uri, now, false);
                }
            }
            "textDocument/didSave" => self.workspace.saved(uri),
            "textDocument/didClose" => self.workspace.close(uri),
            "workspace/didChangeWatchedFiles" => self.workspace.disk_changed(),
            NEWS => self.workspace.hear_of_checks(),
            // Whatever else a client tells is none of this server's concern.
            _ => {}
        }
        Vec::new()
    }

    /// Look at what has changed, once nobody waits for an answer.
    fn work(&mut self) -> Option<Vec<Json>> {
        let worked = self.workspace.work();
        let dirs = self.workspace.to_say();
        let answers = self.workspace.answers();
        let mut told = std::mem::take(&mut self.unsent);
        if !worked && dirs.is_empty() && answers.is_empty() && told.is_empty() {
            return None;
        }
        dirs.iter().for_each(|dir| told.extend(self.publish(dir)));
        if !dirs.is_empty() {
            let looked = self.workspace.has_looked();
            told.extend(self.drawn_anew(looked));
        }
        if self.hears("checks") {
            let state = |dir: &PathBuf| panel::checks(&self.workspace, dir, self.workspace.project(dir)?);
            told.extend(dirs.iter().filter_map(state));
        }
        told.extend(answers.into_iter().filter_map(|(dir, answer)| self.answer(&dir, answer)));
        Some(told)
    }

    fn is_over(&self) -> bool {
        matches!(self.phase, Phase::Over { .. })
    }
}

impl Server {
    /// Ask to be told of files that change on disk, of a client that waits to be asked.
    fn watch(&self) -> Vec<Json> {
        let dynamic = self.can(&["workspace", "didChangeWatchedFiles", "dynamicRegistration"]);
        if dynamic.and_then(Json::as_bool) != Some(true) {
            return Vec::new();
        }
        let watchers = ["**/*.slg", "**/spec-lang.lock"].map(|glob| Object::new().set("globPattern", glob));
        let registration = Object::new()
            .set("id", "files")
            .set("method", "workspace/didChangeWatchedFiles")
            .set("registerOptions", Object::new().set("watchers", Json::from_iter(watchers)));
        let params = Object::new().set("registrations", Json::from_iter([registration]));
        vec![request("watch", "client/registerCapability", Some(params))]
    }

    /// What an editor draws between the lines is asked for anew, where it can be: it hangs on the program.
    fn drawn_anew(&self, looked: bool) -> Vec<Json> {
        let can = |what: &str| self.can(&["workspace", what, "refreshSupport"]).and_then(Json::as_bool) == Some(true);
        // How a check does stands in the lines above it alone.
        let all = [("codeLens", "lenses"), ("inlayHint", "hints"), ("semanticTokens", "colours")];
        let all = if looked { &all[..] } else { &all[..1] };
        let one = |(what, id): &(&str, &str)| request(id, &format!("workspace/{what}/refresh"), None);
        all.iter().filter(|(what, _)| can(what)).map(one).collect()
    }

    /// What was found out for a command.
    fn answer(&self, dir: &Path, answer: Answer) -> Option<Json> {
        let state = self.workspace.project(dir)?;
        match answer {
            Answer::Coverage(found) => {
                let p = state.program.as_ref()?.program();
                Some(panel::coverage(&self.workspace, dir, p, &found))
            }
            Answer::Filled(said) => Some(shown(&said)),
            Answer::Edges(found) => Some(match found.and_then(|found| act::pinned(&self.workspace, state, &found)) {
                Ok(edit) => to_apply(act::PIN, edit),
                Err(why) => shown(&why),
            }),
        }
    }

    /// `workspace/executeCommand`. Each command begins with a document of the project it is about.
    fn command(&mut self, params: &Object) -> Result<Json, String> {
        let command = params.get("command").and_then(Json::as_str).unwrap_or_default();
        let given = params.get("arguments").and_then(Json::as_arr).unwrap_or_default();
        let given: Option<Vec<&str>> = given.iter().map(Json::as_str).collect();
        match (command, given.as_deref()) {
            (lens::RUN, Some([uri, decls @ ..])) => self.workspace.run_checks(uri, decls)?,
            (COVER, Some([uri])) => self.workspace.run_coverage(uri)?,
            (act::PIN, Some([uri, decl])) => self.workspace.run_edges(uri, decl)?,
            (act::FILL, Some([uri, hole])) => self.workspace.run_fill(uri, hole)?,
            (act::TO_MODULE, Some([uri, decl, to])) => {
                let edit = act::moved(&self.workspace, uri, decl, to)?;
                self.unsent.push(to_apply(command, edit));
            }
            (STORY, Some([uri, decl])) => return Ok(panel::story(&self.workspace, uri, decl)),
            (DIAGRAM, Some([uri, kind, subject @ ..])) => {
                return panel::diagram(&self.workspace, uri, kind, subject.first().copied());
            }
            _ => {
                let all = COMMANDS.join(", ");
                return Err(format!(
                    "no `{command}` with such arguments: a command is one of {all}, and each takes a document first"
                ));
            }
        }
        Ok(Json::Null)
    }
}

/// A line for whoever gave a command.
fn shown(message: &str) -> Json {
    notification("window/showMessage", Object::new().set("type", 3).set("message", message))
}

/// An edit that the editor is asked to make, for whoever gave the command.
fn to_apply(command: &str, edit: Json) -> Json {
    request(command, "workspace/applyEdit", Some(Object::new().set("label", command).set("edit", edit)))
}

/// A request of the server. Nothing is made of the answer.
fn request(id: &str, method: &str, params: Option<Object>) -> Json {
    Object::new().set("jsonrpc", "2.0").set("id", id).set("method", method).set_opt("params", params).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_change_of_its_own_text_makes_a_drawing_old() {
        let about = |uri: &str| Object::new().set("textDocument", Object::new().set("uri", uri));
        let told = |method: &str, uri: &str| Message::Notification { method: method.into(), params: about(uri) };
        let is_old = |method: &str, later: &Message| Server::outdated(method, &about("file:///a.slg"), later).is_some();
        let change = told("textDocument/didChange", "file:///a.slg");
        assert!(is_old("textDocument/inlayHint", &change));
        assert!(!is_old("textDocument/rename", &change), "somebody waits for it");
        assert!(!is_old("textDocument/inlayHint", &told("textDocument/didChange", "file:///b.slg")));
        assert!(!is_old("textDocument/inlayHint", &told("textDocument/didSave", "file:///a.slg")));
    }
}
