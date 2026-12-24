# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: draws of decimals, money, floats and machine words.
# The same in every generated project; change the printer, not this file.

require_relative "generate"

module Spec
  module Testing
    class Mentions
      # Amounts and floats lean on every number.
      def amounts = @amounts ||= decimals + ints.map(&:to_r)

      def floats = @floats ||= amounts.map { |number| Floats.ratio(number.numerator, number.denominator) }
    end

    # The numbers that not every program has.
    class Generator
      # What no arithmetic on small numbers comes to.
      ODD = [Float::NAN, Float::INFINITY, -Float::INFINITY, 5e-324, Float::MAX, 9_007_199_254_740_992.0].freeze

      private

      # A unit changes nothing.
      def number(type)
        case type.kind
        when :measured then number(type.of)
        when :word then in_range(type.lo, type.last) { near(:ints) }
        when :decimal then units(type.scale)
        when :exact then fraction
        when :float then float
        when :between then between(type, type.of)
        else fresh(type)
        end
      end

      def between(range, of)
        case of.kind
        when :measured then between(range, of.of)
        when :decimal then in_range(range.lo, range.last) { near_units(of.scale) }
        when :float then float_in(range.lo, range.last)
        end
      end

      # A decimal with `scale` digits, in units of the last: none, near a known amount, a few, or of any magnitude.
      def units(scale)
        case @rng.below(16)
        when 0..1 then 0
        when 2..8 then near_units(scale) || few_units(scale)
        when 9..12 then few_units(scale)
        when 13 then -few_units(scale)
        else magnitude
        end
      end

      # Up to a hundred, of the last digit or of whole ones.
      def few_units(scale)
        number = @rng.between(1, 100)
        @rng.chance(1, 2) ? number * 10**[scale, 30].min : number
      end

      def near_units(scale)
        amount = near(:amounts, Rational(1, 10**scale))
        units = amount && (amount * 10**scale).floor
        units if units && Ints.fits?(units)
      end

      # A decimal nobody has rounded: as one with digits, or a fraction that no digits end.
      def fraction
        case @rng.below(16)
        when 0..1 then 0r
        when 2..8 then near(:amounts, 1/100r) || few_parts
        when 9..11 then few_parts
        when 12 then -few_parts
        when 13..14 then Rational(@rng.between(-20, 20), @rng.between(1, 12))
        else Rational(magnitude, 10**@rng.below(4))
        end
      end

      def few_parts = Rational(@rng.between(1, 100), 10**@rng.below(4))

      # Zero, an odd one, a small whole number, one near a known one, one with a few digits, one with a few bits, or one
      # of all the bits there are.
      def float
        number =
          case @rng.below(16)
          when 0 then 0.0
          when 1 then @rng.pick(ODD)
          when 2..3 then @rng.between(-10, 10).to_f
          when 4..8 then near_float || few_digits
          when 9..12 then few_digits
          when 13 then @rng.between(-1000, 1000).to_f / (1 << @rng.below(11))
          else
            size = Math.ldexp(@rng.between(1 << 52, (1 << 53) - 1), @rng.between(-80, 20))
            @rng.chance(1, 2) ? -size : size
          end
        Spec.float(number)
      end

      def few_digits = @rng.between(-1000, 1000).to_f / 10**@rng.below(4)

      def near_float
        number = known(:floats)
        return nil if number.nil?

        case @rng.below(8)
        when 0 then number - known(:floats)
        when 1 then number * @rng.between(2, 50)
        when 2..4 then number
        when 5 then number.prev_float
        when 6 then number.next_float
        else number + 1.0
        end
      end

      # A Float of the range: an end, the one beside an end, one near a known one, or one of a thousand places.
      def float_in(from, to)
        number =
          case @rng.below(16)
          when 0..2 then @rng.pick([from, to, from.next_float, to.prev_float])
          when 3..6 then near_float
          else share(from, to)
          end
        Spec.float(number&.between?(from, to) ? number : share(from, to))
      end

      def share(from, to) = [from + ((to - from) * (@rng.between(0, 1000) / 1000.0)), to].min
    end
  end
end
