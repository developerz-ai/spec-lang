# 012 A kind is a template

**Status:** accepted, 2026-12-22. Built: kinds of libraries and of a program's own modules, on the engine, the LIR evaluator and four printers; the library [`errors`](../../libs/errors/README.md) is written with one. Built since: a type and a state of one name, copies per item of a list, notes with children, kinds and notes of others in a template. Not built: a `handler` in a template, type parameters of a part, `view --as expanded`.

**Decision.** The children of a `kind` are the declarations that a use of it stands for, written in the grammar of any module: `kind error(data: List[Field]) -> Text { pub type this(data); pub fn cause(data) -> Text = body; }`. Its header mirrors a use. `this`, the data, `body` and the arguments of the use's notes stand in the template by name; `given(note)` and `path(this)` are known when a use is opened, and an `if` on what is known keeps one branch. Nothing else is computed. A name means what it means in the file it is written in.

**Why.** Whoever writes a kind writes what they would have written without it, and whoever reads one reads declarations. The parser checks a template before anything runs. It ends because there is nothing in it that could go on, so no engine and no limit is needed to load a library, and the size of the result is that of the template and the use.

**Rejected.** *A function from a declaration to a list of declarations*, `kind entity(..) -> List[Decl] = expand_entity`: a declaration as a value is nested constructors, which is what a model writes worst; loading a program would need the engine, and the engine a loaded program. *Text with holes*, as code generators have it: no name knows where it belongs, and an error points into text nobody wrote. *Names made unique by a counter*: a part would be called otherwise after an edit elsewhere; a part is `Taken.status`, by its role.

**Cost accepted.** A kind that needs a computation, a table built from a grammar for one, has no form here and is a meaning of the toolchain (`foreign expand`) or is not a kind. A template is checked at each use, not once. A template and a use of it do not see each other's locals, so both may have one name; a parameter that both name is `E-NAME-AMBIG`.

**Revisit when** a library needs a second meaning of the toolchain that serves only itself.

**Not claimed.** That a use costs fewer tokens than what it stands for in a real program; that is measured per library.
