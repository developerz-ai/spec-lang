# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: the values a draw may take again, or draw near.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What a check and all it reaches is written with. `consts` gives [type, value] for each constant with a written type.
    # `decimals` are its other numbers, each a Rational.
    Mentions = Struct.new(:ints, :texts, :times, :dates, :urls, :decimals, :consts, keyword_init: true)

    # Whether a value of the type may be drawn again: a number, a text, an id, a record, a sum with data, under any
    # name and claim. Of the others every value comes soon, or what they hold is drawn again.
    def self.repeats?(type)
      case type.kind
      when :int, :range, :time, :date, :word, :decimal, :exact, :float,
           :text, :bytes, :sized, :token, :url, :id, :where, :record then true
      when :alias, :between, :measured then repeats?(type.of)
      when :sum then type.data?
      else false
      end
    end

    # Values by the type they stand at, in the order they were seen: those of a world, of the call that led to it, of
    # the constants a check reaches, or those drawn a moment ago.
    class Seen
      # `ints` stand at `Int`, at a range or at a machine word, `times` at `Time`, `dates` at `Date`, `amounts` at
      # decimals and money, each as a Rational, `floats` at `Float`, the finite ones, and `texts` at `Text`; with a range
      # or a unit or without.
      attr_reader :ints, :times, :dates, :amounts, :floats, :texts

      # The value of each place, then what it holds, in order: [type, value], or [type, value, labels].
      def self.all(places, under = 0)
        new(under).tap do |seen|
          places.each { |type, value, labels = 0| seen.within(type, value) if seen.knows?(labels) }
        end
      end

      # The places of a world: the value of every state that the program has written down, at the state's type. Who owns
      # what, and what a device says, are no values that a program has.
      def self.places(program, world)
        states = program.states.zip(world.deconstruct).select { |state, _| state.declared? }
        states.map { |state, value| [state.type, value, state.labels] }
      end

      # `under` are the labels of the place that they are for.
      def initialize(under = 0)
        @under = under
        @ints = []
        @times = []
        @dates = []
        @amounts = []
        @floats = []
        @texts = []
        @typed = {}.compare_by_identity
      end

      def of(type) = @typed.fetch(type, NOTHING)

      NOTHING = [].freeze

      # Whether a value with these labels is there: only where all of them are.
      def knows?(labels) = (labels | @under) == @under

      # A value alone, not what it holds.
      def add(type, value)
        count(type, value)
        (@typed[type] ||= []) << value
      end

      def within(type, value)
        add(type, value) if Testing.repeats?(type)
        case type.kind
        when :where then within(type.base, value)
        when :alias, :sized then within(type.of, value)
        when :option then within(type.of, value.value) if value.is_a?(Some)
        when :list, :array, :set then value.each { |item| within(type.of, item) }
        when :map then value.each { |key, item| parts([type.key, type.of], [key, item]) }
        when :tuple then parts(type.items, value)
        when :record then fields(type, value.deconstruct)
        when :sum then fields(type.variants[value.spec_tag], value.spec_fields) unless value.is_a?(Sum::Constant)
        end
      end

      private

      def count(type, value)
        case type.kind
        when :int, :range, :word then @ints << value
        when :time then @times << value
        when :date then @dates << value
        when :decimal then @amounts << Rational(value, 10**type.scale)
        when :exact then @amounts << value
        when :float then @floats << value if value.finite?
        when :text then @texts << value
        when :between, :measured then count(type.of, value)
        end
      end

      def parts(types, values) = types.zip(values) { |type, value| within(type, value) }

      def fields(of, values)
        labels = of.field_labels
        of.field_types.each_with_index { |type, i| within(type, values[i]) if knows?(labels[i]) }
      end
    end

    # What is there for a place under each set of labels.
    class Sights
      def initialize(places = [])
        @sets = Array.new(Spec.hides_values? ? 4 : 1) { |under| Seen.all(places, under) }
      end

      def from(labels) = @sets.fetch(labels)

      # A value alone, not what it holds, of a place with these labels.
      def add(labels, type, value)
        @sets.each { |seen| seen.add(type, value) if seen.knows?(labels) }
      end
    end
  end
end
