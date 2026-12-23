# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: the engine's value generator.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # Values a generator may reuse: the keys of each state declared `Map[K, V]` and the elements of each declared
    # `Set[K]`, by exactly that type.
    class Pools
      def self.from_worlds(program, worlds)
        pools = new
        program.states.each do |state|
          type = state.type
          case type.kind
          when :map then pools.add(type.key, worlds.flat_map { |world| world.public_send(state.member).keys })
          when :set then pools.add(type.of, worlds.flat_map { |world| world.public_send(state.member).to_a })
          end
        end
        pools
      end

      def initialize
        @pools = {}.compare_by_identity
        @sorted = {}.compare_by_identity
      end

      def add(type, values)
        (@pools[type] ||= []).concat(values)
        @sorted.delete(type)
      end

      # The values of exactly this type, ascending, or nil when there are none.
      def get(type)
        return nil unless @pools.key?(type)

        values = @sorted[type] ||= Spec.sort(@pools[type].uniq)
        values.empty? ? nil : values
      end

      EMPTY = new.freeze
    end

    # Draws values of a declared type exactly as the engine does, so a seed reproduces its run here.
    class Generator
      TRIES = 400
      # How many values of recursive types may be nested in one another before a draw takes the shortest way out.
      DEPTH = 5
      EDGES = [
        0, 1, -1, 2_147_483_647, 2_147_483_648, 9_007_199_254_740_992, 9_007_199_254_740_993,
        9_223_372_036_854_775_807, 9_223_372_036_854_775_808, -9_223_372_036_854_775_808, 18_446_744_073_709_551_616
      ].freeze
      WORD = "abcdefghijklmnopqrstuvwxyz0123456789-".chars.freeze
      MIX = [
        "a", "Z", " ", "\t", "\n", "é", "ß", "中", "😀", "\u3000", "\u0085", "\u00A0", "\u200B", "\uFEFF",
        "\u007F", "\u0001", '"', "\\", "{", "}", "#", "-"
      ].freeze

      def initialize(rng) = @rng = rng

      # The value of one parameter or one state.
      def draw(type, pools = Pools::EMPTY)
        @left = DEPTH
        value(type, pools)
      end

      private

      # Half the time a value of the type's pool when it has one, else a fresh one. Only a claim can refuse a value:
      # the parts of any other type are drawn to conform.
      def value(type, pools)
        return candidate(type, pools) unless type.kind == :where

        TRIES.times do
          drawn = candidate(type, pools)
          return drawn if type.holds?(drawn)
        end
        Spec.stop!("E-GEN", "no value of the type found in #{TRIES} tries")
      end

      def candidate(type, pools)
        pool = pools.get(type)
        pool && @rng.chance(1, 2) ? @rng.pick(pool) : fresh(type, pools)
      end

      def fresh(type, pools)
        case type.kind
        when :record then inside(type) { type.new(*type.field_types.map { |field| value(field, pools) }) }
        when :range then in_range(type)
        when :int then int
        when :bool then @rng.chance(1, 2)
        when :text then text
        when :alias then value(type.of, pools)
        when :where then value(type.base, pools)
        when :sum then variant(type, pools)
        when :option then ends?(type) || @rng.chance(1, 3) ? NONE : Some.new(value(type.of, pools))
        when :list then Array.new(count(type)) { value(type.of, pools) }
        when :set then Sets.of(Array.new(count(type)) { value(type.of, pools) })
        when :map then Maps.of(Array.new(count(type)) { [value(type.key, pools), value(type.of, pools)] })
        when :tuple then Tuple.new(type.items.map { |item| value(item, pools) })
        when :unit then nil
        else Spec.stop!("E-GEN", "no value of a #{type.kind} can be drawn")
        end
      end

      # The parts of a value of a recursive type are one level deeper than it.
      def inside(type)
        return yield unless type.recursive?

        around = @left
        @left -= 1 if @left.positive?
        made = yield
        @left = around
        made
      end

      # Too deep for a collection of values that could go deeper still.
      def ends?(type) = @left.zero? && type.holds_recursive?

      def count(type) = ends?(type) ? 0 : @rng.below(4)

      def variant(type, pools)
        variants = @left.zero? && type.recursive? ? type.shortest : type.variants
        chosen = variants.fetch(@rng.below(variants.size))
        return chosen unless chosen.is_a?(Class)

        inside(type) { chosen.new(*chosen.field_types.map { |field| value(field, pools) }) }
      end

      def in_range(type)
        return @rng.chance(1, 2) ? type.lo : type.last if @rng.chance(1, 5)

        @rng.between(type.lo, type.last)
      end

      def int
        case @rng.below(100)
        when 0...35 then @rng.between(0, 10)
        when 35...55 then @rng.between(11, 100)
        when 55...70 then @rng.between(-10, -1)
        when 70...80 then @rng.pick(EDGES)
        when 80...90 then @rng.between(101, 1 << 62)
        else -@rng.between(11, 1 << 62)
        end
      end

      def text
        case @rng.below(4)
        when 0 then Array.new(1 + @rng.below(8)) { @rng.pick(WORD) }.join
        when 1 then Array.new(@rng.below(13)) { (32 + @rng.below(95)).chr(Encoding::UTF_8) }.join
        when 2 then Array.new(@rng.below(9)) { @rng.pick(MIX) }.join
        else ""
        end
      end
    end
  end
end
