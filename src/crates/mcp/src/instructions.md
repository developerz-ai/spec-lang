A spec-lang program is rules, states, laws and tests; other languages are printed from it. Work in small steps:
1. `view` with `as: "pseudo"` for the whole program, with `decl` for one declaration: its source, its handle, what leans on it.
2. `edit` by name, never by writing the files. One reply says whether the program still checks, what each check that the edit can affect found, and the new text. Read `diagnostics`: they carry the counterexample and, where it is known, the fix.
3. Give `session` a name to make several edits before anything is written: `undo` takes the last ones back, `write: true` puts all of them on disk. Without it an edit that checks is written at once.
A red check is news, not a failure: either the change or the check is wrong. `test` runs every check; what did not change comes from the cache.
