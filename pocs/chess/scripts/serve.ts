// The page on this machine: bun serve.ts [<port>]. A browser runs a worker from a server, not from a file.

import { join } from "node:path";
import { build, files } from "./build.ts";

const outdir = join(import.meta.dir, "../dist/page");
await build(outdir);
const server = Bun.serve({
  hostname: "127.0.0.1",
  port: Number(Bun.argv[2] ?? 4173),
  fetch(request) {
    const path = new URL(request.url).pathname.slice(1) || "index.html";
    const file = files.find((f) => f === path);
    return file ? new Response(Bun.file(join(outdir, file))) : new Response("not found", { status: 404 });
  },
});
console.log(`chess: http://127.0.0.1:${server.port}/  (Ctrl-C ends it)`);
