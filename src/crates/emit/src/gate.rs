//! What each printed `bin/check` asks in the same words, whatever the language. Shell, run in the project's folder with
//! `set -euo pipefail`; macOS has bash 3.2 and the tools of BSD.

use crate::Runtimes;

/// Asks every check by `bin/test` and shows those that did not pass. Red, too, for one that `provenance.json` names and
/// nobody asks: a check that was taken out leaves everything else as it was.
pub const CHECKS: &str = r#"# Every check of the program, as `spec-lang test` names and judges it. What did not pass is shown.
log=$(mktemp)
trap 'rm -f "$log"' EXIT
{ bin/test 2>&1 || echo "bin/test ends with $?"; } | tee "$log" | grep -vE '^\{.*"status": ?"pass"' || true
# provenance.json says which tests and laws were printed.
gone=$(LC_ALL=C comm -23 \
  <(sed -nE 's/.*"kind":"(test|law)","decl":"([^"]*)".*/\2/p' provenance.json | LC_ALL=C sort -u) \
  <(sed -nE 's/^\{"check": ?"([^" ]*).*/\1/p' "$log" | LC_ALL=C sort -u))
if [ -n "$gone" ]; then sed 's/^/printed, and not asked any more: /' <<<"$gone" >&2; fi
if [ -n "$gone" ] || grep -q '^bin/test ends with' "$log"; then
  echo "the program's checks did not all pass" >&2
  exit 1
fi
echo "$(grep -cE '^\{.*"status": ?"pass"' "$log" || true) checks pass"
"#;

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
