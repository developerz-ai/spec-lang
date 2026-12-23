# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: a decimal nobody has rounded yet, a Rational.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"
require_relative "rounding"
require_relative "decimal"

module Spec
  # The result of exact arithmetic, stopped when its numerator or denominator leaves 128 bits. A Rational is reduced.
  def self.exact(result)
    Ints.beyond! unless Ints.fits?(result.numerator) && Ints.fits?(result.denominator)
    result
  end

  module Exacts
    module_function

    # A decimal with `scale` digits.
    def of(number, scale) = Spec.exact(Rational(number, 10**scale))

    # The exact value of a Float; NaN and the infinities fail NotFinite.
    def of_float(x)
      Spec.fail!("NotFinite") unless x.finite?
      Spec.exact(x.to_r)
    end

    def div(a, b)
      Spec.fail!("DivByZero") if b.zero?
      Spec.exact(a / b)
    end

    # A power that cannot fit is not computed: only 0, 1 and -1 have one past 128.
    def pow(a, b)
      Spec.stop!("E-CLAIM", "a negative exponent") if b.negative?
      return a**(b.even? ? 2 : 1) if b.positive? && [-1, 0, 1].include?(a)

      Ints.beyond! if b >= Ints::BITS
      Spec.exact(a**b)
    end

    def clamp(number, lo, hi)
      Spec.stop!("E-TYPE-MISMATCH", "a clamp whose upper end is below its lower: #{Spec.said("#{text(lo)} and #{text(hi)}")}") if lo > hi
      number.clamp(lo, hi)
    end

    # A decimal with `scale` digits.
    def round(number, scale, mode) = Rounding.round(number * 10**scale, mode)

    def sum(items) = items.reduce(0r) { |total, item| Spec.exact(total + item) }

    # `1.075` where the digits end, else the fraction: `1/3`.
    def text(number)
      # As many digits as there are 2s or 5s in the denominator, whichever are more.
      rest, twos = without(2, number.denominator)
      rest, fives = without(5, rest)
      return "#{number.numerator}/#{number.denominator}" unless rest == 1

      scale = [twos, fives].max
      Decimals.text((number * 10**scale).numerator, scale)
    end

    def without(prime, number)
      count = 0
      until (number % prime).positive?
        number /= prime
        count += 1
      end
      [number, count]
    end
  end

  class Type
    EXACT = Scalar.new(:exact, "a Decimal", Rational)
  end
end
