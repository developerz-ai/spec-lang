# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: `Decimal[s]`, an Integer that counts units of 10^-s.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"

module Spec
  module Decimals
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
