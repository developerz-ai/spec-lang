// The `http` library's runtime for TypeScript (libs/http/real/ts): whether everybody reaches an address, and a host as it is
// written. The tables are those of libs/http/contract.slg.

import { isIP } from "node:net";

/** A network as the registries write it, `10.0.0.0/8`: the bytes with which its addresses begin, and how many bits count. */
interface Net {
  readonly bytes: readonly number[];
  readonly bits: number;
}

function net(written: string): Net {
  const [address = "", bits] = written.split("/");
  return { bytes: bytesOf(address), bits: Number(bits) };
}

const nets = (written: string): readonly Net[] => written.trim().split(/\s+/).map(net);

/** What is special of IPv4. */
const KEPT_4 = nets(`
  0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16 172.16.0.0/12 192.0.0.0/24 192.0.2.0/24
  192.31.196.0/24 192.52.193.0/24 192.88.99.0/24 192.168.0.0/16 192.175.48.0/24 198.18.0.0/15 198.51.100.0/24
  203.0.113.0/24 224.0.0.0/4 240.0.0.0/4
`);
/** What IANA has given out of IPv6, and what is special of it. */
const GIVEN_6 = nets(`
  2001:200::/23 2001:400::/22 2001:800::/21 2001:1200::/23 2001:1400::/22 2001:1800::/21 2001:2000::/19
  2001:4000::/21 2001:4800::/22 2001:4c00::/23 2001:5000::/20 2001:8000::/18 2003::/18 2400::/11 2600::/12 2610::/23
  2620::/23 2630::/12 2800::/12 2a00::/11 2c00::/12
`);
const KEPT_6 = nets(`
  2001:db8::/32 2620:4f:8000::/48
`);

/** `address`: as a resolver gives it, without brackets. */
export function isPublic(address: string): boolean {
  const bytes = bytesOf(address);
  const isIn = ({ bytes: first, bits }: Net) =>
    first.every((byte, i) => {
      const count = Math.min(8, Math.max(0, bits - 8 * i));
      const mask = 0xff & (0xff00 >> count);
      return (byte & mask) === ((bytes[i] ?? 0) & mask);
    });
  if (bytes.length === 4) return !KEPT_4.some(isIn);
  return GIVEN_6.some(isIn) && !KEPT_6.some(isIn);
}

/** The names that nobody can register, and what networks and their resolvers call themselves. */
const KEPT_NAMES: ReadonlySet<string> = new Set(
  (
    "alt arpa invalid local localhost onion test internal corp home mail intranet lan private localdomain svc " +
    "consul"
  ).split(" "),
);
/** Letters, digits and `-` between them, 63 at most; at least two of these, and the last one without a digit. */
const NAME = /^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+([a-z]{2,63})$/;

/** `is_public` of the contract, of a host as a `Url` writes it: in small letters, an address in one way, and no `xn--`. */
export function isPublicHost(host: string): boolean {
  const bare = host.replace(/^\[|\]$/g, "");
  if (isIP(bare) !== 0) return isPublic(bare);
  const last = NAME.exec(host)?.[1];
  return last !== undefined && host.length <= 253 && !KEPT_NAMES.has(last);
}

/** The four bytes of an IPv4 address, or the sixteen of an IPv6 one, whose last two groups may be an IPv4 one. */
function bytesOf(address: string): readonly number[] {
  if (!address.includes(":")) return address.split(".").map(Number);
  const [plain = ""] = address.split("%");
  const at = plain.lastIndexOf(":") + 1;
  const last = plain.slice(at);
  const [a = 0, b = 0, c = 0, d = 0] = last.split(".").map(Number);
  const text = last.includes(".")
    ? `${plain.slice(0, at)}${((a << 8) | b).toString(16)}:${((c << 8) | d).toString(16)}`
    : plain;
  const [front = [], back = []] = text.split("::").map((half) => (half === "" ? [] : half.split(":")));
  const zeros = Array.from({ length: 8 - front.length - back.length }, () => "0");
  return [...front, ...zeros, ...back].flatMap((group) => {
    const n = Number.parseInt(group, 16);
    return [n >> 8, n & 0xff];
  });
}
