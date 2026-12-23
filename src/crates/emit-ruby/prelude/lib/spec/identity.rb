# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: values that stand for something else: `Id[T]`, `Url`, `Token`.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"

module Spec
  class Type
    URL = Scalar.new(:url, "a Url", String) { |value| "url#{Spec.quote(value)}" }
    TOKEN = Scalar.new(:token, "a Token", String) { |value| "Token(#{Spec.quote(value)})" }

    # `of` is what it is the id of.
    def self.id(of) = made([:id, of]) { Scalar.new(:id, "an Id[#{of}]", Integer) { |value| "Id(#{value})" } }
  end
end
