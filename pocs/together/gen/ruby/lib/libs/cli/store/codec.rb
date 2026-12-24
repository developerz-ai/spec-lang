# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): one declared type's place in the store.
# The same in every app that uses `cli`; change the library, not this file.

module Libs
  module Cli
    module Store
      # The JSON is valid but is not a world of this program.
      class Malformed < StandardError; end

      # It holds a state the app does not store, or none for one it does. The message is the user's.
      class OtherStates < Malformed; end

      # A run of a task lives that another version of the program began. The message is the user's.
      class OtherBody < Malformed; end

      # The store does not hold this value: an Int past 2^53, or one nested too deep. Reported as `full`.
      class TooLarge < StandardError; end

      # A value of a declared type as JSON and back: a strict reader (`decode`, from the JSON tree) and the
      # canonical writer (`encode`, appending to a buffer). What each type is written as says
      # libs/cli/real/README.md, for every language.
      module Codec
        # The largest magnitude of a stored Int: a constraint of the store carried as a refusal, not a language rule.
        MAX_INT = 2**53
        NEEDS_ESCAPE = /["\\\u0000-\u001F]/
        # A whole number as `to_s` writes it.
        WHOLE = /\A(?:0|-?[1-9][0-9]*)\z/

        module_function

        def malformed(what) = raise(Malformed, what)

        # The type under its names and claims.
        def base(type)
          type = type.kind == :alias ? type.of : type.base while %i[alias where].include?(type.kind)
          type
        end

        def encode(type, value, out)
          type = base(type)
          case type.kind
          when :int, :range then out << integer(value)
          when :text then quote(value, out)
          # Its nanoseconds have more digits than most readers of JSON keep of a number.
          when :time then quote(value.to_s, out)
          when :date, :url then quote(type.words.text(value), out)
          when :bool then out << value.to_s
          when :unit then out << "null"
          when :sum then encode_variant(value, out)
          when :record then encode_fields(type.fields, value, out)
          when :option then encode_option(type, value, out)
          when :list, :set then sequence(value.to_a, out) { |item| encode(type.of, item, out) }
          when :tuple then sequence(value.each_index.to_a, out) { |i| encode(type.items[i], value[i], out) }
          when :map then encode_map(type, value, out)
          else raise ArgumentError, "a #{type.kind} cannot be kept in a store"
          end
        end

        def decode(type, json)
          value = decode_base(base(type), json)
          malformed("claim") unless type.conforms?(value)
          value
        end

        def decode_base(type, json)
          case type.kind
          when :int, :range then json.is_a?(Integer) && json.abs <= MAX_INT ? json : malformed("integer")
          when :text then json.is_a?(String) ? json : malformed("text")
          when :time then json.is_a?(String) && json.match?(WHOLE) ? Integer(json, 10) : malformed("time")
          when :date, :url then (json.is_a?(String) && type.words.read(json)) || malformed(type.kind.to_s)
          when :bool then [true, false].include?(json) ? json : malformed("boolean")
          when :unit then json.nil? ? nil : malformed("null")
          when :sum then decode_variant(type, json)
          when :record then type.new(*decode_fields(type.fields, json))
          when :option then decode_option(type, json)
          when :list then array(json).map { |item| decode(type.of, item) }
          when :set then distinct(array(json).map { |item| decode(type.of, item) })
          when :tuple then decode_tuple(type, json)
          when :map then decode_map(type, json)
          # What a step of a task gave: the journal of an attempt ends with its turn.
          when :plain, :outcome then malformed("a journal")
          else raise ArgumentError, "a #{type.kind} cannot be kept in a store"
          end
        end

        def integer(value)
          raise TooLarge if value.abs > MAX_INT

          value.to_s
        end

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

        def sequence(items, out)
          out << "["
          items.each_with_index do |item, index|
            out << "," unless index.zero?
            yield item
          end
          out << "]"
        end

        def array(json) = json.is_a?(Array) ? json : malformed("array")

        def distinct(items)
          malformed("value twice") unless items.uniq.size == items.size
          Spec::Sets.of(items)
        end

        def encode_fields(fields, value, out)
          out << "{"
          fields.each_with_index do |(name, member, type), index|
            out << "," unless index.zero?
            out << '"' << name << '":'
            encode(type, value.public_send(member), out)
          end
          out << "}"
        end

        def decode_fields(fields, json)
          malformed("keys") unless json.is_a?(Hash) && json.size == fields.size
          fields.map { |name, _, type| decode(type, json.fetch(name) { malformed("no #{name}") }) }
        end

        def variant_fields(variant) = variant.field_names.zip(variant.members, variant.field_types)

        def encode_variant(value, out)
          return out << '"' << value.variant_name << '"' if value.spec_fields.empty?

          out << '{"' << value.variant_name << '":'
          encode_fields(variant_fields(value.class), value, out)
          out << "}"
        end

        def decode_variant(type, json)
          name, fields = json.is_a?(Hash) && json.size == 1 ? json.first : [json, nil]
          variant = type.variants.find { |v| v.variant_name == name } or malformed("variant")
          malformed("variant") unless variant.is_a?(Spec::Sum::Constant) == fields.nil?
          fields.nil? ? variant : variant.new(*decode_fields(variant_fields(variant), fields))
        end

        # Whether `none` and `Some(value)` could both be null.
        def wrapped?(type) = %i[option unit].include?(base(type.of).kind)

        def encode_option(type, value, out)
          return out << "null" if value.equal?(Spec::NONE)
          return encode(type.of, value.value, out) unless wrapped?(type)

          out << '{"some":'
          encode(type.of, value.value, out)
          out << "}"
        end

        def decode_option(type, json)
          return Spec::NONE if json.nil?
          return Spec::Some.new(decode(type.of, json)) unless wrapped?(type)

          malformed("option") unless json.is_a?(Hash) && json.keys == ["some"]
          Spec::Some.new(decode(type.of, json["some"]))
        end

        def decode_tuple(type, json)
          malformed("tuple") unless array(json).size == type.items.size
          Spec::Tuple.new(type.items.zip(json).map { |item, value| decode(item, value) })
        end

        # The field of a Map's record values that can hold their key: the first, when it is declared with the key's type.
        def key_member(type)
          value = base(type.of)
          _, member, declared = value.fields.first if value.kind == :record
          member if declared.equal?(type.key)
        end

        def encode_map(type, value, out)
          member = key_member(type)
          keyed = member && value.to_a.all? { |key, item| item.public_send(member) == key }
          sequence(value.to_a, out) do |key, item|
            next encode(type.of, item, out) if keyed

            out << "["
            encode(type.key, key, out)
            out << ","
            encode(type.of, item, out)
            out << "]"
          end
        end

        def decode_map(type, json)
          member = key_member(type)
          pairs = array(json).map do |item|
            next pair(type, item) unless member && item.is_a?(Hash)

            value = decode(type.of, item)
            [value.public_send(member), value]
          end
          malformed("key twice") unless pairs.map(&:first).uniq.size == pairs.size
          Spec::Maps.of(pairs)
        end

        def pair(type, json)
          malformed("pair") unless array(json).size == 2
          [decode(type.key, json[0]), decode(type.of, json[1])]
        end
      end
    end
  end
end
