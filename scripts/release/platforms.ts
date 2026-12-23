// The machines a release is built for: the target of the compiler, and what the package managers call it.

export type Platform = { target: string; os: "linux" | "darwin" | "win32"; cpu: ("x64" | "arm64")[] };

/** The same as the matrix of .github/workflows/release.yml and as install.sh finds: a test holds them together. */
export const PLATFORMS: Platform[] = [
  { target: "x86_64-unknown-linux-musl", os: "linux", cpu: ["x64"] },
  { target: "aarch64-unknown-linux-musl", os: "linux", cpu: ["arm64"] },
  { target: "x86_64-apple-darwin", os: "darwin", cpu: ["x64"] },
  { target: "aarch64-apple-darwin", os: "darwin", cpu: ["arm64"] },
  // Windows on arm64 runs x86-64.
  { target: "x86_64-pc-windows-msvc", os: "win32", cpu: ["x64", "arm64"] },
];

export const archive = ({ target }: Platform): string => `spec-lang-${target}.tar.gz`;
export const binary = ({ os }: Platform): string => (os === "win32" ? "spec-lang.exe" : "spec-lang");
