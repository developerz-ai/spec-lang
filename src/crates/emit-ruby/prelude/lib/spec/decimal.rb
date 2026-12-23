# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: `Decimal[s]`, an Integer that counts units of 10^-s.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"

module Spec
  module Decimals
    # So many numbers that sum to `total`, each as near to the others as can be: the first are one further from 0.
    def self.split(total, parts)
      Spec.fail!("DivByZero") if parts.zero?
      Spec.stop!("E-CLAIM", "a negative number of parts") if parts.negative?
      Spec.stop!("E-RUNTIME", "a list of more than ten million items") if parts > Ranges::LIMIT
      each, rest = total.abs.divmod(parts)
      each, more = -each, -1 if total.negative?
      Array.new(parts, each).fill(each + (more || 1), 0, rest)
    end

    # All `scale` digits, and no point when there are none.
    def self.text(number, scale)
      return number.to_s if scale.zero?

      digits = number.abs.to_s.rjust(scale + 1, "0")
      "#{"-" if number.negative?}#{digits[...-scale]}.#{digits[-scale..]}"
    end
  end

  class Type
    # A decimal with so many digits.
    class Fixed < Scalar
      attr_reader :scale

      def initialize(scale)
        super(:decimal, "a Decimal[#{scale}]", Integer) { |value| Decimals.text(value, scale) }
        @scale = scale
      end
    end

    def self.decimal(scale) = made([:decimal, scale]) { Fixed.new(scale) }
  end
end
