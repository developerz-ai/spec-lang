# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: the types whose values are plain numbers and texts.
# The same in every generated project; change the printer, not this file.

module Spec
  class Type
    # A type of its own whose values Ruby has as an Integer, a Float, a Rational or a String. `write` says how one is
    # shown; it is given as the block. `words` has `text` and `read` for one that a shell has as one word, as a literal
    # writes it without its frame: `90s`, `2026-12-23`.
    class Scalar < Type
      attr_reader :words

      def initialize(kind, name, ruby, words: nil, &write)
        super(kind)
        @words = words
        @name = name
        @ruby = ruby
        @write = write || Spec.method(:write)
      end

      # `Time`, without the article of a message.
      def name = @name.sub(/\Aan? /, "")

      def shown = self

      def write(value) = @write.call(value)

      def reject(value) = @ruby === value ? nil : "#{Spec.show(value)} is not #{@name}"
    end

    # A scalar with its least and its greatest value, both in it: `u8`, `40ms..=60ms`, `0USD..=9USD`.
    class Bounded < Type
      attr_reader :of, :lo, :hi, :inclusive

      def initialize(kind, of, lo, hi, inclusive)
        super(kind)
        @of = of
        @lo = lo
        @hi = hi
        @inclusive = inclusive
      end

      def shown = of.shown

      def strict? = true

      def reject(value)
        of.reject(value) || (within?(value) ? nil : "#{Spec.show(value, of)} is not in #{Spec.show(lo, of)}#{inclusive ? "..=" : "..<"}#{Spec.show(hi, of)}")
      end

      # The greatest value.
      def last = inclusive ? hi : hi.is_a?(Float) ? hi.prev_float : hi - 1

      # Not `Range#cover?`: a NaN is greater than every other Float.
      def within?(value)
        return false if Spec.compare(value, lo).negative?

        order = Spec.compare(value, hi)
        inclusive ? order <= 0 : order.negative?
      end
    end

    # `Text[1..=500]`, `Bytes[16]`: a size from `lo` to `hi`.
    class Sized < Type
      attr_reader :of, :lo, :hi

      def initialize(of, lo, hi)
        super(:sized)
        @of = of
        @lo = lo
        @hi = hi
      end

      def shown = of.shown

      def strict? = true

      def holds_recursive? = of.holds_recursive?

      def reject(value)
        of.reject(value) || (value.size.between?(lo, hi) ? nil : "#{Spec.show(value, of)} has the size #{value.size}, not #{lo}..=#{hi}")
      end
    end

    def self.between(of, lo, hi, exclusive: false)
      made([:between, of, lo, hi, exclusive]) { Bounded.new(:between, of, lo, hi, !exclusive) }
    end

    def self.sized(of, lo, hi) = made([:sized, of, lo, hi]) { Sized.new(of, lo, hi) }

    # `Ok(value)` or `Err(failure)`.
    def self.outcome(of) = made([:outcome, of]) { Of.new(:outcome, of) }

    # A range as a value.
    def self.interval(of) = made([:interval, of]) { Of.new(:interval, of) }
  end
end
