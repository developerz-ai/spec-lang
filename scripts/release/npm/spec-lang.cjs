#!/usr/bin/env node
// Starts the `spec-lang` of this machine: one of the optional dependencies of this package, whose names begin with its own. The
// others are not installed.
const { spawn } = require("node:child_process");
const { constants } = require("node:os");
const { name } = require("./package.json");

// Windows on arm64 runs x86-64.
const machine = process.platform === "win32" ? "win32-x64" : `${process.platform}-${process.arch}`;
const file = process.platform === "win32" ? "spec-lang.exe" : "spec-lang";

let binary;
try {
  binary = require.resolve(`${name}-${machine}/${file}`);
} catch {
  console.error(`error: ${name}-${machine} is not installed. Either there is no spec-lang for this machine, or optional
dependencies were left out: install again with them (npm install --include=optional). The other ways to install:
https://github.com/developerz-ai/spec-lang#try-it`);
  process.exit(1);
}

const child = spawn(binary, process.argv.slice(2), { stdio: "inherit" });
// What ends this ends the program too: a language server must not outlive its editor.
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, () => child.kill(signal));
child.on("error", (e) => {
  console.error(`error: ${binary} does not start: ${e.message}`);
  process.exit(1);
});
child.on("exit", (code, signal) => process.exit(signal ? 128 + constants.signals[signal] : code));
