// One interpreter in its own thread. It answers one question at a time, and keeps the last program open between them.

import { Interpreter } from "./interpreter.ts";
import type { Source } from "./protocol.ts";

export type Ask =
  | { do: "open" }
  | { do: "run"; unit: number; traces: number }
  | { do: "replay"; unit: number }
  | { do: "mends"; unit: number }
  | { do: "breaks" }
  | { do: "try"; edit: number };

/** A question about a program. Two jobs with the same `program` number hold the same files. */
export type Job = { id: number; program: number; files: Source[]; ask: Ask };

/** `stopped`: the interpreter trapped (it ran out of stack or memory) and this thread is of no more use. */
export type Answer = { id: number; answer: unknown } | { id: number; stopped: string };

export type ToWorker = { boot: WebAssembly.Module } | { job: Job };

export function serve(post: (answer: Answer) => void): (message: ToWorker) => Promise<void> {
  let starting: Promise<Interpreter> | undefined;
  let open = -1;
  return async (message) => {
    if ("boot" in message) {
      starting = Interpreter.start(message.boot);
      return;
    }
    const { id, program, files, ask } = message.job;
    try {
      if (!starting) throw new Error("the worker was asked before it was given the interpreter");
      const interpreter = await starting;
      const opened = ask.do === "open" || open !== program ? interpreter.open(files) : null;
      open = program;
      post({ id, answer: answer(interpreter, ask, opened) });
    } catch (error) {
      post({ id, stopped: String(error) });
    }
  };
}

function answer(interpreter: Interpreter, ask: Ask, opened: unknown): unknown {
  switch (ask.do) {
    case "open":
      return opened;
    case "run":
      return interpreter.run(ask.unit, ask.traces);
    case "replay":
      return interpreter.replay(ask.unit);
    case "mends":
      return interpreter.mends(ask.unit);
    case "breaks":
      return interpreter.breaks();
    case "try":
      return interpreter.tried(ask.edit);
  }
}
