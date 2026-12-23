#!/usr/bin/env python3
"""The rows of the tables in calendar.slg, from Python's `datetime`, which shares no code with any side.

    python3 calendar.py            writes them into calendar.slg, between the lines that say where
    python3 calendar.py --check    exits 1 where they stand there otherwise
"""
import sys
from datetime import date, timedelta
from pathlib import Path

HERE = Path(__file__).with_name("calendar.slg")

# Around the ends of months and years, above all where a February is long, is not, and would be without the rule of 100.
STARTS = [
    *[date(year, 2, 28) for year in (1900, 2000, 2023, 2024, 2100)],
    *[date(2026, month, date(2026 + month // 12, month % 12 + 1, 1).__sub__(timedelta(1)).day) for month in (1, 4, 12)],
    date(1969, 12, 31),
    date(1, 1, 1),
]
STEPS = [1, 2, 31, 365, 366, 36524, 146097]
PAIRS = [
    (date(2024, 2, 28), date(2024, 3, 1)),
    (date(2025, 2, 28), date(2025, 3, 1)),
    (date(1900, 1, 1), date(1901, 1, 1)),
    (date(2000, 1, 1), date(2001, 1, 1)),
    (date(1970, 1, 1), date(2026, 12, 23)),
    (date(2026, 12, 23), date(1970, 1, 1)),
    (date(1, 1, 1), date(9999, 12, 31)),
    (date(2026, 12, 23), date(2026, 12, 23)),
]


WEEK = [date(2026, 12, 21) + timedelta(n) for n in range(7)]
ENDS = [date(1, 1, 1), date(1600, 2, 29), date(1900, 2, 28), date(1900, 3, 1), date(1969, 12, 31), date(1970, 1, 1),
        date(2000, 2, 29), date(2023, 12, 31), date(2024, 1, 1), date(2024, 2, 29), date(2100, 3, 1), date(9999, 12, 31)]


def text(d):
    return f'date"{d.isoformat()}"'


def later():
    for d in STARTS:
        for n in STEPS:
            yield f"  ({text(d)}, {n}) -> {text(d + timedelta(n))},"
    for n in STEPS:
        yield f'  ({text(date(9999, 12, 31))}, -{n}) -> {text(date(9999, 12, 31) - timedelta(n))},'


def between():
    for a, b in PAIRS:
        yield f"  ({text(a)}, {text(b)}) -> {(b - a).days},"


def parts():
    for d in WEEK + ENDS:
        yield f"  ({text(d)}) -> ({d.year}, {d.month}, {d.day}, {d.isoweekday()}),"


def written(source):
    out, skip = [], False
    for line in source.splitlines():
        skip = skip and line != ")"
        if not skip:
            out.append(line)
        for name, rows in (("later", later), ("between", between), ("parts", parts)):
            if line == f"@cases( // {name}, by calendar.py":
                out.extend(rows())
                skip = True
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    now = HERE.read_text()
    if "--check" in sys.argv:
        sys.exit(now != written(now))
    HERE.write_text(written(now))
