//! What each printed `bin/check` asks in the same words, whatever the language. Shell, run in the project's folder with
//! `set -euo pipefail`; macOS has bash 3.2 and the tools of BSD.

use crate::Runtimes;

/// Asks every check by `bin/test` and shows those that did not pass. One that failed makes it red, whatever `bin/test` ends
/// with. Red, too, for one that `provenance.json` names and nobody asks, a single row of many too: a check that was taken
/// out leaves everything else as it was. And red without that list, or where the disk has no room for what `bin/test` says:
/// then nobody knows what is missing.
pub const CHECKS: &str = r#"# Every check of the program, as `spec-lang test` names and judges it. What did not pass is shown.
log=$(mktemp)
trap 'rm -f "$log"' EXIT
ended=(0 0)
{ bin/test 2>&1; } | tee "$log" | grep -vE '^\{.*"status": ?"pass"' || ended=("${PIPESTATUS[@]}")
if [ "${ended[0]}" != 0 ]; then echo "bin/test ends with ${ended[0]}"; fi
if [ "${ended[1]}" != 0 ]; then
  echo "what the checks said could not be written down" >&2
  exit 1
fi
# provenance.json says which checks were printed. Read by themselves: nobody sees what fails inside a `<( )`.
if ! grep -qx '"checks":\[' provenance.json; then
  echo "provenance.json does not say which checks were printed: build again" >&2
  exit 1
fi
printed=$(sed -nE 's/^"([^"]*)",?$/\1/p' provenance.json | LC_ALL=C sort -u)
asked=$(sed -nE 's/^\{"check": ?"([^"]*)".*/\1/p' "$log" | LC_ALL=C sort -u)
gone=$(LC_ALL=C comm -23 <(printf '%s\n' "$printed") <(printf '%s\n' "$asked"))
if [ -n "$gone" ]; then sed 's/^/printed, and not asked any more: /' <<<"$gone" >&2; fi
if [ -n "$gone" ] || [ "${ended[0]}" != 0 ] || grep -qE '^\{.*"status": ?"fail"' "$log"; then
  echo "the program's checks did not all pass" >&2
  exit 1
fi
echo "$(grep -cE '^\{.*"status": ?"pass"' "$log" || true) checks pass"
"#;

/// A path as one word of the shell, whatever stands in it: nothing of it is taken apart or run.
pub fn word(path: &str) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    if path.chars().all(is_plain) { path.to_string() } else { format!("'{}'", path.replace('\'', r"'\''")) }
}

/// Starts what `bin/build` has built at `path`, by the arguments that the library which runs the app names in `starts`:
/// it may be built and yet end at once, for want of a library or by a mistake in what the app is made of.
pub fn starts(runtimes: &Runtimes, path: &str) -> String {
    let asked = |arguments| {
        format!(
            "# What is built starts.\n{path} {arguments} >/dev/null || {{ echo \"{path} {arguments} ends with $?\" >&2; exit 1; }}\n"
        )
    };
    runtimes.runner.get("starts").map_or_else(String::new, asked)
}
