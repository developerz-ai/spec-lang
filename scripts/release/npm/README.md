# spec-lang

A programming language for AI authors: the AI writes logic and tests, the interpreter runs them at once, the compiler prints
the software as Rust, TypeScript, Ruby or C++.

```bash
bunx <name> init hello   # or npx
cd hello
bunx <name> test
```

In a project, `npm install --save-dev <name>` puts it there as the command `spec-lang`: `npx spec-lang test`.

This package starts the program of your machine, which comes as an optional dependency: Linux and macOS on x64 and arm64,
Windows on x64. Nothing runs at installation. Node takes some 40 milliseconds to start it each time: for daily work put
the program itself on your `PATH`, [as the repository says](https://github.com/developerz-ai/spec-lang#try-it).
