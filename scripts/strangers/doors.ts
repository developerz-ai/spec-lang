// What a server owes whoever knocks: the app of src/corpus/app-seats, in which nothing waits. libs/http/README.md says it.
import { MARKS } from "./secrets.ts";
import { Server } from "./server.ts";

type Is = (name: string, got: unknown, want: unknown) => void;

/** What is sent for a parameter of the type `Plain | Big(n: Int)`, and whether it is one. */
const KINDS: readonly (readonly [json: string, isOne: boolean])[] = [
  ['"Plain"', true],
  ['{"Big":{"n":2}}', true],
  ['{"Plain":1}', false],
  ['{"Plain":null}', false],
  ['{"Plain":[]}', false],
  ['{"Plain":{}}', false],
  ['"Big"', false],
  ['{"Big":1}', false],
  ['{"Big":null}', false],
  ['{"Big":[]}', false],
  ['{"Big":{"n":2},"Plain":1}', false],
  ["{}", false],
  ["[]", false],
  ["1", false],
  ["true", false],
];

/** Other values that one language may read otherwise, and what is said of one that is none. */
const VALUES: readonly (readonly [name: string, json: string, why: string | undefined])[] = [
  ["byte", "0", undefined],
  ["byte", "255", undefined],
  ["byte", "256", "expected u8"],
  ["byte", "true", "expected u8"],
  ["bytes", "[0,1,255]", undefined],
  ["at", '"170141183460469231731687303715884105727"', undefined],
  ["at", '"170141183460469231731687303715884105728"', "expected Time"],
  ["at", '"-170141183460469231731687303715884105728"', undefined],
  ["at", '"-170141183460469231731687303715884105729"', "expected Time"],
  ["at", '"01"', "expected Time"],
];

/** A refusal with its sentence as JSON writes it, one whose sentence stops, and one with nothing to say. */
const REFUSED: readonly (readonly [name: string, body: string, answer: string])[] = [
  [
    "with a sentence",
    '{"words":"a\\nb\\u001b"}',
    '{"error":"Said","data":{"words":"a\\u000ab\\u001b"},"why":"nobody says a\\u000ab\\u001b"}',
  ],
  ["with one of a number", '{"among":2}', '{"error":"Shared","data":{"cents":7,"among":2},"why":"each has 3"}'],
  ["whose sentence stops", '{"among":0}', '{"error":"Shared","data":{"cents":7,"among":0}}'],
  ["whose sentence is empty", "{}", '{"error":"Silent"}'],
];

/** Who asks for a seat, and what the log says of it: the status, and whose key it was, also where the rest is wrong. */
const ASKING: readonly (readonly [path: string, key: string, status: number, by: number | null])[] = [
  ["/seats/7", "k1", 204, 1],
  ["/seats/7", "k2", 409, 2],
  ["/seats/99", "k2", 400, 2],
  ["/seats/8", "k3", 401, null],
];

/** What a body says that it is, and whether it is taken: with spaces and tabs, and nothing else, between its parts. */
const TYPES: readonly (readonly [type: string, isJson: boolean])[] = [
  ["application/json", true],
  ['Application/JSON\t; charset = "UTF-8"', true],
  ["application/json;", false],
  ['application/json; charset="utf-8', false],
  ['application/json; charset=utf-8"', false],
  ["application/json; charset=latin1", false],
  ["application/json\xa0", false],
];

/** A secret in every place of a request, and what is answered. */
const JSON_TYPE = { "Content-Type": "application/json" };
const JSON_HEAD = "Content-Type: application/json\r\n";
const { bearer, body, cookie, header, path, query } = MARKS;
const SECRETS: readonly (readonly [name: string, path: string, asked: RequestInit, status: number])[] = [
  ["a bearer that nobody has", "/seats", { headers: { Authorization: `Bearer ${bearer}` } }, 401],
  ["a cookie that nobody has", "/seats", { headers: { Cookie: `key=${cookie}` } }, 401],
  ["a header that nobody has", "/seats", { headers: { "X-Key": header } }, 401],
  ["a path and a query", `/say/${path}?tags=${query}`, {}, 200],
  ["a query that is no number", `/say/${path}?n=${query}`, {}, 400],
  ["a query that nobody asked for", `/say/${path}?${query}=1`, {}, 400],
  ["a path that is not there", `/${path}?${query}`, {}, 404],
  ["a path that is no UTF-8", `/say/${path}%ff`, {}, 400],
  ["a body", "/echo", { method: "POST", headers: JSON_TYPE, body: `{"t":"${body}"}` }, 200],
  ["a body of another type", "/echo", { method: "POST", headers: JSON_TYPE, body: `{"n":"${body}"}` }, 400],
  ["a body with a name that nobody asked for", "/echo", { method: "POST", headers: JSON_TYPE, body: `{"${body}":1}` }, 400],
  ["a body that ends early", "/echo", { method: "POST", headers: JSON_TYPE, body: `{"t":"${body}` }, 400],
  ["a body that is no JSON", "/echo", { method: "POST", headers: { "Content-Type": body }, body }, 415],
  ["a page of another site", "/echo", { method: "POST", headers: { ...JSON_TYPE, Origin: `https://${header}` }, body }, 403],
];

export async function doors(program: string, work: string): Promise<{ all: number; wrong: string[] }> {
  const wrong: string[] = [];
  let all = 0;
  const is: Is = (name, got, want) => {
    all++;
    if (!Bun.deepEquals(got, want)) wrong.push(`${name}: ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
  };
  const server = await new Server(program, work).opens();
  const nothing = {
    n: null,
    t: null,
    b: null,
    xs: null,
    set: null,
    map: null,
    row: null,
    kind: null,
    at: null,
    small: null,
    byte: null,
    bytes: null,
  };
  for (const [json, isOne] of KINDS) {
    const said = JSON.stringify({ ...nothing, kind: JSON.parse(json) });
    const why = '400 {"error":"BadRequest","parameter":"kind","why":"expected Kind"}';
    is(`the kind ${json}`, await server.post("/echo", `{"kind":${json}}`), isOne ? `200 ${said}` : why);
  }
  for (const [name, json, why] of VALUES) {
    const said = JSON.stringify({ ...nothing, [name]: JSON.parse(json) });
    const no = `400 {"error":"BadRequest","parameter":"${name}","why":"${why}"}`;
    is(`the ${name} ${json}`, await server.post("/echo", `{"${name}":${json}}`), why === undefined ? `200 ${said}` : no);
  }
  for (const [type, isJson] of TYPES) {
    const head = `POST /echo HTTP/1.1\r\nHost: a\r\nConnection: close\r\nContent-Length: 2\r\nContent-Type: ${type}\r\n\r\n`;
    const answer = await server.hears(Buffer.from(`${head}{}`, "latin1"));
    is(`a body of the type ${type}`, Number.parseInt(answer, 10), isJson ? 200 : 415);
  }
  for (const [name, body, answer] of REFUSED) is(`a refusal ${name}`, await server.post("/refuse", body), `409 ${answer}`);
  is("a text", await server.post("/texts", '{"t":"a"}'), "200 1");
  is("a line that changes nothing in the store", await server.post("/hear", '{"t":"b"}'), "204 ");
  is("its store", server.store(), '{"version":1,"seats":[],"texts":["a"],"keys":[["k1",1],["k2",2]]}\n');
  for (const [name, path, asked, status] of SECRETS) is(`${name}: its status`, Number.parseInt(await server.ask(path, asked), 10), status);
  await server.leaves(`POST /texts HTTP/1.1\r\nHost: a\r\n${JSON_HEAD}Content-Length: 100\r\n\r\n{"t":"`);
  is("who leaves in the middle of a body is no error of the server", /"status":500|E-RUNTIME/.test(server.said), false);
  is("a call that stops", await server.post("/promise", '{"t":"c","most":1}'), '500 {"error":"Stopped"}');
  is("nothing of it was", server.store(), '{"version":1,"seats":[],"texts":["a"],"keys":[["k1",1],["k2",2]]}\n');
  server.hinder(true);
  is("a text that nobody can write down", await server.post("/texts", `{"t":"${MARKS.body}"}`), '503 {"error":"Contended"}');
  server.hinder(false);
  is("the next", await server.post("/texts", '{"t":"d"}'), "200 2");
  const other = await server.taken();
  is("a call while another process has the store", await server.post("/texts", '{"t":"e"}'), '503 {"error":"Contended"}');
  is("a question then", await server.ask("/texts", {}), '200 ["a","d"]');
  await other.letGo();
  for (const [path, key] of ASKING) await server.ask(path, { method: "POST", headers: { "X-Key": key } });
  const { code, out } = await server.ends();
  is("its end", code, 0);
  const lines = server.said.trimEnd().split("\n").slice(-ASKING.length);
  const asking = lines.map((line) => JSON.parse(line) as { status: number; by?: number });
  is(
    "who asks, by the lines of the log",
    asking.map(({ status, by }) => [status, by ?? null]),
    ASKING.map(([, , ...says]) => says),
  );
  is("its lines", out, "1: a\nheard b\n2: d\n");
  is("every file is its owner's alone", server.open(), []);
  for (const leak of await server.leaks()) is(`a secret is written down: ${leak}`, true, false);

  const shut = await new Server(program, work).opens();
  shut.may(3);
  is("a call where nobody may list the folder", await shut.post("/texts", '{"t":"a"}'), "200 1");
  shut.may(7);
  is("the end of one whose folder nobody may list", (await shut.ends()).code, 0);
  shut.forgets();
  shut.may(5);
  const full = await new Server(program, work, shut.dir).opens();
  if (shut.isShut())
    is("a server begins where its folder takes no file", await full.post("/texts", '{"t":"a"}'), '503 {"error":"Contended"}');
  else console.error("not asked, for root may write anywhere: a server begins where its folder takes no file");
  shut.may(7);
  is("and writes when it takes one", await full.post("/texts", '{"t":"a"}'), "200 1");
  is("its end", (await full.ends()).code, 0);

  // What fell due while it was away is done before anybody asks, and that takes the store.
  const first = await full.taken();
  const waits = new Server(program, work, full.dir);
  const opens = waits.opens();
  await Bun.sleep(2_000);
  is("a server listens while another process has the store", waits.url, "");
  await first.letGo();
  await opens;
  is("and when it has let go", await waits.ask("/texts", {}), '200 ["a"]');
  is("the end of one that waited", (await waits.ends()).code, 0);
  const second = await full.taken();
  const told = new Server(program, work, full.dir);
  const never = told.opens().then(
    () => "it listens",
    () => "it ended",
  );
  await Bun.sleep(2_000);
  is("one that is told to end while it waits", (await told.ends()).code, 0);
  is("has never listened", await never, "it ended");
  await second.letGo();

  const unread = await new Server(program, work).opens(true);
  for (const n of [1, 2]) is(`${n}, when nobody reads its log`, await unread.post("/texts", '{"t":"a"}'), `200 ${n}`);
  is("the end of one whose log nobody reads", (await unread.ends()).code, 0);

  // Some are killed after the write, or before it: then there is no half.
  let halves: string[] = [];
  let dir: string | undefined;
  for (let i = 0; halves.length === 0 && i < 30; i++) {
    const dies = await new Server(program, work, dir).opens();
    dir = dies.dir;
    await dies.diesWriting("/texts", `{"t":"${"a".repeat(500_000)}"}`);
    halves = dies.halves();
  }
  is("one that is killed in the middle of a write leaves half a store", halves.length, 1);
  const after = await new Server(program, work, dir).opens();
  is("the next one writes", Number.parseInt(await after.post("/texts", '{"t":"b"}'), 10), 200);
  is("and nothing of the half is left", after.halves(), []);
  // Another process waits for the store while a call is written, so it is there before what was said is taken out. A store
  // of 8 MB takes the time that it needs to come.
  for (let i = 0; i < 8; i++) await after.post("/texts", `{"t":"${"a".repeat(1_000_000)}"}`);
  let waited = 0;
  for (let i = 0; i < 10; i++) {
    const answer = after.post("/texts", '{"t":"c"}');
    await after.writes();
    const other = await after.taken();
    const began = performance.now();
    await after.ask("/say/a", {});
    waited = Math.max(waited, performance.now() - began);
    await other.letGo();
    is(`a call while another process comes to the store, ${i}`, Number.parseInt(await answer, 10), 200);
  }
  is(`a question waits for no other process, not for ${Math.round(waited)} ms`, waited < 5_000, true);
  is("its end", (await after.ends()).code, 0);
  return { all, wrong };
}
