// Serves dist/ as GitHub Pages does: under /spec-lang/, a page without its ending, 404.html for what is not there.
// Usage: bun scripts/serve.ts [port]

import { join } from "node:path";

const DIST = join(import.meta.dir, "../dist");
const BASE = "/spec-lang/";

export function serve(port = 0): Bun.Server<undefined> {
  return Bun.serve({
    port,
    hostname: "127.0.0.1",
    async fetch(request) {
      const path = decodeURIComponent(new URL(request.url).pathname);
      if (!path.startsWith(BASE)) return Response.redirect(BASE);
      const address = path.slice(BASE.length);
      const missing = () => new Response(Bun.file(join(DIST, "404.html")), { status: 404 });
      // `..%2f` is no step up for whoever reads the address, and one for whoever reads the disk.
      if (!`${join(DIST, address)}/`.startsWith(`${DIST}/`)) return missing();
      const tries = address === "" || address.endsWith("/") ? [`${address}index.html`] : [address, `${address}.html`];
      for (const name of tries) {
        const file = Bun.file(join(DIST, name));
        if (await file.exists()) return new Response(file, name.endsWith(".gz") ? { headers: { "Content-Type": "application/gzip" } } : {});
      }
      if (await Bun.file(join(DIST, address, "index.html")).exists()) return Response.redirect(`${path}/`);
      return missing();
    },
  });
}

if (import.meta.main) console.log(`${serve(Number(Bun.argv[2] ?? 4321)).url}spec-lang/`);
