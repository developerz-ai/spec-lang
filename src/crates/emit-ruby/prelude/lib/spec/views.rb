# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: a generic type with an argument that has a claim.
# The same in every generated project; change the printer, not this file.

require_relative "values"

module Spec
  # `Page[Score]`, where `Score` has a claim: the values of `Page[Int]`, whose fields are asked for more. It is a type to
  # check a value against and to draw one from, and has no values of its own.
  module View
    # `Spec::View.of(PageInt, "Page") { [Spec::Type.list(Score)] }`: the types of the fields of a record, or of a
    # sum those of each variant that has fields, by its name.
    def self.of(plain, name, &types)
      (plain.kind == :sum ? OfSum : OfRecord).new(plain, name, types)
    end

    # The type whose values these are.
    attr_reader :plain

    def members = plain.members

    def new(...) = plain.new(...)

    # A view of a record class.
    class OfRecord
      include Record
      include View

      def initialize(plain, name, types)
        @plain = plain
        spec(name, plain.field_names, recursive: plain.recursive?, labels: plain.field_labels, &types)
      end

      def value?(value) = plain.value?(value)
    end

    # A view of a sum's module. A variant without fields is that of the sum itself.
    class OfSum
      include Sum
      include View

      def initialize(plain, name, types)
        @plain = plain
        @types = types
        spec(name, shortest: (plain.shortest.map(&:variant_name) if plain.recursive?))
      end

      def variants
        @variants ||= begin
          types = @types.call
          plain.variants.map { |one| types.key?(one.variant_name) ? OfVariant.new(one, types[one.variant_name]) : one }
        end
      end

      def value?(value) = plain.value?(value)
    end

    # A view of a variant with fields.
    class OfVariant
      include Sum::Fields
      include View

      def initialize(plain, types)
        @plain = plain
        setup(plain.spec_sum, plain.spec_tag, plain.variant_name, plain.field_names, plain.field_labels, -> { types })
      end
    end
  end
end
