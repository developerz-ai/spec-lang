#!/usr/bin/env python3
"""The rows of `parts` in address.slg, from the test data of the URL standard, `crates/ir/vectors/urltestdata.json`.

    python3 rows.py            writes them into address.slg, between the lines that say where
    python3 rows.py --check    exits 1 where they stand there otherwise

Each address there that a `Url` can be is one, once: with a host, in ASCII, and without a name of `xn--`, which the
toolchain does not know. Left out are those that differ from another only in the letters of their path, and those that
could be somebody's mail address, which no file here has (`scripts/docs/private.ts`).
"""
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).with_name("address.slg")
DATA = Path(__file__).parents[2] / "crates/ir/vectors/urltestdata.json"


def text(t):
    return '"' + t.replace("\\", "\\\\").replace('"', '\\"').replace("{", "\\{") + '"'


def option(t, write=text):
    return "none" if t is None else f"Some({write(t)})"


def behind(href, sign, before=""):
    """What stands behind the first `sign`; the data itself does not tell an empty one from none."""
    href = href.split(before)[0] if before else href
    return href.split(sign, 1)[1] if sign in href else None


def kind(row):
    """What makes an address worth a row: all but the letters of its path."""
    return tuple(row[k] for k in ("protocol", "username", "password", "host", "search", "hash")) + (row["pathname"].count("/"), "@" in row["pathname"], ":" in row["pathname"])


def laid_out(given, parts):
    """The row as `spec-lang fmt` writes it."""
    gives = f'-> Parts({", ".join(parts)}),'
    if len(f"  {given} {gives}") <= 100:
        return f"  {given} {gives}"
    if len(f"    {gives}") > 100:
        gives = "\n".join(["-> Parts(", *[f"      {part}," for part in parts], "    ),"])
    return f"  {given}\n    {gives}"


def rows():
    seen = set()
    for row in json.loads(DATA.read_text()):
        if isinstance(row, str) or row.get("failure") or not row["hostname"] or kind(row) in seen:
            continue
        href = row["href"]
        if not href.isascii() or "xn--" in href or "{" in href or "}" in href or '"' in href or "\\" in href:
            continue
        if re.search(r"[\w.%+-]@(?![\w.-]*example\.)[\w.-]+\.[a-z]{2,}", href):
            continue
        seen.add(kind(row))
        query, fragment = behind(href, "?", "#"), behind(href, "#")
        assert (query or "") == row["search"][1:] and (fragment or "") == row["hash"][1:], href
        parts = [text(row["protocol"][:-1]), text(row["hostname"]), option(row["port"] or None, str), text(row["pathname"])]
        yield laid_out(f'(url"{href}")', [*parts, option(query), option(fragment)])


def written(source):
    out, skip = [], False
    for line in source.splitlines():
        skip = skip and line != ")"
        if not skip:
            out.append(line)
        if line == "@cases( // parts, by rows.py":
            out.extend(rows())
            skip = True
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    now = HERE.read_text()
    if "--check" in sys.argv:
        sys.exit(now != written(now))
    HERE.write_text(written(now))
