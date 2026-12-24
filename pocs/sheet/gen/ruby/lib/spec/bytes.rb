# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: `Bytes`, a String in Ruby's binary encoding.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"

module Spec
  module Bytes
    module_function

    # The byte at an index from 0; outside fails Missing.
    def at(bytes, index)
      Spec.missing! unless index >= 0 && index < bytes.bytesize
      bytes.getbyte(index)
    end

    def take(bytes, count) = bytes.byteslice(0, count.clamp(0, bytes.bytesize))

    def drop(bytes, count) = bytes.byteslice(count.clamp(0, bytes.bytesize)..)

    # As strict UTF-8; anything else fails NotText.
    def text(bytes)
      text = bytes.dup.force_encoding(Encoding::UTF_8)
      text.valid_encoding? ? text : Spec.fail!("NotText")
    end

    def of_list(items)
      Spec.stop!("E-CLAIM", "a byte is in 0..=255") unless items.all? { |item| item.between?(0, 255) }
      items.pack("C*")
    end

    # The low 8 * count bits, two's complement.
    def of_int(number, count, little)
      bytes = Array.new(count) { |i| number[8 * i, 8] }
      (little ? bytes : bytes.reverse).pack("C*")
    end

    # The number the bytes are.
    def int(bytes, little, signed)
      items = little ? bytes.bytes.reverse : bytes.bytes
      number = items.reduce(0) { |high, byte| (high << 8) | byte }
      signed && bytes.bytesize.positive? && number[8 * bytes.bytesize - 1] == 1 ? number - (1 << (8 * bytes.bytesize)) : number
    end

    ESCAPES = { '"' => '\"', "\\" => "\\\\", "\n" => '\n', "\t" => '\t' }.transform_keys(&:b).freeze

    # `b"ab\\x00"`: printable ASCII as it is.
    def show(bytes)
      shown = bytes.each_char.map { |c| ESCAPES[c] || (c.ord.between?(32, 126) ? c : format('\x%02x', c.ord)) }
      "b\"#{shown.join}\""
    end
  end

  class Type
    BYTES = Scalar.new(:bytes, "Bytes", String)
  end
end
