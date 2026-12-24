// Opens connections and closes each at once, one after the other: with nothing said, in the middle of a line, by an end and
// by a reset. Exits with 1 when the server did not take each of them.
// Usage: bun scripts/lib/knock.ts <port> <how many>

export {};

const [port = 0, count = 0] = process.argv.slice(2).map(Number);
let taken = 0;
for (let i = 0; i < count; i++) {
  const one = await Bun.connect({ hostname: "127.0.0.1", port, socket: { data: () => {}, error: () => {} } }).catch(() => undefined);
  if (!one) continue;
  taken++;
  if (i % 2 === 0) one.write("GET /goods HTTP/1.1\r\n");
  if (i % 3 === 0) one.terminate();
  else one.end();
}
if (count === 0 || taken < count) {
  console.error(`${taken} of ${count} connections were taken`);
  process.exit(1);
}
