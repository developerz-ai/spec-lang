// What takes too long for each change, and is asked once a week (.github/workflows/hunt.yml): a reader who takes an answer
// slowly, and a thousand who hold back the end of what they send. The app is src/corpus/app-seats.
import { connect, type Socket } from "node:net";
import { Server } from "./server.ts";

const MIB = 1024 * 1024;

/** An answer of 12 MB, of which so many bytes are taken in a second: longer than a server waits for one who takes nothing. */
const [TEXTS, TEXT, BYTES_A_SECOND] = [12, 1_000_000, 400_000];

/** So many send a body of 1 MiB. */
const HELD = 1_000;
/** The README's numbers are 1,061 to 1,423 MiB: this leaves room for a busy day, and none for a second copy. */
const MOST_MIB = 1_700;
/** With less than this it was not asked. Bun leaves much of it with the system, and has some 350. */
const LEAST_MIB = 200;
/** So many of them have to be told what is wrong with their body: of whoever hears nothing nobody knows that it was read. */
const LEAST_TOLD = 20;
/** So long some of them may take to come. */
const COMES_MS = 60_000;

const HEAD = "POST /echo HTTP/1.1\r\nHost: a\r\nContent-Type: application/json\r\n";

/** The same body in every form that has one, after the head. A name that nobody asked for, so that the answer is short. */
function forms(): [name: string, says: Buffer][] {
  const body = `{"zz":"${"a".repeat(MIB - 9)}"}`;
  const pieces = Array.from({ length: 1024 }, (_, i) => `400\r\n${body.slice(i * 1024, (i + 1) * 1024)}\r\n`);
  return [
    ["with its length", Buffer.from(`${HEAD}Content-Length: ${MIB}\r\n\r\n${body}`)],
    ["in one chunk", Buffer.from(`${HEAD}Transfer-Encoding: chunked\r\n\r\n100000\r\n${body}\r\n0\r\n\r\n`)],
    ["in 1,024 chunks", Buffer.from(`${HEAD}Transfer-Encoding: chunked\r\n\r\n${pieces.join("")}0\r\n\r\n`)],
  ];
}

/** The status that each of them hears who sends all but the last byte and then waits for the others; "" for none. */
async function holds(server: Server, says: Buffer): Promise<string[]> {
  const all: Socket[] = [];
  const heard: Promise<string>[] = [];
  const sent = Array.from({ length: HELD }, () => {
    const { promise, resolve } = Promise.withResolvers<void>();
    const socket = connect({ host: "127.0.0.1", port: server.port }, () => socket.write(says.subarray(0, -1), () => resolve()));
    heard.push(
      new Promise((says) => {
        socket.once("data", (bytes) => says(bytes.toString("latin1", 9, 12)));
        socket.on("error", () => resolve()).on("close", () => says(""));
      }),
    );
    all.push(socket);
    return promise;
  });
  await Promise.race([Promise.all(sent), Bun.sleep(COMES_MS)]);
  for (const socket of all) socket.write(says.subarray(-1));
  const statuses = await Promise.all(heard.map((one) => Promise.race([one, Bun.sleep(COMES_MS).then(() => "none")])));
  for (const socket of all) socket.destroy();
  return statuses;
}

export async function long(program: string, work: string): Promise<{ all: number; wrong: string[] }> {
  const wrong: string[] = [];
  let all = 0;
  const is = (name: string, got: unknown, want: unknown) => {
    all++;
    if (!Bun.deepEquals(got, want)) wrong.push(`${name}: ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
  };
  const server = await new Server(program, work).opens();
  for (let i = 0; i < TEXTS; i++) await server.post("/texts", `{"t":"${"a".repeat(TEXT)}"}`);
  const limit = ["--limit-rate", String(BYTES_A_SECOND), "--silent", "--output", "/dev/null"];
  const asks = [...limit, "--write-out", "%{http_code} %{size_download} %{exitcode} %{time_total}", `${server.url}/texts`];
  const curl = Bun.spawn(["curl", ...asks], { stdout: "pipe" });
  const [status, size, code, seconds] = (await new Response(curl.stdout).text()).split(" ").map(Number);
  const whole = TEXTS * (TEXT + 3) + 1;
  is("an answer that is taken slowly comes whole", [status, size, code], [200, whole, 0]);
  is(`and it was taken slowly, in ${seconds} s`, (seconds ?? 0) > (0.8 * whole) / BYTES_A_SECOND, true);
  is("the end of who waited for it", (await server.ends()).code, 0);

  for (const [name, says] of forms()) {
    const other = await new Server(program, work).opens();
    const statuses = await holds(other, says);
    const heard = Map.groupBy(statuses, (status) => status);
    const told = heard.get("400")?.length ?? 0;
    const mib = other.mostMib();
    // On a slow machine many come too late, and their connection ends without a word: that is a limit of time. But enough of
    // them were held, and heard: the fewest were 108, from Ruby, on a machine with twice as much to do as it can.
    is(`${name}: ${mib} MiB, so there was something to hold`, mib > LEAST_MIB, true);
    is(`${name}: ${mib} MiB for ${HELD} bodies are less than ${MOST_MIB}`, mib < MOST_MIB, true);
    is(`${name}: ${told} of ${HELD} were told, so their bodies were read`, told >= LEAST_TOLD, true);
    is(`${name}: it is there still`, await other.ask("/say/a", {}), '200 ["a","none"]');
    is(`${name}: its end`, (await other.ends()).code, 0);
    const words = [...heard].map(([status, those]) => `${those.length} heard ${status || "nothing"}`).join(", ");
    console.log(`  ${name}: ${mib} MiB at most, of ${HELD} ${words}`);
  }
  return { all, wrong };
}
