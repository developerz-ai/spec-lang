# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: what a passing check saw, in 16 hex digits.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # FNV-1a, 64 bits, over lines each ended by a line feed. Equal digests mean that two programs drew the same
    # arguments and gave the same values, so a judge can compare more than verdicts.
    class Digest
      OFFSET = 0xcbf2_9ce4_8422_2325
      # The prime is 2^40 + LOW.
      LOW = 0x1b3
      HALF = 0xFFFF_FFFF

      def self.fnv1a(text)
        high, low = mix(OFFSET >> 32, OFFSET & HALF, text)
        (high << 32) | low
      end

      # The hash as two halves of 32 bits, so that every number on the way fits a machine word.
      def self.mix(high, low, text)
        text.each_byte do |byte|
          low ^= byte
          product = low * LOW
          high = ((high * LOW) + (product >> 32) + (low << 8)) & HALF
          low = product & HALF
        end
        [high, low]
      end

      def initialize
        @high = OFFSET >> 32
        @low = OFFSET & HALF
      end

      def line(text)
        @high, @low = Digest.mix(@high, @low, "#{text}\n")
      end

      # What a step or a row gave: a value of the type, or the Failure that refused it.
      def reply(got, type = nil) = line(Spec.show(got, type))

      # Parameters and their arguments, states and their values.
      def values(params, values) = params.zip(values) { |param, value| line("#{param.name} = #{Spec.show(value, param.type)}") }

      # Every state that the program has written down.
      def world(program, world)
        states = program.states.reject { |state| state.hidden? || state.ledger? }
        values(states, states.map { |state| world.public_send(state.member) })
      end

      def to_s = format("%08x%08x", @high, @low)
    end
  end
end
