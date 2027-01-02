//! A type that names itself, and everything else that comes back to where it began, is told at once: by `test`, by an
//! `edit` that would write it, and by the language server while it is typed. Whoever follows such a type never arrives and
//! takes all memory on the way, so each process here has a little of it and one second of a processor.

#![cfg(target_os = "linux")]
#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_wire::{Json, Object};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// One declaration that closes a circle, in a program that is right without it.
struct Circle {
    name: &'static str,
    /// Its files; `{}` is where the declaration stands.
    files: &'static [(&'static str, &'static str)],
    decl: &'static str,
    right: &'static str,
    wrong: &'static str,
    said: &'static str,
}

/// A call is what follows the type of a parameter.
const CALLED: &[(&str, &str)] = &[("main.slg", "fn g(n: A) -> A = n;\nfn f(n: A) -> A = g(n);\n{}\n")];
const CALLED_AT_INT: &[(&str, &str)] =
    &[("main.slg", "fn g(n: A[Int]) -> A[Int] = n;\nfn f(n: A[Int]) -> A[Int] = g(n);\ntype B[T] = A[T];\n{}\n")];

const CIRCLES: &[Circle] = &[
    Circle {
        name: "bare",
        files: CALLED,
        decl: "main.A",
        right: "type A = Int;",
        wrong: "type A = A;",
        said: "`A` needs itself",
    },
    Circle {
        name: "where",
        files: CALLED,
        decl: "main.A",
        right: "type A = Int where 0 <= self;",
        wrong: "type A = A where 0 <= self;",
        said: "`A` needs itself",
    },
    Circle {
        name: "of_the_language",
        files: &[("main.slg", "fn g(n: Int) -> Int = n;\nfn f(n: Int) -> Int = g(n);\n{}\n")],
        decl: "main.Whole",
        right: "type Whole = Int where 0 <= self;",
        wrong: "type Int = Int where 0 <= self;",
        said: "`Int` needs itself",
    },
    Circle {
        name: "two",
        files: &[("main.slg", "fn g(n: A) -> B = n;\nfn f(n: B) -> A = g(n);\ntype B = A where self < 9;\n{}\n")],
        decl: "main.A",
        right: "type A = Int;",
        wrong: "type A = B where 0 <= self;",
        said: "`B` needs `A`, which needs `B`",
    },
    Circle {
        name: "three",
        files: &[("main.slg", "fn g(n: A) -> B = n;\nfn f(n: B) -> C = g(n);\ntype B = C;\ntype C = A;\n{}\n")],
        decl: "main.A",
        right: "type A = Int;",
        wrong: "type A = B;",
        said: "`B` needs `C`, which needs `A`, which needs `B`",
    },
    Circle {
        name: "claim_that_asks_a_fn",
        files: &[("main.slg", "fn ok(n: A) -> Bool = n > 0;\nfn g(n: A) -> A = n;\nfn f(n: A) -> A = g(n);\n{}\n")],
        decl: "main.A",
        right: "type A = Int;",
        wrong: "type A = A where ok(self);",
        said: "`A` needs itself",
    },
    // Not on the circle, but it leads there.
    Circle {
        name: "onto",
        files: &[("main.slg", "fn g(n: D) -> D = n;\nfn f(n: D) -> D = g(n);\ntype D = A where self > 1;\n{}\n")],
        decl: "main.A",
        right: "type A = Int;",
        wrong: "type A = A;",
        said: "`A` needs itself",
    },
    Circle {
        name: "list",
        files: CALLED,
        decl: "main.A",
        right: "type A = List[Int];",
        wrong: "type A = List[A];",
        said: "`A` needs itself",
    },
    Circle {
        name: "map_and_option",
        files: &[("main.slg", "fn g(n: A) -> A = n;\nfn f(n: A) -> A = g(n);\ntype B = Option[A];\n{}\n")],
        decl: "main.A",
        right: "type A = Map[Int, Int];",
        wrong: "type A = Map[Int, B];",
        said: "`B` needs `A`, which needs `B`",
    },
    Circle {
        name: "parameter",
        files: CALLED_AT_INT,
        decl: "main.A",
        right: "type A[T] = List[T] where self.size < 9;",
        wrong: "type A[T] = A[T] where self.size < 9;",
        said: "`A` needs itself",
    },
    Circle {
        name: "parameter_of_two",
        files: CALLED_AT_INT,
        decl: "main.A",
        right: "type A[T] = List[T];",
        wrong: "type A[T] = B[T];",
        said: "`B` needs `A`, which needs `B`",
    },
    // At another type each time, so it never is where it was.
    Circle {
        name: "parameter_that_grows",
        files: CALLED_AT_INT,
        decl: "main.A",
        right: "type A[T] = List[T];",
        wrong: "type A[T] = A[List[T]];",
        said: "`A` needs itself",
    },
    Circle {
        name: "argument",
        files: &[("main.slg", "fn g(n: A) -> A = n;\nfn f(n: A) -> A = g(n);\ntype Same[T] = T;\n{}\n")],
        decl: "main.A",
        right: "type A = Same[Int];",
        wrong: "type A = Same[A];",
        said: "`A` needs itself",
    },
    Circle {
        name: "kind",
        files: &[
            ("kinds.slg", "{}\n"),
            ("main.slg", "use kinds;\nspan Small(low: Int);\nfn f() -> Int = Small.first();\n"),
        ],
        decl: "kinds.span",
        right: "@allows(module)\nkind span(data: List[Field]) {\n  pub type this(data);\n  \
                pub type size = Int where self >= 1;\n  fn same(n: this.size) -> this.size = n;\n  \
                pub fn first() -> this.size = this.same(1);\n}",
        wrong: "@allows(module)\nkind span(data: List[Field]) {\n  pub type this(data);\n  \
                pub type size = this.size where self >= 1;\n  fn same(n: this.size) -> this.size = n;\n  \
                pub fn first() -> this.size = this.same(1);\n}",
        said: "`Small.size` needs itself",
    },
    Circle {
        name: "type_given_to_a_kind",
        files: &[
            ("kinds.slg", "@allows(module)\nkind span(data: List[Field]) {\n  pub type this(data);\n}\n"),
            (
                "main.slg",
                "use kinds;\nspan Small(low: A);\nfn g(n: A) -> A = n;\nfn f(n: A) -> Small = Small(low: g(n));\n{}\n",
            ),
        ],
        decl: "main.A",
        right: "type A = Int;",
        wrong: "type A = A;",
        said: "`A` needs itself",
    },
    Circle {
        name: "constant",
        files: &[("main.slg", "type A = Int where self > c;\nfn g(n: A) -> A = n;\nfn f() -> A = g(c + 1);\n{}\n")],
        decl: "main.c",
        right: "const c: Int = 1;",
        wrong: "const c: Int = c;",
        said: "`c` needs itself",
    },
    Circle {
        name: "another_module",
        files: &[
            ("other.slg", "use main;\npub type B = main.A;\nfn h(n: B) -> B = n;\nfn k(n: B) -> B = h(n);\n"),
            ("third.slg", "pub fn three() -> Int = 3;\n"),
            ("main.slg", "use third;\n{}\n"),
        ],
        decl: "main.A",
        right: "pub type A = Int;",
        wrong: "use other;\npub type A = other.B where self > 0;",
        said: "`use` goes in a circle",
    },
    Circle {
        name: "asked_from_another_module",
        files: &[
            ("other.slg", "use main;\nfn h(n: main.A) -> main.A = n;\nfn k(n: main.A) -> main.A = h(n);\n"),
            ("main.slg", "{}\n"),
        ],
        decl: "main.A",
        right: "pub type A = Int;",
        wrong: "pub type A = A where self > 0;",
        said: "`A` needs itself",
    },
];

impl Circle {
    /// The program with `decl` in its place, in a folder of its own.
    fn write(&self, by: &str, decl: &str) -> PathBuf {
        let files: Vec<_> = self.files.iter().map(|(path, text)| (*path, text.replace("{}", decl))).collect();
        write(&format!("{by}-{}", self.name), &files)
    }

    /// The file that the declaration is in, and its text with it.
    fn file(&self, decl: &str) -> (&'static str, String) {
        let (path, text) = self.files.iter().find(|(_, text)| text.contains("{}")).unwrap();
        (path, text.replace("{}", decl))
    }

    /// The edits that put the wrong declaration in the place of the right one.
    fn edits(&self) -> String {
        let module = self.decl.split('.').next().unwrap();
        let out = Object::new().set("op", "remove").set("target", self.decl);
        let into = Object::new().set("op", "add").set("target", module).set("with", self.wrong);
        Json::from(Object::new().set("edits", Json::from_iter([out, into]))).to_string()
    }
}

fn write(name: &str, files: &[(&str, String)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("circles-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (path, text) in files {
        std::fs::write(dir.join(path), text).unwrap();
    }
    dir
}

/// The command with a second of a processor and 1 GiB of addresses, most of which it reserves for the stacks of its
/// threads.
fn bounded(args: &[&str]) -> Command {
    let mut command = Command::new("sh");
    let limits = "ulimit -c 0 && ulimit -t 1 && ulimit -v 1048576 && exec \"$0\" \"$@\"";
    command.args(["-c", limits, env!("CARGO_BIN_EXE_spec-lang")]).args(args);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

/// What the command says to `input`.
fn said(args: &[&str], input: &str) -> String {
    let mut child = bounded(args).spawn().unwrap();
    // One that was ended does not read to the end.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let out = child.wait_with_output().unwrap();
    let said = String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap();
    // One that a signal ended has no code.
    assert!(out.status.code().is_some_and(|code| code <= 1), "{args:?}: {}\n{said}", out.status);
    said
}

/// A language server and the editor that asks it.
struct Editor {
    dir: PathBuf,
    server: Child,
    from: Receiver<Json>,
    next: usize,
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

impl Editor {
    /// One that has opened a file.
    fn on(dir: PathBuf, path: &str) -> Editor {
        let mut server = bounded(&["lsp"]).stderr(Stdio::null()).spawn().unwrap();
        let (to, from) = channel();
        let mut output = BufReader::new(server.stdout.take().unwrap());
        std::thread::spawn(move || {
            while let Some(message) = message(&mut output) {
                if to.send(message).is_err() {
                    return;
                }
            }
        });
        let uri = format!("file://{}", dir.display());
        let text = std::fs::read_to_string(dir.join(path)).unwrap();
        let mut editor = Editor { dir, server, from, next: 0 };
        editor.ask("initialize", Object::new().set("rootUri", uri).set("capabilities", Object::new()));
        editor.tell("initialized", Object::new());
        let doc = editor.document(path).set("languageId", "slg").set("version", 1).set("text", text);
        editor.tell("textDocument/didOpen", Object::new().set("textDocument", doc));
        editor
    }

    fn document(&self, path: &str) -> Object {
        Object::new().set("uri", format!("file://{}", self.dir.join(path).display()))
    }

    fn send(&mut self, message: Object) {
        let message = Json::from(message.set("jsonrpc", "2.0")).to_string();
        let framed = format!("Content-Length: {}\r\n\r\n{message}", message.len());
        // One that was ended reads nothing: what is asked next says so.
        let _ = self.server.stdin.as_mut().unwrap().write_all(framed.as_bytes());
    }

    fn tell(&mut self, method: &str, params: Object) {
        self.send(Object::new().set("method", method).set("params", params));
    }

    /// The answer, a result or an error.
    fn ask(&mut self, method: &str, params: Object) -> Json {
        self.next += 1;
        let id = Json::from(self.next);
        self.send(Object::new().set("id", self.next).set("method", method).set("params", params));
        self.until(method, |m| m.get("id") == Some(&id) && m.get("method").is_none())
    }

    fn until(&mut self, what: &str, is_it: impl Fn(&Json) -> bool) -> Json {
        let mut before = Vec::new();
        loop {
            match self.from.recv_timeout(Duration::from_secs(60)) {
                Ok(message) if is_it(&message) => return message,
                Ok(message) => before.push(message.to_string()),
                Err(why) => panic!("{}: no {what:?} ({why}) after {before:#?}", self.dir.display()),
            }
        }
    }
}

/// The next message of a server; `None` at the end.
fn message(from: &mut impl BufRead) -> Option<Json> {
    let mut line = String::new();
    from.read_line(&mut line).ok()?;
    let mut text = vec![0; line.strip_prefix("Content-Length: ")?.trim_end().parse().ok()?];
    from.read_line(&mut line).ok()?;
    from.read_exact(&mut text).ok()?;
    Json::parse(std::str::from_utf8(&text).ok()?).ok()
}

#[test]
fn a_check_tells_it() {
    for circle in CIRCLES {
        for (decl, wrong) in [(circle.right, 0), (circle.wrong, 1)] {
            let dir = circle.write("test", decl);
            let said = said(&["test", dir.to_str().unwrap(), "--no-cache", "--jobs", "1"], "");
            // Once, and nothing of what follows from it.
            assert_eq!(said.matches("error[").count(), wrong, "{}: {said}", circle.name);
            assert_eq!(said.matches(circle.said).count(), wrong, "{}: {said}", circle.name);
        }
    }
}

#[test]
fn an_edit_that_would_write_it_is_refused() {
    for circle in CIRCLES {
        let dir = circle.write("edit", circle.right);
        let args = ["edit", dir.to_str().unwrap(), "-", "--no-cache", "--jobs", "1"];
        let said = said(&args, &circle.edits());
        assert!(said.contains(circle.said), "{}: {said}", circle.name);
        let (path, text) = circle.file(circle.right);
        assert_eq!(std::fs::read_to_string(dir.join(path)).unwrap(), text, "{}: {said}", circle.name);
    }
}

#[test]
fn an_editor_shows_it_while_it_is_typed() {
    for circle in CIRCLES {
        let (path, text) = circle.file(circle.wrong);
        let mut editor = Editor::on(circle.write("lsp", circle.right), path);
        let doc = editor.document(path);
        let of_doc = Object::new().set("textDocument", doc.clone());
        assert!(editor.ask("textDocument/codeLens", of_doc.clone()).get("result").is_some(), "{}", circle.name);

        let changes = Json::from_iter([Object::new().set("text", text)]);
        let changed = Object::new().set("textDocument", doc.set("version", 2)).set("contentChanges", changes);
        editor.tell("textDocument/didChange", changed);
        let is_shown = |m: &Json| {
            let method = m.get("method").and_then(Json::as_str);
            method == Some("textDocument/publishDiagnostics") && m.to_string().contains(circle.said)
        };
        editor.until(circle.said, is_shown);
        assert!(editor.ask("textDocument/codeLens", of_doc).get("result").is_some(), "{}", circle.name);
    }
}

/// Nobody has written a circle here: the new name is one that the type itself is made of.
#[test]
fn a_new_name_that_closes_it_is_refused() {
    let text = "fn g(n: Size) -> Size = n;\nfn f(n: Size) -> Size = g(n);\ntype Size = Int where 0 <= self;\n";
    let dir = write("rename", &[("main.slg", text.to_string())]);
    let at = dir.to_str().unwrap();
    let said = said(&["edit", at, "--rename", "main.Size", "--to", "Int", "--no-cache", "--jobs", "1"], "");
    assert!(said.contains("`Int` needs itself"), "{said}");
    assert_eq!(std::fs::read_to_string(dir.join("main.slg")).unwrap(), text);

    let mut editor = Editor::on(dir, "main.slg");
    let at = Object::new().set("line", 2).set("character", 6);
    let asked = Object::new().set("textDocument", editor.document("main.slg")).set("position", at);
    let said = editor.ask("textDocument/rename", asked.set("newName", "Int"));
    assert!(said.get("error").is_some_and(|e| e.to_string().contains("`Int` needs itself")), "{said}");
}
