// The certificates that strangers show, made anew for each run: none of them, and no key, is in the repository.
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export type Certificate = { key: string; cert: string };

/** Each with the names that it is for. `root`: whether the authority signs it, or it itself. `days`: from now. */
const ALL = {
  localhost: { names: "DNS:localhost", root: true, days: 2 },
  address: { names: "IP:127.0.0.1", root: true, days: 2 },
  other: { names: "DNS:good.test", root: true, days: 2 },
  spelled: { names: "DNS:127.0.0.1", root: true, days: 2 },
  expired: { names: "DNS:localhost", root: true, days: -1 },
  self: { names: "DNS:localhost", root: false, days: 2 },
};
export type Name = keyof typeof ALL;

export type Certificates = { root: string; folder: string; of: (name: Name) => Certificate };

/** What it writes on its standard output. */
function openssl(dir: string, args: string[]): string {
  const ran = Bun.spawnSync(["openssl", ...args], { cwd: dir, stdout: "pipe", stderr: "pipe" });
  if (!ran.success) throw new Error(`openssl ${args[0]}: ${ran.stderr.toString().trim()}`);
  return ran.stdout.toString().trim();
}

/** Makes them in a new folder of `work`; `root` is the file with the authority that signed them, `folder` one that has it by
    the name that OpenSSL looks for. */
export function certificates(work: string): Certificates {
  const dir = mkdtempSync(join(work, "certificates-"));
  const key = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"];
  openssl(dir, ["req", "-x509", ...key, "-keyout", "root.key", "-out", "root.crt", "-days", "2", "-subj", "/CN=strangers"]);
  const folder = join(dir, "folder");
  mkdirSync(folder);
  copyFileSync(join(dir, "root.crt"), join(folder, `${openssl(dir, ["x509", "-in", "root.crt", "-noout", "-subject_hash"])}.0`));
  for (const [name, { names, root, days }] of Object.entries(ALL)) {
    writeFileSync(join(dir, `${name}.ext`), `subjectAltName=${names}\nbasicConstraints=critical,CA:FALSE\n`);
    openssl(dir, ["req", "-new", ...key, "-keyout", `${name}.key`, "-out", `${name}.csr`, "-subj", `/CN=${name}`]);
    const by = root ? ["-CA", "root.crt", "-CAkey", "root.key", "-CAcreateserial"] : ["-signkey", `${name}.key`];
    const made = ["-in", `${name}.csr`, "-out", `${name}.crt`, "-extfile", `${name}.ext`, "-days", String(days)];
    openssl(dir, ["x509", "-req", ...by, ...made]);
  }
  const read = (file: string) => readFileSync(join(dir, file), "utf8");
  return { root: join(dir, "root.crt"), folder, of: (name) => ({ key: read(`${name}.key`), cert: read(`${name}.crt`) }) };
}
