# A spec-lang program

Rules, laws and tests are the source; `spec-lang build` prints the software from them. Change the source by name, and let the reply say what still holds.

| To | Do |
|---|---|
| read a declaration, what names it and which checks reach it | `spec-lang view level.up` |
| change it: a declaration, a statement, a note, a case | `spec-lang edit --replace level.up --at 'guard[0]' --with 'level < 10 else Top'` |
| give something another name, everywhere | `spec-lang edit --rename level.up --to raise` |
| run every case, test and law | `spec-lang test` |
| use these as tools | `spec-lang mcp`, a server of the Model Context Protocol on standard input and output |

`level.slg` is an example: read it, then replace it. A file is a module, called by its path. `spec-lang.lock` says that this directory is the project and is written by the tool alone.
