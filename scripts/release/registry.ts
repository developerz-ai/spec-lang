// A registry of npm on this machine, with the packages of a folder: what a release would publish is installed from it before
// anything is published. Usage: bun scripts/release/registry.ts <dir with .tgz> [port], then npx --registry http://localhost:<port>
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

type Manifest = { name: string; version: string };

async function manifestOf(file: string): Promise<Manifest> {
  return JSON.parse(await Bun.$`tar -xzOf ${file} package/package.json`.quiet().text()) as Manifest;
}

export async function registry(dir: string, port = 0) {
  const packages = new Map<string, { file: string; manifest: Manifest }>();
  for (const name of readdirSync(dir).filter((f) => f.endsWith(".tgz"))) {
    const file = join(dir, name);
    const manifest = await manifestOf(file);
    packages.set(manifest.name, { file, manifest });
  }
  return Bun.serve({
    port,
    hostname: "127.0.0.1",
    fetch(request) {
      const { pathname, origin } = new URL(request.url);
      const path = decodeURIComponent(pathname.slice(1));
      const found = packages.get(path.replace(/\/-\/.*$/, ""));
      if (!found) return new Response("{}", { status: 404 });
      if (path.endsWith(".tgz")) return new Response(Bun.file(found.file));
      const { name, version } = found.manifest;
      const integrity = `sha512-${new Bun.CryptoHasher("sha512").update(readFileSync(found.file)).digest("base64")}`;
      const dist = { tarball: `${origin}/${name}/-/${version}.tgz`, integrity };
      return Response.json({ name, "dist-tags": { latest: version }, versions: { [version]: { ...found.manifest, dist } } });
    },
  });
}

if (import.meta.main) {
  const [dir, port] = process.argv.slice(2);
  if (!dir) {
    console.error("usage: bun scripts/release/registry.ts <dir with .tgz> [port]");
    process.exit(2);
  }
  console.log((await registry(dir, Number(port ?? 0))).url.origin);
}
