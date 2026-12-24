# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: the values that are not plain Ruby values.
# The same in every generated project; change the printer, not this file.
#
# Bool, Int, Text and List are true/false, Integer, a UTF-8 String and an Array. A Set and a Map are a Spec::Set and a
# Spec::Map (spec/prims.rb), which iterate in ascending order of the value order (spec/order.rb).
# `()` is nil. A range is a Range of Integers. A function is a lambda.

module Spec
  # `Some(value)`. `none` is NONE, never nil: `Some(none)` and `none` differ.
  Some = Data.define(:value) do
    # `option else fallback`.
    def or = value
  end

  # The class of `none`.
  class None
    def or = yield

    def inspect = "none"
  end

  NONE = None.new.freeze

  # A trace step's reply: `Ok(value)` or `Err(failure)`.
  Ok = Data.define(:value)
  Err = Data.define(:error)

  # `(a, b)`: an Array that shows and conforms as a tuple.
  class Tuple < Array; end

  # What a record class and a sum's module share with Spec::Type: a value checked against the type.
  module Declared
    # The value, or E-CLAIM: a value outside its type reached a place of that type.
    def check(value, what = "a value")
      reason = reject(value)
      Spec.stop!("E-CLAIM", "#{what}: #{Spec.said(reason)}") if reason
      value
    end

    def conforms?(value) = reject(value).nil?

    # The type whose values are those of this one: another where this is a view of it (spec/views.rb).
    def plain = self

    # As a Spec::Type: a value with fields knows their types.
    def shown = nil

    # The type's own values can hold values of the type.
    def recursive? = @recursive

    def holds_recursive?
      return @holds_recursive unless @holds_recursive.nil?

      @holds_recursive = recursive? || part_types.any?(&:holds_recursive?)
    end
  end

  # What a record class is extended with: its name and field types, for claims, show, order and the libraries.
  module Record
    include Declared

    # `spec "Task", %w[no title]` when a member had to be renamed for Ruby; else the members are the names. `labels` says
    # of each field who may see it, where one is not for all: 1 is `@pii`, 2 `@secret`, 3 both. `layout` says of one some
    # of whose parts say how large others are what they share: the bytes in `room`, unless they come to any number; in
    # `counted`, by its place, each field whose size another says, with the place of that one and the bytes of one item;
    # and the field that is the `rest`.
    def spec(name, field_names = nil, recursive: false, labels: nil, layout: nil, &types)
      @spec_name = name
      @field_names = field_names
      @recursive = recursive
      @field_labels = labels
      @layout = layout
      @types = types
    end

    attr_reader :layout

    def spec_name = @spec_name

    def kind = :record

    def field_names = @field_names ||= members.map(&:to_s)

    def field_types = @field_types ||= @types.call

    def field_labels = @field_labels ||= Array.new(members.size, 0)

    alias part_types field_types

    # [name, member, type] per field, in declared order.
    def fields = @fields ||= field_names.zip(members, field_types)

    def strict?
      return @strict unless @strict.nil?

      @strict = false # a type that holds itself: no claim found on the way round
      @strict = field_types.any?(&:strict?)
    end

    def strict_fields = @strict_fields ||= fields.select { |_, _, type| type.strict? }

    # Raises E-CLAIM when a field breaks its declared type. Every constructor calls it.
    def claim!(record)
      strict_fields.each do |name, member, type|
        reason = type.reject(record.public_send(member))
        Spec.stop!("E-CLAIM", "field `#{name}`: #{Spec.said(reason)}") if reason
      end
    end

    # Whether it is a value of this class, whatever its fields hold.
    def value?(value) = value.is_a?(self)

    def reject(value)
      return "#{Spec.show(value)} is not a #{spec_name}" unless value?(value)

      strict_fields.each do |name, member, type|
        reason = type.reject(value.public_send(member))
        return "field `#{name}`: #{Spec.said(reason)}" if reason
      end
      nil
    end
  end

  # What a sum's module is extended with: `Open = variant("Open")`, `Held = variant("Held", :by) { [TEXT] }`.
  module Sum
    include Declared

    # `shortest` names the variants with the fewest values inside one another, when the sum can hold itself.
    def spec(name, shortest: nil)
      @spec_name = name
      @recursive = !shortest.nil?
      @shortest_names = shortest
    end

    def spec_name = @spec_name

    def kind = :sum

    def variants = @variants ||= []

    def shortest = @shortest ||= variants.select { |v| @shortest_names.include?(v.variant_name) }

    # Whether a variant has fields.
    def data? = !variants.all?(Constant)

    def part_types = variants.grep_v(Constant).flat_map(&:field_types)

    # A variant without fields is one frozen value; one with fields is a Data class.
    # `claims`: the type of one of its fields can refuse a value. `labels`: as those of a record.
    def variant(name, *members, field_names: nil, claims: false, labels: nil, &types)
      made = members.empty? ? Constant.new(self, variants.size, name) : fielded(name, members, field_names, labels, types)
      made.include(Claimed) if claims
      variants << made
      made
    end

    def strict?
      return @strict unless @strict.nil?

      @strict = false
      @strict = part_types.any?(&:strict?)
    end

    # Whether it is one of the variants, whatever its fields hold.
    def value?(value) = value.respond_to?(:spec_sum) && value.spec_sum.equal?(self)

    def reject(value)
      return "#{Spec.show(value)} is not a #{spec_name}" unless value?(value)

      value.is_a?(Constant) ? nil : variants[value.spec_tag].reject_fields(value)
    end

    private

    def fielded(name, members, field_names, labels, types)
      sum = self
      tag = variants.size
      Data.define(*members) do
        extend Fields
        include Fielded

        setup(sum, tag, name, field_names, labels, types)
      end
    end

    # A variant without fields.
    class Constant
      attr_reader :spec_sum, :spec_tag, :variant_name

      def initialize(sum, tag, name)
        @spec_sum = sum
        @spec_tag = tag
        @variant_name = name
        freeze
      end

      def spec_fields = []

      def inspect = variant_name
    end

    # Class side of a variant with fields.
    module Fields
      attr_reader :spec_sum, :spec_tag, :variant_name

      def setup(sum, tag, name, field_names, labels, types)
        @spec_sum = sum
        @spec_tag = tag
        @variant_name = name
        @field_names = field_names
        @field_labels = labels
        @types = types
      end

      def field_names = @field_names ||= members.map(&:to_s)

      def field_types = @field_types ||= @types.call

      def field_labels = @field_labels ||= Array.new(members.size, 0)

      def strict_fields
        @strict_fields ||= field_names.zip(members, field_types).select { |_, _, type| type.strict? }
      end

      def reject_fields(value)
        strict_fields.each do |name, member, type|
          reason = type.reject(value.public_send(member))
          return "field `#{name}`: #{Spec.said(reason)}" if reason
        end
        nil
      end

      def claim!(value)
        reason = reject_fields(value)
        Spec.stop!("E-CLAIM", reason) if reason
      end
    end

    # Every constructor of a variant checks its fields.
    module Claimed
      def initialize(...)
        super
        self.class.claim!(self)
      end
    end

    # Instance side of a variant with fields.
    module Fielded
      def spec_sum = self.class.spec_sum

      def spec_tag = self.class.spec_tag

      def variant_name = self.class.variant_name

      def spec_fields = deconstruct
    end
  end

  # `value.name` on a sum: `members` has the member of each variant, nil for one without such a field.
  def self.field(value, name, members)
    member = members[value.spec_tag]
    stop!("E-TYPE-MISMATCH", "#{said(show(value))} has no field `#{name}`") if member.nil?
    value.public_send(member)
  end

  # A call of a rule as a trace records it. `rule` is the program's Spec::Rule.
  Event = Data.define(:rule, :args) do
    # `s.event.no`: the argument of that name; a rule without it stops.
    def arg(name)
      index = rule.params.index { |param| param.name == name }
      Spec.stop!("E-TYPE-MISMATCH", "the event has no argument `#{name}`") if index.nil?
      args.fetch(index)
    end

    def call_of?(qualified) = rule.name == qualified
  end

  # One step of a trace: the call, its reply, the world before and after, the time. Without a clock it is always 0.
  Step = Data.define(:event, :reply, :before, :after, :at) do
    def initialize(at: 0, **) = super
  end

  # A trace: its steps, and the start world followed by the world after each step. `tail` is what comes after the last one,
  # nil where nobody looked.
  Trace = Data.define(:steps, :states, :tail) do
    def initialize(tail: nil, **) = super
  end
end
