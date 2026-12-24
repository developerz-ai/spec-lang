# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: `re"..."`, a table that reads a text once.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"

module Spec
  # A pattern as the compiler made it. `classes` are the first and last code point and the class of each range,
  # ascending; `rows` the next state, by state, by class; `ends` the states a text may end in. It starts in state 0.
  # Two are equal when they are written alike, and they are ordered by their text, the first member.
  Pattern = Data.define(:text, :classes, :rows, :ends) do
    # Whether the whole text is one of the pattern's.
    def match?(whole)
      state = 0
      whole.each_codepoint do |point|
        range = classes.bsearch { |_, last, _| last >= point }
        return false if range.nil? || range.first > point

        state = rows[state][range.last]
      end
      ends.include?(state)
    end

    def inspect = "re\"#{text}\""
  end

  # The patterns of the program, by number.
  module Patterns
    @all = []

    def self.all = @all

    def self.add(text, classes, rows, ends) = @all << Pattern.new(text:, classes:, rows:, ends:)

    def self.at(number) = @all.fetch(number)

    def self.match?(text, pattern) = pattern.match?(text)
  end

  class Type
    REGEX = Scalar.new(:regex, "a Regex", Pattern)
  end
end
