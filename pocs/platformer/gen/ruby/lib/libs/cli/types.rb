# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): what is asked of a declared type, whoever asks.
# The same in every app that uses `cli`; change the library, not this file.

module Libs
  module Cli
    module Types
      module_function

      # The type under its names, sizes and claims.
      def base(type)
        type = type.kind == :where ? type.base : type.of while %i[alias sized where].include?(type.kind)
        type
      end

      # A type as whoever has to send a value of it reads it, its names taken apart: `Text where self.size > 0`.
      def wanted(type)
        case type.kind
        when :alias then wanted(type.of)
        when :where then "#{wanted(type.base)} where #{type.text}"
        when :word then type.of.name
        when :range then "#{type.lo}#{type.inclusive ? "..=" : "..<"}#{type.hi}"
        when :sized then "#{wanted(type.of)}[#{type.lo == type.hi ? type.lo : "#{type.lo}..=#{type.hi}"}]"
        when :option, :list, :set then "#{type.kind.capitalize}[#{wanted(type.of)}]"
        when :map then "Map[#{wanted(type.key)}, #{wanted(type.of)}]"
        when :tuple then "(#{type.items.map { |item| wanted(item) }.join(", ")})"
        when :measured then "Money[#{type.unit}]"
        when :record then type.spec_name
        when :sum then type.data? ? type.spec_name : type.variants.map(&:variant_name).join(" | ")
        # Not the module of what it is the id of.
        else type.name.sub(/\[.*\./, "[")
        end
      end
    end
  end
end
