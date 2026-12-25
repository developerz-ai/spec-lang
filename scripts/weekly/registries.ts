// Whether the tables of libs/http/contract.slg, which say what host everybody reaches, are still what IANA's registries say.
// They are written by hand from them, and a network that is given out or kept later is wrong here until somebody looks.
// The hunt asks it once a week (.github/workflows/hunt.yml). Exit 0 when nothing differs, 1 when something does, 2 when it
// could not be asked: a registry that does not answer, or answers with something else, is never one that agrees.
// Usage: bun scripts/weekly/registries.ts [directory with the lists, instead of iana.org]
import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { ROOT } from "../lib/files.ts";

const FROM = "https://www.iana.org/assignments/";
const LISTS = {
  names: { at: "special-use-domain-names/special-use-domain.csv", begins: ["Name"] },
  kept4: { at: "iana-ipv4-special-registry/iana-ipv4-special-registry-1.csv", begins: ["Address Block"] },
  given6: { at: "ipv6-unicast-address-assignments/ipv6-unicast-address-assignments.csv", begins: ["Prefix", "Designation"] },
  kept6: { at: "iana-ipv6-special-registry/iana-ipv6-special-registry-1.csv", begins: ["Address Block"] },
} as const;
export type Lists = Record<keyof typeof LISTS, string>;

/** Those for many at once stand in the registry of all of IPv4, not in that of the special ones. */
const MULTICAST = "224.0.0.0/4";
/** Given to IANA itself, for the special ones in it, and a way to put an IPv4 address into one. */
const NOBODYS = ["IANA", "6to4"];
/** Names that are kept so that texts can speak of them: they lead nowhere, and nobody reaches anything by them. */
const EXAMPLES = /^example(\.(com|net|org))?$/;

/** Rows of a CSV file: a field in quotes may hold commas, doubled quotes and ends of lines. */
export function rows(text: string): string[][] {
  const out: string[][] = [];
  let row: string[] = [];
  for (const [, quoted, plain, end] of text.matchAll(/(?:"((?:[^"]|"")*)"|([^,\r\n"]*))(,|\r?\n|$)/g)) {
    row.push(quoted?.replaceAll('""', '"') ?? plain ?? "");
    if (end === ",") continue;
    if (row.length > 1 || row[0] !== "") out.push(row);
    row = [];
  }
  return out;
}

/** The rows behind the header, which has to be the one that is expected, and there have to be some. */
function listed(name: keyof typeof LISTS, text: string): string[][] {
  const [header = [], ...rest] = rows(text);
  const { begins, at } = LISTS[name];
  if (!begins.every((field, i) => header[i] === field)) throw new Error(`${at} begins with ${JSON.stringify(header.slice(0, 3))}`);
  if (rest.length === 0) throw new Error(`${at} has no row`);
  return rest;
}

/** A network as its first address and the one behind its last, of 32 or 128 bits. */
export type Net = { first: bigint; end: bigint; text: string };

export function net(text: string): Net {
  const [address = "", length] = text.split("/");
  const bits = address.includes(":") ? 128 : 32;
  const size = Number(length);
  if (length === undefined || !Number.isInteger(size) || size < 0 || size > bits) throw new Error(`no network: ${text}`);
  const first = bits === 32 ? number(address.split("."), 256, 4, text) : number(groups(address, text), 65536, 8, text);
  return { first, end: first + (1n << BigInt(bits - size)), text };
}

function number(parts: string[], base: number, count: number, text: string): bigint {
  const values = parts.map((p) => (base === 256 ? Number(p) : Number.parseInt(p, 16)));
  if (values.length !== count || values.some((v) => !(v >= 0 && v < base))) throw new Error(`no address: ${text}`);
  return values.reduce((all, v) => all * BigInt(base) + BigInt(v), 0n);
}

function groups(address: string, text: string): string[] {
  const [front = "", back, ...more] = address.split("::").map((half) => (half === "" ? [] : half.split(":")));
  if (more.length > 0) throw new Error(`no address: ${text}`);
  if (back === undefined) return front as string[];
  return [...front, ...Array(8 - front.length - back.length).fill("0"), ...back];
}

/** The parts of `nets` that no net of `others` holds. */
export function outside(nets: Net[], others: Net[]): Net[] {
  const sorted = others.toSorted((a, b) => (a.first < b.first ? -1 : a.first > b.first ? 1 : 0));
  return nets.filter(({ first, end }) => {
    let at = first;
    for (const o of sorted) if (o.first <= at && at < o.end) at = o.end;
    return at < end;
  });
}

/** The strings of `const <name>: List[..] = [ .. ]` in the contract. */
export function table(contract: string, name: string): string[] {
  const body = new RegExp(`^const ${name}: List\\[\\w+\\] = \\[([^\\]]*)\\]`, "m").exec(contract)?.[1];
  const all = [...(body ?? "").matchAll(/"([^"]*)"/g)].map((m) => m[1] as string);
  if (all.length === 0) throw new Error(`the contract has no table ${name}`);
  return all;
}

/** What differs, a line each, and how many entries of both sides were held against each other. */
export function differences(contract: string, lists: Lists): { differ: string[]; asked: Record<keyof typeof LISTS, number> } {
  // `192.0.0.0/24 [2]`, `eap-noob.arpa. (DEPRECATED)`, and two networks in one field.
  const first = (name: keyof typeof LISTS) =>
    listed(name, lists[name]).flatMap(([field = ""]) => field.replace(/ \[\d+\]| \(.*\)/g, "").split(", "));
  const [keptNames, kept4, given6, kept6] = ["KEPT_NAMES", "KEPT_4", "GIVEN_6", "KEPT_6"].map((name) => table(contract, name)) as [
    string[],
    string[],
    string[],
    string[],
  ];
  const differ: string[] = [];
  const say = (nets: Net[], what: string) => differ.push(...nets.map((n) => `${n.text}: ${what}`));

  const names = first("names").map((n) => n.replace(/\.$/, "").toLowerCase());
  const open = names.filter((n) => !EXAMPLES.test(n) && !keptNames.includes(n.split(".").at(-1) as string));
  differ.push(...open.map((n) => `${n}: a special name of IANA's, and KEPT_NAMES has not its last label`));

  const special4 = first("kept4").map(net);
  say(outside(special4, kept4.map(net)), "a special network of IANA's, not in KEPT_4");
  say(outside(kept4.map(net), [...special4, net(MULTICAST)]), "in KEPT_4, and no special network of IANA's");

  const assigned = listed("given6", lists.given6).filter((row) => row[5] !== "RESERVED" && !NOBODYS.includes(row[1] as string));
  const given = assigned.map((row) => net(row[0] as string));
  if (given.length === 0) throw new Error(`${LISTS.given6.at} has given out nothing`);
  say(outside(given, given6.map(net)), "given out by IANA, not in GIVEN_6");
  say(outside(given6.map(net), given), "in GIVEN_6, and not given out by IANA");

  const special6 = first("kept6").map(net);
  const inside = special6.filter((s) => given.some((g) => s.first < g.end && g.first < s.end));
  say(outside(inside, kept6.map(net)), "a special network of IANA's inside of what is given out, not in KEPT_6");
  say(outside(kept6.map(net), special6), "in KEPT_6, and no special network of IANA's");
  return { differ, asked: { names: names.length, kept4: special4.length, given6: given.length, kept6: special6.length } };
}

async function lists(dir: string | undefined): Promise<Lists> {
  const read = async (at: string): Promise<string> => {
    if (dir !== undefined) return readFileSync(join(dir, basename(at)), "utf8");
    const answer = await fetch(FROM + at, { signal: AbortSignal.timeout(30_000) });
    if (!answer.ok) throw new Error(`${FROM + at} answers ${answer.status}`);
    return await answer.text();
  };
  const all = Object.entries(LISTS).map(async ([name, { at }]) => [name, await read(at)]);
  return Object.fromEntries(await Promise.all(all)) as Lists;
}

if (import.meta.main) {
  try {
    const { differ, asked } = differences(readFileSync(join(ROOT, "libs/http/contract.slg"), "utf8"), await lists(process.argv[2]));
    for (const line of differ) console.log(line);
    const of = `${asked.names} names, ${asked.kept4} networks of IPv4, ${asked.given6} given out of IPv6 and ${asked.kept6} special ones`;
    console.log(`${of} of IANA's: ${differ.length === 0 ? "libs/http/contract.slg says the same" : `${differ.length} differ`}`);
    process.exitCode = differ.length === 0 ? 0 : 1;
  } catch (e) {
    console.error(`registries: ${(e as Error).message}`);
    process.exitCode = 2;
  }
}
