# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: a number with a unit. The value is the number alone.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"

module Spec
  class Type
    # A number of the type `of`, whose unit shows behind it.
    class Measured < Type
      attr_reader :of, :unit

      def initialize(of, unit, currency)
        super(:measured)
        @of = of
        @unit = unit
        @currency = currency
      end

      def shown = self

      # One currency stands behind the number, any other unit in brackets, and so does the one of a fraction: `1/3USD`
      # would read as a third of something.
      def write(value)
        number = Spec.show(value, of)
        @currency && !number.include?("/") ? "#{number}#{unit}" : "#{number}[#{unit}]"
      end

      def strict? = of.strict?

      def reject(value) = of.reject(value)
    end

    def self.measured(of, unit) = made([:measured, of, unit]) { Measured.new(of, unit, false) }

    def self.money(of, currency) = made([:money, of, currency]) { Measured.new(of, currency, true) }
  end
end
