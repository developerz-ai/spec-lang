# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: ranges of any ordered type.
# The same in every generated project; change the printer, not this file.

module Spec
  # `lo..=hi` or `lo..<hi` of what Ruby has no Range of: a Float need not compare with another.
  Interval = Data.define(:begin, :end, :inclusive) do
    def exclude_end? = !inclusive
  end

  module Intervals
    # `x in lo..=hi`, by the value order, of an Interval or a Range.
    def self.has?(range, value)
      return false if Spec.compare(value, range.begin).negative?

      order = Spec.compare(value, range.end)
      range.exclude_end? ? order.negative? : order <= 0
    end
  end
end
