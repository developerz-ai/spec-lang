# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: traces that stay with a few things.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What a close trace is about: some of the rules, and a few of the things that the world holds. What a program does wrong
    # shows mostly in several calls about the same thing, and calls drawn from all there is seldom meet. Some of the rules,
    # since other mistakes show only where nobody does one of them.
    class Close
      # The things of one type (Thing): those that the trace knows, and how many it may.
      Few = Struct.new(:thing, :most, :known)

      # Of the trace with this number; nil where that is as any other.
      def self.draw(rng, law, index)
        return if index % 4 < 2

        some = law.traced.select { rng.chance(1, 2) }
        things = law.things.map { |thing| Few.new(thing, 1 + rng.below(3), []) }
        new(some.empty? ? law.traced : some, things)
      end

      # The names of the rules it calls.
      attr_reader :rules

      def initialize(rules, things)
        @rules = rules
        @things = things
      end

      # While it knows fewer things of a type than it may, one more of those that are there joins them.
      def looks(world, rng)
        @things.each do |few|
          while few.known.size < few.most
            others = few.thing.states.flat_map { |state| keys(world.public_send(state)) }.uniq - few.known
            break if others.empty?

            few.known << rng.pick(others)
          end
        end
      end

      # In a list, what this parameter of the rule is about; nil where it is drawn as in any trace.
      def argument(rule, param, generator, rng)
        few = @things.find { |one| one.thing.params.include?([rule.name, param]) }
        return if few.nil? || few.known.empty?

        [rng.pick(few.known)] if few.known.size == few.most || generator.keeps?
      end

      private

      def keys(state) = state.is_a?(Spec::Map) ? state.keys : state.to_a
    end
  end
end
