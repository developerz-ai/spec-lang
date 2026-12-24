# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: sized integers, each an Integer inside its range.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"

module Spec
  # What the overflow forms and the bit operations of `u8 .. i64` need: the low bits of an Int of any size.
  module Words
    module_function

    # The low `bits` bits, read as two's complement when signed.
    def wrap(number, bits, signed)
      low = number[0, bits]
      signed && low[bits - 1] == 1 ? low - (1 << bits) : low
    end

    def wrap_mul(a, b, bits, signed) = wrap(a * b, bits, signed)

    # What is in an atomic place after `replace_if`: `now` where `old` was there, else it fails.
    def replace_if(there, old, now) = there == old ? now : Spec.fail!("Changed")

    def wrap_pow(a, b, bits, signed)
      Spec.stop!("E-CLAIM", "a negative exponent") if b.negative?
      wrap(a.pow(b, 1 << bits), bits, signed)
    end

    def wrap_shl(number, by, bits, signed) = wrap(number << shift(by, bits), bits, signed)

    def wrap_shr(number, by, bits) = number >> shift(by, bits)

    def shift(by, bits)
      Spec.stop!("E-CLAIM", "a shift of #{bits} bits by #{Spec.said(by.to_s)}") unless by.between?(0, bits - 1)
      by
    end

    def trailing_zeros(number, bits)
      low = number[0, bits]
      low.zero? ? bits : (low & -low).bit_length - 1
    end

    def leading_zeros(number, bits) = bits - number[0, bits].bit_length

    def count_ones(number, bits) = number[0, bits].digits(2).sum
  end

  class Type
    # `u8 .. i64`, by name.
    def self.word(name)
      made([:word, name]) do
        bits = name[1..].to_i
        least = name.start_with?("i") ? -(1 << (bits - 1)) : 0
        number = Scalar.new(:word, name, Integer) { |value| "#{value}#{name}" }
        Bounded.new(:word, number, least, least + (1 << bits) - 1, true)
      end
    end
  end
end
