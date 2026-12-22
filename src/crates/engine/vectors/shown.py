"""A float as the language writes it."""
import math


def text(x, unit=""):
    if math.isnan(x):
        return "nan" + unit
    if math.isinf(x):
        return ("-" if x < 0 else "") + "inf" + unit
    if x == 0:
        return "0.0" + unit
    # Python's digits are the shortest that read back; how they are set out is the language's.
    mantissa, _, exponent = f"{abs(x)!r}".partition("e")
    whole, _, part = mantissa.partition(".")
    digits, power = whole + part, len(whole) - 1 + int(exponent or 0)
    power -= len(digits) - len(digits.lstrip("0"))
    digits = digits.strip("0")
    if not -6 <= power <= 20:
        out = digits[0] + ("." + digits[1:] if digits[1:] else "") + f"e{power}"
    elif power < 0:
        out = "0." + "0" * (-power - 1) + digits
    else:
        digits = digits.ljust(power + 1, "0")
        out = digits[: power + 1] + "." + (digits[power + 1 :] or "0")
    return ("-" if x < 0 else "") + out + unit
