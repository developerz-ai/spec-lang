# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the journal of a run in the store.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "codec"

module Libs
  module Cli
    module Store
      # What each step of a run gave, by its place. libs/cli/real/README.md says it for every language.
      class Journal
        STEP = Spec::Type.list(Spec::Type::INT)

        # `entry` is the type of what a journal keeps, a variant for each step of the program and one for the beginning of a
        # block; `sites` the name of each step and the type of what it gives, by the number of the variant, `errors` the types of the data of those
        # that have some: a hash by the names of a record, or a list.
        def initialize(entry, sites, errors)
          @entry = entry
          @sites = sites
          @errors = errors
        end

        def of?(type) = @entry.equal?(type)

        def encode(journal, out)
          out << "["
          journal.to_a.each_with_index do |(step, entry), index|
            out << "," unless index.zero?
            out << '{"step":'
            Codec.encode(STEP, step, out)
            encode_entry(entry, out)
            out << "}"
          end
          out << "]"
        end

        def decode(json)
          Codec.malformed("a journal") unless json.is_a?(Array)
          pairs = json.map { |item| pair(item) }
          Codec.malformed("a step twice") unless pairs.map(&:first).uniq.size == pairs.size
          Spec::Maps.of(pairs)
        end

        private

        def encode_entry(entry, out)
          given = entry.spec_fields.first
          name, type = @sites[entry.spec_tag]
          if name.nil?
            out << ',"began":'
            return Codec.encode(Spec::Type::TIME, given, out)
          end
          out << ',"site":'
          Codec.quote(name, out)
          return encode_error(given.error, out << ',"fails":') if given.is_a?(Spec::Err)

          Codec.encode(type, given.value, out << ',"ok":')
        end

        # `"NoQuote"`, or its data by names or by places: `{"Lost":{"why":"strike"}}`, `{"Late":[3]}`.
        def encode_error(failure, out)
          types = @errors[failure.name]
          return Codec.quote(failure.name, out) if types.nil?

          names = types.is_a?(Hash) ? types.keys : []
          all = types.is_a?(Hash) ? types.values : types
          out << '{"' << failure.name << '":' << (names.any? ? "{" : "[")
          all.zip(failure.data).each_with_index do |(type, value), index|
            out << "," unless index.zero?
            out << '"' << names[index] << '":' if names.any?
            Codec.encode(type, value, out)
          end
          out << (names.any? ? "}}" : "]}")
        end

        def pair(json)
          Codec.malformed("an entry") unless json.is_a?(Hash) && json.key?("step")
          [Codec.decode(STEP, json["step"]), decode_entry(json)]
        end

        def decode_entry(json)
          if json.keys.sort == %w[began step]
            return @entry.variants.last.new(Codec.decode(Spec::Type::TIME, json["began"]))
          end

          kind = (json.keys - %w[site step]).first
          Codec.malformed("an entry") unless json.size == 3 && json["site"] && %w[ok fails].include?(kind)
          tag = @sites.index { |name, _| name == json["site"] } or Codec.malformed("an unknown step")
          variant = @entry.variants.fetch(tag)
          return variant.new(Spec::Err.new(decode_error(json["fails"]))) if kind == "fails"

          type = @sites.dig(tag, 1)
          value = Codec.decode(type, json["ok"])
          Codec.malformed("a step gave what is not of its type") unless type.conforms?(value)
          variant.new(Spec::Ok.new(value))
        end

        def decode_error(json)
          if json.is_a?(String)
            Codec.malformed("an error without its data") if @errors.key?(json)
            return Spec::Failure.new(json)
          end
          Codec.malformed("an error") unless json.is_a?(Hash) && json.size == 1
          name, data = json.first
          types = @errors[name] or Codec.malformed("an unknown error")
          Codec.malformed("the data of an error") unless data.is_a?(types.class) && data.size == types.size
          values = types.is_a?(Hash) ? types.keys.map { |field| data.fetch(field) { Codec.malformed("data") } } : data
          types = types.values if types.is_a?(Hash)
          Spec::Failure.new(name, types.zip(values).map { |type, value| Codec.decode(type, value) }, types)
        end
      end
    end
  end
end
