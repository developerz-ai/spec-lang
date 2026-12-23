"""The picture of a flight, from its printed log: how high it is over time, where it came near each point of its plan, and
the wind from below or above, with the strongest gust marked that comes while it holds its last height.

    bin/drone rust fly "0,10 20,10 20,20 0,12" --wind 7 | python3 model/picture.py "0,10 20,10 20,20 0,12" > flight.svg
"""

import sys

NEAR = 0.5
WIDE, LEFT, RIGHT = 860, 56, 24
HEIGHT, WIND = (44, 264), (324, 404)  # the first and the last row of each part
STYLE = """
  .page { fill: #ffffff } .grid { stroke: #e4e4e4 } .gust { fill: #f47230; opacity: .16 }
  .line { fill: none; stroke: #257de0; stroke-width: 2; stroke-linejoin: round }
  .point { fill: #257de0; stroke: #ffffff; stroke-width: 2 }
  text { font: 12px system-ui, sans-serif; fill: #666666 } .say { fill: #191919 } .title { font-size: 14px; font-weight: 600 }
"""


def scale(low, high, first, last):
    return lambda v: round(first + (v - low) / (high - low) * (last - first), 1)


def text(x, y, words, of="", at="start"):
    return f'<text class="{of}" x="{x}" y="{y}" text-anchor="{at}">{words}</text>'


def line(xs, ys):
    return f'<polyline class="line" points="{" ".join(f"{x},{y}" for x, y in zip(xs, ys))}"/>'


def grid(row, name):
    return f'<line class="grid" x1="{LEFT}" x2="{WIDE - RIGHT}" y1="{row}" y2="{row}"/>' + text(LEFT - 8, row + 4, name, at="end")


def passed(log, plan):
    """The lines of the log where it is first near each point, in their order."""
    left = list(plan)
    for at in log:
        if left and (at[1] - left[0][0]) ** 2 + (at[2] - left[0][1]) ** 2 <= NEAR**2:
            yield at, left.pop(0)


def picture(log, plan):
    end = log[-1][0]
    x = scale(0, end, LEFT, WIDE - RIGHT)
    high, wind = scale(8, 21, HEIGHT[1], HEIGHT[0]), scale(-2, 2, WIND[1], WIND[0])
    times = [x(at[0]) for at in log]
    points = list(passed(log, plan))
    held, goal = [at for at in log if at[0] >= points[-1][0][0]], plan[-1][1]
    gust = max(held, key=lambda at: abs(at[7]))
    # The wind turns once a second: the gust is the whole second that ends with its strongest moment.
    a, b = x(gust[0] - 1), x(gust[0])
    off = max(abs(at[2] - goal) for at in held if abs(at[0] - gust[0]) <= 1)
    way = "from above" if gust[7] < 0 else "from below"
    yield f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDE} 444" role="img" aria-label="Height and wind over time">'
    yield f'<style>{STYLE}</style><rect class="page" width="{WIDE}" height="444"/>'
    yield f'<rect class="gust" x="{a}" y="{HEIGHT[0]}" width="{round(b - a, 1)}" height="{WIND[1] - HEIGHT[0]}"/>'
    yield text(LEFT, 24, f"Height in metres, over {end:.0f} s", "title say")
    yield from (grid(high(v), v) for v in (10, 15, 20))
    yield line(times, [high(at[2]) for at in log])
    for n, (at, (along, up)) in enumerate(points):
        climbs = n + 1 < len(points) and points[n + 1][1][1] > up
        yield f'<circle class="point" cx="{x(at[0])}" cy="{high(at[2])}" r="5"/>'
        yield text(x(at[0]) + 8, high(at[2]) + (20 if climbs else -10), f"{along:g} m along, {up:g} m up", "say")
    yield text(a - 8, high(16) - 16, f"the strongest gust while it holds {goal:g} m:", "say", at="end")
    yield text(a - 8, high(16), f"{abs(gust[7]):.1f} m/s {way}, at most {off * 100:.0f} cm off", "say", at="end")
    yield text(LEFT, 304, "Wind from below (+) and above (-) in m/s", "title say")
    yield from (grid(wind(v), f"{v:+d}" if v else "0") for v in (-2, 0, 2))
    yield line(times, [wind(at[7]) for at in log])
    yield from (text(x(s), 426, f"{s} s", at="middle") for s in range(0, int(end) + 1, 5))
    yield "</svg>"


if __name__ == "__main__":
    points = [tuple(float(v) for v in p.split(",")) for p in sys.argv[1].split()]
    lines = [[float(v) for v in row.split()] for row in sys.stdin if not row.startswith("#")]
    print("\n".join(picture(lines, points)))
