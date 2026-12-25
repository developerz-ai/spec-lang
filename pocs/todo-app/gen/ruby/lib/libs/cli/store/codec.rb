# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): one declared type's place in the store.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "../types"

module Libs
  module Cli
    module Store
      # The JSON is valid but is not a world of this program, or not the value that somebody was asked for. `at` says where
      # in it, `lines[2].sku`.
      class Malformed < StandardError
        attr_reader :at

        def initialize(message, at = "")
          @at = at
          super(message)
        end
      end

      # It holds a state the app does not store, or none for one it does. The message is the user's.
      class OtherStates < Malformed; end

      # A run of a task lives that another version of the program began. The message is the user's.
      class OtherBody < Malformed; end

      # It is of a later format than this program knows. The message is the user's.
      class OtherFormat < Malformed; end

      # The store does not hold this value: an Int past 2^53, or one nested too deep. Reported as `full`.
      class TooLarge < StandardError; end

      # A value of a declared type as JSON and back: a strict reader (`decode`, from the JSON tree) and the
      # canonical writer (`encode`, appending to a buffer). What each type is written as says
      # libs/cli/real/README.md, for every language.
      module Codec
        # The largest magnitude of a stored Int: a constraint of the store carried as a refusal, not a language rule.
        MAX_INT = 2**53
        NEEDS_ESCAPE = /["\\\u0000-\u001F]/

        class << self
          # How the journal of a run is kept, in an app in which something waits.
          attr_accessor :journal
        end

        module_function

        def malformed(what) = raise(Malformed, what)

        def encode(type, value, out) = Writer.new(out).value(type, value)

        def decode(type, json) = Reader::STORE.value(type, json)

        # Only `"`, `\` and what JSON cannot hold raw are escaped; everything else is raw UTF-8.
        def quote(text, out)
          out << '"'
          out << if text.match?(NEEDS_ESCAPE)
                   text.gsub(NEEDS_ESCAPE) { |c| ['"', "\\"].include?(c) ? "\\#{c}" : format("\\u%04x", c.ord) }
                 else
                   text
                 end
          out << '"'
        end

        # Whether `none` and `Some(value)` could both be null.
        def wrapped?(type) = %i[option unit].include?(Types.base(type.of).kind)

        # The field of a Map's record values that can hold their key: the first, when it is declared with the key's type.
        def key_member(type)
          value = Types.base(type.of)
          _, member, declared = value.fields.first if value.kind == :record
          member if declared.equal?(type.key)
        end

        # Name, member and type of each field of a variant.
        def fields_of(variant) = variant.field_names.zip(variant.members, variant.field_types)
      end

      # Appends values to `out`. `whole`: with every digit of an `Int`, for an answer; a store takes none that a reader of
      # JSON may round.
      class Writer
        def initialize(out, whole: false)
          @out = out
          @whole = whole
        end

        def value(type, value)
          type = Types.base(type)
          case type.kind
          when :int, :range, :id, :word then @out << integer(value)
          when :text, :token then Codec.quote(value, @out)
          # Its nanoseconds have more digits than most readers of JSON keep of a number.
          when :time then Codec.quote(value.to_s, @out)
          when :date, :url, :decimal, :measured then Codec.quote(type.words.text(value), @out)
          when :bool then @out << value.to_s
          when :unit then @out << "null"
          when :sum then variant(value)
          when :record then fields(type.fields, value)
          when :option then option(type, value)
          when :list, :set then sequence(value.to_a) { |item| value(type.of, item) }
          when :tuple then sequence(type.items.zip(value.to_a)) { |of, item| value(of, item) }
          when :map then Codec.journal&.of?(type.of) ? Codec.journal.encode(value, @out) : map(type, value)
          else raise ArgumentError, "a #{type.kind} cannot be kept in a store"
          end
        end

        private

        def integer(value)
          raise TooLarge if !@whole && value.abs > Codec::MAX_INT

          value.to_s
        end

        def sequence(items)
          @out << "["
          items.each_with_index do |item, index|
            @out << "," unless index.zero?
            yield item
          end
          @out << "]"
        end

        def fields(fields, value)
          @out << "{"
          fields.each_with_index do |(name, member, type), index|
            @out << "," unless index.zero?
            @out << '"' << name << '":'
            value(type, value.public_send(member))
          end
          @out << "}"
        end

        def variant(value)
          return @out << '"' << value.variant_name << '"' if value.spec_fields.empty?

          @out << '{"' << value.variant_name << '":'
          fields(Codec.fields_of(value.class), value)
          @out << "}"
        end

        def option(type, value)
          return @out << "null" if value.equal?(Spec::NONE)
          return value(type.of, value.value) unless Codec.wrapped?(type)

          @out << '{"some":'
          value(type.of, value.value)
          @out << "}"
        end

        def map(type, value)
          member = Codec.key_member(type)
          keyed = member && value.to_a.all? { |key, item| item.public_send(member) == key }
          sequence(value.to_a) do |key, item|
            next value(type.of, item) if keyed

            @out << "["
            value(type.key, key)
            @out << ","
            value(type.of, item)
            @out << "]"
          end
        end
      end

      # Reads values, knowing where it stands in what is read. `asked`: from somebody who asks, and may leave out an
      # `Option`: it is `none`. A store has every field.
      Reader = Data.define(:at, :asked) do
        def value(type, json)
          value = read(type, json)
          other(type) unless type.conforms?(value)
          value
        end

        def missing(type) = no("missing: #{Types.wanted(type)}")

        def no(what) = raise(Malformed.new(what, at))

        def under(name) = with(at: at.empty? ? name : "#{at}.#{name}")

        private

        # A whole number as `to_s` writes it.
        def whole?(json) = json.is_a?(String) && json.match?(/\A(?:0|-?[1-9][0-9]*)\z/)

        def other(type) = no("expected #{Types.wanted(type)}")

        def item(index) = with(at: "#{at}[#{index}]")

        def read(declared, json)
          type = Types.base(declared)
          found = case type.kind
                  when :int, :range, :id, :word then integer(json)
                  when :text, :token then json if json.is_a?(String)
                  when :time then time(json)
                  when :date, :url, :decimal, :measured then type.words.read(json) if json.is_a?(String)
                  when :bool then json if [true, false].include?(json)
                  when :unit then return json.nil? ? nil : other(declared)
                  when :sum then variant(type, json)
                  when :record then type.new(*fields(type.fields, json)) if json.is_a?(Hash)
                  when :option then option(type, json)
                  when :list then items(type, json)
                  when :set then set(type, json)
                  when :tuple then tuple(type, json)
                  when :map then Codec.journal&.of?(type.of) ? Codec.journal.decode(json) : map(type, json)
                  else raise ArgumentError, "a #{type.kind} cannot be kept in a store"
                  end
          found.nil? ? other(declared) : found
        end

        def integer(json)
          return unless json.is_a?(Integer)

          json.abs <= Codec::MAX_INT ? json : no("an integer beyond 2^53")
        end

        # In nanoseconds, in the bits of an `Int`.
        def time(json)
          time = Integer(json, 10) if whole?(json)
          time if time && Spec::Ints.fits?(time)
        end

        def items(type, json)
          json.each_with_index.map { |x, index| item(index).value(type.of, x) } if json.is_a?(Array)
        end

        def set(type, json)
          found = items(type, json) or return
          no("an element twice") unless found.uniq.size == found.size
          Spec::Sets.of(found)
        end

        def tuple(type, json)
          return unless json.is_a?(Array) && json.size == type.items.size

          Spec::Tuple.new(type.items.zip(json).each_with_index.map { |(of, x), index| item(index).value(of, x) })
        end

        def fields(fields, json)
          other = json.keys.find { |name| fields.none? { |known, _, _| known == name } }
          under(other).no("no field of this record") if other
          fields.map do |name, _, type|
            next under(name).value(type, json[name]) if json.key?(name)

            asked && Types.base(type).kind == :option ? Spec::NONE : under(name).missing(type)
          end
        end

        def variant(type, json)
          name, inner = json.is_a?(Hash) && json.size == 1 ? json.first : [json, nil]
          variant = type.variants.find { |v| v.variant_name == name }
          return if variant.nil?
          # One without data is a text, any other an object with one in it.
          return if variant.is_a?(Spec::Sum::Constant) ? json.is_a?(Hash) : !inner.is_a?(Hash)

          inner.nil? ? variant : variant.new(*under(name).send(:fields, Codec.fields_of(variant), inner))
        end

        def option(type, json)
          return Spec::NONE if json.nil?
          return Spec::Some.new(value(type.of, json)) unless Codec.wrapped?(type)

          Spec::Some.new(value(type.of, json["some"])) if json.is_a?(Hash) && json.keys == ["some"]
        end

        def map(type, json)
          return unless json.is_a?(Array)

          member = Codec.key_member(type)
          keys = {}
          pairs = json.each_with_index.map do |entry, index|
            key, value = item(index).send(:entry, type, member, entry)
            item(index).no("a key twice") if keys.key?(key)
            keys[key] = true
            [key, value]
          end
          Spec::Maps.of(pairs)
        end

        def entry(type, member, json)
          if member && json.is_a?(Hash)
            value = value(type.of, json)
            return [value.public_send(member), value]
          end
          no("not an entry") unless json.is_a?(Array) && json.size == 2
          [item(0).value(type.key, json[0]), item(1).value(type.of, json[1])]
        end
      end
      Reader::STORE = Reader.new(at: "", asked: false)
    end
  end
end
