#!/usr/bin/env python3
"""The rows of `taken` in slugs.slg: random patterns and texts, and whether `re.fullmatch` of Python says that the
pattern takes the text. They are some of those that judge the table itself (`crates/world/vectors/patterns.tsv`), so that
every printed language is asked too.

    python3 rows.py            writes them into slugs.slg, between the lines that say where
    python3 rows.py --check    exits 1 where they stand there otherwise
"""
import re
import sys
from pathlib import Path

HERE = Path(__file__).with_name("slugs.slg")
DATA = Path(__file__).parents[2] / "crates/world/vectors/patterns.tsv"
WIDTH = 100


def read(field):
    """`\\u{A}` in the table is a character by its number."""
    return re.sub(r"\\u\{([0-9A-F]+)\}", lambda m: chr(int(m[1], 16)), field)


def text(t):
    escapes = {"\\": "\\\\", '"': '\\"', "{": "\\{", "\n": "\\n", "\t": "\\t"}
    return '"' + "".join(escapes.get(c) or (c if c.isprintable() else "\\u{%X}" % ord(c)) for c in t) + '"'


def rows():
    for i, line in enumerate(DATA.read_text(encoding="utf-8").splitlines()):
        pattern, *texts = line.split("\t")
        pattern = read(pattern)
        # A literal ends with its line.
        if i % 30 or "\n" in pattern or "\t" in pattern:
            continue
        taken = [t for t in texts if t[0] == "+"][:2] + [t for t in texts if t[0] == "-"][:1]
        for t in taken:
            row = f're"{pattern}", {text(read(t[1:]))}'
            if "  " in row or len(row) > 60:
                continue
            yield f'  ({row}) -> {"true" if t[0] == "+" else "false"},'


def main():
    source = HERE.read_text(encoding="utf-8")
    start, end = "@cases( // taken, by rows.py\n", ")\npub fn taken("
    before, rest = source.split(start)
    _, behind = rest.split(end)
    written = before + start + "\n".join(rows()) + "\n" + end + behind
    if sys.argv[1:] == ["--check"]:
        sys.exit(0 if written == source else "slugs.slg has other rows")
    HERE.write_text(written, encoding="utf-8")


main()
