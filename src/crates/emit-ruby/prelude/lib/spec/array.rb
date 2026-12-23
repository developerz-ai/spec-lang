# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: `Array[T, n]`, an Array of one size.
# The same in every generated project; change the printer, not this file.

module Spec
  module Arrays
    # An index as a step into a place.
    Index = Data.define(:index) do
      def item(items) = Arrays.at(items, index)
    end

    module_function

    def index(index) = Index.new(index)

    # The item at an index from 0; an index outside is no index of the type.
    def at(items, index)
      Spec.stop!("E-CLAIM", "the index #{Spec.said(index.to_s)} is not in 0..<#{items.size}") unless index >= 0 && index < items.size
      items.fetch(index)
    end

    def fill(value, count) = Array.new(count, value)
  end
end
