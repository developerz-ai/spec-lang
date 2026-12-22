# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: the values a draw may take again, or draw near.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What a check and all it reaches is written with. `consts` gives [type, value] for each constant with a written type.
    Mentions = Data.define(:ints, :texts, :times, :consts)

    # Whether a value of the type may be drawn again: a number, a text, a record, a sum with data, under any name and
    # claim. Of the others every value comes soon, or what they hold is drawn again.
    def self.repeats?(type)
      case type.kind
      when :int, :range, :time, :text, :where, :record then true
      when :alias, :between then repeats?(type.of)
      when :sum then type.variants.any?(Class)
      else false
      end
    end

    # Values by the type they stand at, in the order they were seen: those of a world, of the call that led to it, of
    # the constants a check reaches, or those drawn a moment ago.
    class Seen
      # `ints` stand at `Int` or at a range, `times` at `Time` or a range of it, `texts` at `Text`.
      attr_reader :ints, :times, :texts

      # The value of each [type, value], then what it holds, in order.
      def self.all(places) = new.tap { |seen| places.each { |type, value| seen.within(type, value) } }

      # The places of a world: every state's value at the state's type.
      def self.places(program, world) = program.states.map(&:type).zip(world.deconstruct)

      def initialize
        @ints = []
        @times = []
        @texts = []
        @typed = {}.compare_by_identity
      end

      def of(type) = @typed.fetch(type, NOTHING)

      NOTHING = [].freeze

      # A value alone, not what it holds.
      def add(type, value)
        case type.kind
        when :int, :range then @ints << value
        when :time then @times << value
        when :between then @times << value if type.of.kind == :time
        when :text then @texts << value
        end
        (@typed[type] ||= []) << value
      end

      def within(type, value)
        add(type, value) if Testing.repeats?(type)
        case type.kind
        when :where then within(type.base, value)
        when :alias then within(type.of, value)
        when :option then within(type.of, value.value) if value.is_a?(Some)
        when :list, :set then value.each { |item| within(type.of, item) }
        when :map then value.each { |key, item| parts([type.key, type.of], [key, item]) }
        when :tuple then parts(type.items, value)
        when :record then parts(type.field_types, value.deconstruct)
        when :sum then parts(value.class.field_types, value.spec_fields) unless value.is_a?(Sum::Constant)
        end
      end

      private

      def parts(types, values) = types.zip(values) { |type, value| within(type, value) }
    end
  end
end
