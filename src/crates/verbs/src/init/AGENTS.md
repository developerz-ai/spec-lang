# A spec-lang program

Rules, laws and tests are the source; `spec-lang build` prints the software from them. Change the source by name, and let the reply say what still holds.

| To | Do |
|---|---|
| learn the language | `spec-lang explain language`: all of it in ten small programs. `spec-lang explain <word or code>`: one word, or one code of a message |
| see what there is | `spec-lang view`: every declaration, a line each |
| read one, what names it and which checks reach it | `spec-lang view {decl}` |
| give it another name, everywhere | `spec-lang edit --rename {decl} --to {other}` |
| change a statement, a note, a case; add or take out a declaration | `spec-lang help edit` has each with an example |
| run every case, test and law | `spec-lang test` |
| ask which mistake no check would notice | `spec-lang test --mutate {decl}` |
| use these as tools | `spec-lang mcp`, a server of the Model Context Protocol on standard input and output |

A file is a module, called by its path. `spec-lang.lock` says that this directory is the project and is written by the tool alone. Printed code lies in `out/` and is never edited.
