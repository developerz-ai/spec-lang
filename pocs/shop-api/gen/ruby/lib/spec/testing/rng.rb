# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: the engine's random numbers.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # SplitMix64, as `spec-lang test` uses it: the same seed draws the same numbers. A 64-bit number is held as two
    # halves of 32 bits, because an Integer past 62 bits is an object, and a run draws millions of numbers.
    class Rng
      HALF = 0xFFFF_FFFF
      MASK = 0xFFFF_FFFF_FFFF_FFFF
      GOLDEN = 0x9E37_79B9_7F4A_7C15
      GOLDEN_HIGH = GOLDEN >> 32
      GOLDEN_LOW = GOLDEN & HALF

      # A multiplier's halves. The upper one counts only modulo 2^32; taken negative, its products stay small.
      MIX = [0xBF58_476D_1CE4_E5B9, 0x94D0_49BB_1331_11EB].map { |m| [(m >> 32) - HALF - 1, m & HALF].freeze }.freeze
      MIX1_HIGH, MIX1_LOW = MIX[0]
      MIX2_HIGH, MIX2_LOW = MIX[1]

      # Up to this many, a remainder is computed on the halves.
      SMALL = 1 << 29

      def initialize(seed)
        @high = (seed >> 32) & HALF
        @low = seed & HALF
      end

      # The seed from which the numbers go on as they do from here.
      def state = (@high << 32) | @low

      def next_u64
        advance
        (@out_high << 32) | @out_low
      end

      def below(count)
        return 0 if count.zero?

        advance
        return ((@out_high << 32) | @out_low) % count if count > SMALL

        (((@out_high % count) << 32) | @out_low) % count
      end

      # Uniform in lo..=hi, from 128 random bits.
      def between(lo, hi)
        return lo if hi <= lo

        count = hi - lo + 1
        return lo + (((next_u64 << 64) | next_u64) % count) if count > SMALL

        advance
        rest = (((@out_high % count) << 32) | @out_low) % count
        advance
        lo + ((((((rest << 32) | @out_high) % count) << 32) | @out_low) % count)
      end

      def chance(num, den) = below(den) < num

      def pick(items) = items[below(items.size)]

      # The seed of run `index` of the check `name`: FNV-1a of the name, mixed with the base seed and the run.
      def self.seed_for(base, name, index)
        hash = Digest.fnv1a(name)
        rotated = ((base << 17) | (base >> 47)) & MASK
        new(hash ^ rotated ^ ((index * GOLDEN) & MASK)).next_u64
      end

      private

      # One step of the state, then its mix, on the halves.
      def advance
        low = @low + GOLDEN_LOW
        @high = high = (@high + GOLDEN_HIGH + (low >> 32)) & HALF
        @low = low &= HALF

        low ^= ((high << 2) | (low >> 30)) & HALF
        high ^= high >> 30
        product = low * MIX1_LOW
        high = ((product >> 32) + (high * MIX1_LOW) + (low * MIX1_HIGH)) & HALF
        low = product & HALF

        low ^= ((high << 5) | (low >> 27)) & HALF
        high ^= high >> 27
        product = low * MIX2_LOW
        high = ((product >> 32) + (high * MIX2_LOW) + (low * MIX2_HIGH)) & HALF
        low = product & HALF

        @out_low = low ^ (((high << 1) | (low >> 31)) & HALF)
        @out_high = high ^ (high >> 31)
      end
    end
  end
end
