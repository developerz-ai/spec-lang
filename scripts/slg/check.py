"""Parse every .slg file and every ```slg fence with the grammar in docs/idea/25-grammar.md.

Form only: the grammar carries no types or meaning. Usage: check.py <path>...
"""
import pathlib
import re
import sys

from lark import Lark
from lark.exceptions import LarkError, UnexpectedInput

ROOT = pathlib.Path(__file__).resolve().parents[2]
GRAMMAR_DOC = ROOT / "docs/idea/25-grammar.md"
FENCE = re.compile(r"^```slg\n(.*?)^```", re.S | re.M)
# Said alone where one of them could stand: it is what was forgotten most often.
FORGOTTEN = [";", ")", "]", "}", ","]


def grammar() -> str:
    text = GRAMMAR_DOC.read_text()
    block = re.search(r"```text\n(// spec-lang surface grammar.*?)```", text, re.S)
    if not block:
        sys.exit(f"no grammar block in {GRAMMAR_DOC}")
    return block.group(1)


def sources(paths):
    """Name, text and first line of each program. A folder without a text would be green whatever is wrong."""
    for p in map(pathlib.Path, paths):
        files = sorted(p.rglob("*")) if p.is_dir() else [p]
        if not any(f.suffix in (".slg", ".md") and f.is_file() for f in files):
            sys.exit(f"{p}: no .slg and no .md file")
        for f in files:
            if f.suffix == ".slg":
                yield str(f), f.read_text(), 1
            elif f.suffix == ".md":
                text = f.read_text()
                for m in FENCE.finditer(text):
                    yield str(f), m.group(1), text[: m.start()].count("\n") + 2


def told(e: LarkError, src: str, first: int, parser: Lark) -> str:
    """The place in the file, and what stood there instead of what: the names of the grammar say nothing to its reader."""
    if not isinstance(e, UnexpectedInput):
        return f"{first}: does not parse: {e}"
    # At the end of a text there is no line.
    at_end = not isinstance(e.line, int) or e.line < 1 or getattr(getattr(e, "token", None), "type", "") == "$END"
    lines = src.splitlines() or [""]
    line, column = (len(lines), len(lines[-1]) + 1) if at_end else (e.line, e.column)
    found = "the end" if at_end else f"`{getattr(e, 'token', None) or getattr(e, 'char', '')}`"
    literal = {t.name: t.pattern.value for t in parser.terminals if t.pattern.type == "str"}
    names = getattr(e, "expected", None) or getattr(e, "allowed", None) or []
    could = sorted({literal.get(name, name.lower()) for name in names})
    likely = [text for text in FORGOTTEN if text in could][:1] or could[:6]
    others = len(could) - len(likely)
    expected = " or ".join(f"`{text}`" for text in likely) + (f", or {others} others" if others else "")
    return f"{first + line - 1}:{column}: does not parse: found {found}, expected {expected or 'something else'}"


def main() -> int:
    parser = Lark(grammar(), start="file", parser="lalr", lexer="basic", strict=True)
    failed = checked = 0
    for name, src, line in sources(sys.argv[1:]):
        checked += 1
        try:
            parser.parse(src)
        except LarkError as e:
            failed += 1
            print(f"{name}:{told(e, src, line, parser)}", file=sys.stderr)
    if not checked:
        sys.exit("nothing asked: there were no slg blocks")
    print(f"asked: {checked} slg blocks")
    print(f"slg: {checked} blocks, {failed} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
