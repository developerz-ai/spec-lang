# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: `Float`, Ruby's Float.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"
require_relative "rounding"

module Spec
  # A result of Float arithmetic: the language has one NaN, and one zero. As the same object a NaN equals itself in a
  # List, a Set and a Map.
  def self.float(result) = result.nan? ? Float::NAN : result + 0.0

  module Floats
    module_function

    def eq?(a, b) = a == b || (a.nan? && b.nan?)

    def min(a, b) = Spec.compare_floats(b, a).negative? ? b : a

    def max(a, b) = Spec.compare_floats(b, a).positive? ? b : a

    def clamp(x, lo, hi)
      Spec.stop!("E-TYPE-MISMATCH", "a clamp whose upper end is below its lower: #{Spec.said("#{text(lo)} and #{text(hi)}")}") if Spec.compare_floats(lo, hi).positive?
      min(max(x, lo), hi)
    end

    # The Float nearest to the exact a / b, ties to even; by 0 an infinity or NaN, by the sign of a.
    def ratio(a, b)
      return Spec.float((a <=> 0).to_f / b) if a.zero? || b.zero?

      # At least 64 bits of the quotient; the last of them says whether anything follows, which breaks a tie.
      shift = [0, 65 + b.bit_length - a.bit_length].max
      quotient, rest = (a.abs << shift).divmod(b.abs)
      size = Math.ldexp((rest.zero? ? quotient : quotient | 1).to_f, -shift)
      a.negative? == b.negative? ? size : -size
    end

    # x multiplied n times, each product rounded.
    def pow(x, n)
      Spec.stop!("E-CLAIM", "a negative exponent") if n.negative?
      power = 1.0
      n.times do
        Spec.turn
        power *= x
      end
      Spec.float(power)
    end

    def sqrt(x) = x.nan? || x.negative? ? Float::NAN : Spec.float(Math.sqrt(x))

    # The exact value, rounded; NaN and the infinities fail NotFinite.
    def round(x, mode)
      Spec.fail!("NotFinite") unless x.finite?
      Rounding.round(x.to_r, mode)
    end

    # The sum in one fixed order: that of the first items, the largest power of two below the length, and of the others.
    def sum(items)
      return items.first || 0.0 if items.size < 2

      first = 1 << ((items.size - 1).bit_length - 1)
      Spec.float(sum(items.take(first)) + sum(items.drop(first)))
    end

    # The shortest digits that read back, with a point or an exponent.
    def text(x)
      return "nan" if x.nan?
      return x.positive? ? "inf" : "-inf" if x.infinite?

      "#{"-" if x.negative?}#{x.zero? ? "0.0" : digits(x.abs)}"
    end

    def digits(x)
      number, exponent = x.to_s.split("e")
      whole, rest = number.split(".")
      all = (whole + rest).sub(/0+\z/, "")
      point = whole.size + exponent.to_i # where the point is in all of them
      leading = all[/\A0*/].size
      place(all[leading..], point - leading)
    end

    # The digits with a point after so many of them.
    def place(all, point)
      if point > 21 || point < -5
        "#{all[0]}#{".#{all[1..]}" if all.size > 1}e#{point - 1}"
      elsif point <= 0
        "0.#{"0" * -point}#{all}"
      elsif point >= all.size
        "#{all.ljust(point, "0")}.0"
      else
        "#{all[...point]}.#{all[point..]}"
      end
    end
  end

  class Type
    FLOAT = Scalar.new(:float, "a Float", Float)
  end
end
