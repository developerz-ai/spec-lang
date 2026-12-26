import { expect, it } from "bun:test";
import { endOf } from "./process.ts";

it("one that has to end is waited for, and killed when it goes on", async () => {
  expect(await endOf(Bun.spawn(["sh", "-c", "exit 3"]), "it", 60)).toBe(3);
  const goesOn = Bun.spawn(["sleep", "60"]);
  expect(endOf(goesOn, "the app", 0.1)).rejects.toThrow("the app goes on for 0.1 s where it has to end");
  await goesOn.exited;
  expect(goesOn.signalCode).toBe("SIGKILL");
});
