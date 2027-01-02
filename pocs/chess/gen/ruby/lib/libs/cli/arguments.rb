# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): an argument's text to a value of a declared type.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "types"

module Libs
  module Cli
    # The arguments are not a call of any rule. The message is the line after "error: ".
    class UsageError < StandardError; end

    # A parameter's type has no command-line form (a record, a List, a Map).
    class NoForm < StandardError; end

    # One argument's text as a value of a declared type: an Int is ASCII digits (leading zeros allowed, any
    # length), a Text is the text as given, a Bool is `true` or `false`, a Time, a Date and a Url are as in a literal, a
    # sum without data is a variant's name or its word; then the type's claim. A value outside the type is no value.
    module Arguments
      DIGITS = /\A-?[0-9]+\z/
      module_function

      # [value], or nil when the text is not of the type.
      def parse(type, text)
        return nil unless text.valid_encoding?

        found = read(type, text)
        found && type.conforms?(found.first) ? found : nil
      end

      def read(type, text)
        case type.kind
        when :alias, :sized then read(type.of, text)
        when :where then read(type.base, text)
        when :int, :range, :id, :word then text.match?(DIGITS) ? [Integer(text, 10)] : nil
        when :text, :token then [text.frozen? ? text : text.dup.freeze]
        when :bool then %w[true false].include?(text) ? [text == "true"] : nil
        when :time, :date, :url, :decimal, :measured
          value = type.words.read(text)
          value.nil? ? nil : [value]
        when :sum
          variant = type.variants.find { |one| one.variant_name == text } || words(type)[text]
          variant && [variant]
        else raise NoForm, "a #{type.kind} has no command-line form"
        end
      end

      # A sum's variants by their words: the name in lower case, or the name itself where two are the same in lower case.
      # Only a sum with no data has a form.
      def words(type)
        raise NoForm, "a sum with data has no command-line form" if type.data?

        same = type.variants.group_by { |variant| variant.variant_name.downcase }
        type.variants.to_h do |variant|
          low = variant.variant_name.downcase
          [same[low].one? ? low : variant.variant_name, variant]
        end
      end

      # The type's name in the help: `[--tags <tag>]`.
      def name(type)
        case type.kind
        when :alias then type.name
        when :where then name(type.base)
        when :sum, :record then type.spec_name
        when :option, :set then name(type.of)
        when :int, :range then "Int"
        else Types.wanted(type)
        end
      end

      # What stands for a value in the help: `low|normal|high` for a sum, those that are of the type, else `<tag>`.
      def placeholder(type)
        base = Types.base(type)
        taken = base.kind == :sum ? words(base).keys.select { |word| taken?(type, word) } : []
        taken.empty? ? "<#{name(type).downcase}>" : taken.join("|")
      end

      # A claim that stops says no.
      def taken?(type, word)
        !parse(type, word).nil?
      rescue Spec::Stop
        false
      end
    end
  end
end
