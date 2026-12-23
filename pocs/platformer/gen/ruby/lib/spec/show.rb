# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: a value as spec-lang source.
# The same in every generated project; change the printer, not this file.

module Spec
  # What `"{x}"` prints for anything but Text and Int: `[1, 2]`, `Set(1, 2)`, `Map(1 -> "a")`, `(1, "a")`,
  # `Task(1, title: "milk")`, `Held(by, until: 3)`, `Some(1)`, `none`, `1..=5`, `fail Name(data)`.
  # `type` is the value's Spec::Type: a number does not say that it is a `Time` or a `u8`. Without one it is an Int, and
  # a String a Text.
  def self.show(value, type = nil)
    type = type&.shown
    case value
    when String, Integer, Float, Rational then type ? type.write(value) : write(value)
    when true, false then value.to_s
    when nil then "()"
    when Array then show_items(value, type)
    when Set then "Set(#{value.map { |item| show(item, type&.of) }.join(", ")})"
    when Map then "Map(#{value.map { |key, item| "#{show(key, type&.key)} -> #{show(item, type&.of)}" }.join(", ")})"
    else show_other(value, type)
    end
  end

  # A number or a text whose type is that of its class.
  def self.write(value)
    case value
    when String then value.encoding == Encoding::BINARY ? Bytes.show(value) : quote(value)
    when Float then Floats.text(value)
    when Rational then Exacts.text(value)
    else value.to_s
    end
  end

  def self.show_items(items, type)
    return "[#{items.map { |item| show(item, type&.of) }.join(", ")}]" unless items.is_a?(Tuple)

    shown = items.each_with_index.map { |item, index| show(item, type&.items&.at(index)) }
    "(#{shown.join(", ")}#{"," if items.size == 1})"
  end

  def self.show_other(value, type)
    case value
    when Some then "Some(#{show(value.value, type&.of)})"
    when None then "none"
    when Sum::Constant then value.variant_name
    when Sum::Fielded then "#{value.variant_name}(#{show_fields(value.class.field_names, value.spec_fields, value.class.field_types)})"
    when ::Range then show_range(value, type)
    when Proc then "<function>"
    when Failure then value.data.empty? ? "fail #{value.name}" : "fail #{value.name}(#{show_fields([], value.data, value.types)})"
    else show_data(value, type)
    end
  end

  def self.show_data(value, type)
    case value
    when Ok then "Ok(#{show(value.value, type&.of)})"
    when Err then "Err(#{show(value.error)})"
    when Event then "#{value.rule.short}(#{show_fields(value.rule.param_names, value.args, value.rule.param_types)})"
    when Step then "#{show(value.event)} -> #{show_reply(value.reply, value.event.rule.result)}"
    when Trace then "<trace of #{value.steps.size} steps>"
    else
      kind = value.class
      if kind.respond_to?(:spec_name) then "#{kind.spec_name}(#{show_fields(kind.field_names, value.deconstruct, kind.field_types)})"
      elsif kind.respond_to?(:states) then show_world(kind.states.zip(value.deconstruct))
      elsif value.respond_to?(:exclude_end?) then show_range(value, type)
      else value.inspect
      end
    end
  end

  def self.show_range(range, type)
    "#{show(range.begin, type&.of)}#{range.exclude_end? ? "..<" : "..="}#{show(range.end, type&.of)}"
  end

  def self.show_reply(reply, result) = reply.is_a?(Ok) ? "Ok(#{show(reply.value, result)})" : show(reply)

  # What a program cannot see is no part of its world.
  def self.show_world(states)
    seen = states.reject { |state, _| state.hidden? }
    "World(#{seen.map { |state, x| "#{state.name}: #{show(x, state.type)}" }.join(", ")})"
  end

  # The first field by position, the rest by name.
  def self.show_fields(names, values, types)
    shown = values.each_with_index.map do |value, index|
      text = show(value, types[index])
      index.zero? || names[index].nil? ? text : "#{names[index]}: #{text}"
    end
    shown.join(", ")
  end

  # Unicode White_Space other than the space, and every control character.
  ESCAPED = /[\p{Cc}\u00A0\u1680\u2000-\u200A\u2028\u2029\u202F\u205F\u3000]/
  NEEDS_QUOTING = /["\\{]|#{ESCAPED.source}/

  def self.quote(text)
    return "\"#{text}\"" unless text.match?(NEEDS_QUOTING)

    body = text.gsub(NEEDS_QUOTING) do |c|
      case c
      when '"' then '\\"'
      when "\\" then "\\\\"
      when "\n" then "\\n"
      when "\t" then "\\t"
      when "{" then "\\{"
      else format("\\u{%X}", c.ord)
      end
    end
    "\"#{body}\""
  end
end
