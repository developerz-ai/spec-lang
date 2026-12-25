import { expect, test } from "bun:test";
import { differences, type Lists, net, outside, rows } from "./registries.ts";

const CONTRACT = `
const KEPT_NAMES: List[Text] = [
  "arpa", "local", "home",
];
const KEPT_4: List[Net] = [
  "10.0.0.0/8", "192.0.0.0/24", "224.0.0.0/4",
].map(t => net(t, size: 32));
const GIVEN_6: List[Net] = ["2001:200::/22", "2620::/23"].map(t => net(t, size: 64));
const KEPT_6: List[Net] = ["2620:4f:8000::/48"].map(t => net(t, size: 64));
`;

const LISTS: Lists = {
  names: "Name,Reference\r\nhome.arpa.,[RFC 8375]\r\nold.arpa. (DEPRECATED),x\r\nlocal.,x\r\nexample.com.,x\r\n",
  kept4: 'Address Block,Name\n10.0.0.0/8,Private\n192.0.0.0/24 [2],IETF\n"192.0.0.170/32, 192.0.0.171/32",NAT64\n',
  given6: `Prefix,Designation,Date,WHOIS,RDAP,Status,Note
2001::/23,IANA,,,,ALLOCATED,
2001:200::/23,APNIC,,,,ALLOCATED,
2001:400::/23,ARIN,,,"https://a
http://a",ALLOCATED,"one, ""two"""
2002::/16,6to4,,,,ALLOCATED,
2620::/23,ARIN,,,,ALLOCATED,
2d00::/8,IANA,,,,RESERVED,
`,
  kept6: "Address Block,Name\n::1/128,Loopback\n2001:db8::/32,Documentation\n2620:4f:8000::/48,AS112\n",
};

/** What differs when one list says this instead. */
const differing = (name: keyof Lists, from: string, to: string) => {
  expect(LISTS[name]).toContain(from);
  return differences(CONTRACT, { ...LISTS, [name]: LISTS[name].replace(from, to) }).differ;
};

test("a table that says the same as the lists differs in nothing, and it is said how much was asked", () => {
  expect(differences(CONTRACT, LISTS)).toEqual({ differ: [], asked: { names: 4, kept4: 4, given6: 3, kept6: 3 } });
});

test("what a list has and the table has not is named, and what only the table has", () => {
  expect(differing("names", "local.", "local.,x\r\nnew.")).toEqual([expect.stringMatching(/^new: .*KEPT_NAMES/)]);
  expect(differing("kept4", "10.0.0.0/8", "11.0.0.0/8")).toEqual([
    expect.stringMatching(/^11\.0\.0\.0\/8: .*not in KEPT_4/),
    expect.stringMatching(/^10\.0\.0\.0\/8: in KEPT_4/),
  ]);
  expect(differing("given6", "2001:400::/23", "2001:600::/23")).toEqual([
    expect.stringMatching(/^2001:600::\/23: given out/),
    expect.stringMatching(/^2001:200::\/22: in GIVEN_6/),
  ]);
  expect(differing("kept6", "2001:db8::/32", "2001:200:1::/48")).toEqual([expect.stringMatching(/^2001:200:1::\/48: .*not in KEPT_6/)]);
  expect(differing("kept6", "2620:4f:8000::/48", "fc00::/7")).toEqual([expect.stringMatching(/^2620:4f:8000::\/48: in KEPT_6/)]);
});

test("a list that is none, or is empty, is no list that agrees", () => {
  expect(() => differences(CONTRACT, { ...LISTS, names: "<!DOCTYPE html>\n<title>moved</title>\n" })).toThrow("begins with");
  expect(() => differences(CONTRACT, { ...LISTS, kept4: "Address Block,Name\n" })).toThrow("has no row");
  expect(() => differences(CONTRACT, { ...LISTS, given6: "Prefix,Designation\n2001::/23,IANA\n" })).toThrow("given out nothing");
  expect(() => differences(CONTRACT.replace("KEPT_6", "KEPT"), LISTS)).toThrow("no table KEPT_6");
  expect(() => differences(CONTRACT, { ...LISTS, kept4: "Address Block,Name\nsoon,x\n" })).toThrow("no network: soon");
});

test("fields in quotes hold commas, quotes and ends of lines", () => {
  expect(rows('a,"b, ""c""\nd",\r\n\r\ne,f')).toEqual([
    ["a", 'b, "c"\nd', ""],
    ["e", "f"],
  ]);
});

test("a net is inside when several others hold it together, and not when one address is left", () => {
  const nets = (...all: string[]) => all.map(net);
  expect(outside(nets("10.0.0.0/8"), nets("10.128.0.0/9", "10.0.0.0/9"))).toEqual([]);
  expect(outside(nets("10.0.0.0/30"), nets("10.0.0.0/31", "10.0.0.3/32")).map((n) => n.text)).toEqual(["10.0.0.0/30"]);
  expect(net("::1/128").first).toBe(1n);
  for (const wrong of ["10.0.0/8", "10.0.0.256/32", "10.0.0.0/33", "10.0.0.0", "1::2::3/64", "2001:g::/32"])
    expect(() => net(wrong)).toThrow();
});
