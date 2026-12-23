# `fs`

The files of whoever runs the program. `use fs;` gives one effect, `fs.read`, and what stands for it in tests.

| Word | Is | Means |
|---|---|---|
| `Path` | `Text` | a file, from the working directory or a whole path |
| `fs.read(file) -> Text` | an operation, called in a `task` | the whole file as UTF-8. `Missing` where there is none, `Unreadable` where there is one and it gives no text |
| `Files(Map("a.log" -> "x"))` | a pretend, for `@given` | these files are there and no other. A test that names none finds none |
| `Locked("no right to it")` | a pretend, for `@given` | every file is there and none can be read |

```slg
use fs;

@uses(fs.read)
task first_line(file: Path) -> Text = {
  return fs.read(file).split("\n")[0];
}

@given(Files(Map("a.log" -> "one\ntwo")))
test the_first = {
  first_line("a.log") -> "one";
  first_line("b.log") -> fail Missing;
}
```

## Limits

- No runtime: a program with this library is checked and tested, and a build of it is refused (`E-UNSUPPORTED`).
- Only reading, and only a whole file at once. Writing, folders, and a file larger than memory have no word here.
- Any text is a `Path`. What a name with `..` or a link in it may reach is not decided.
