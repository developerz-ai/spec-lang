# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: values that stand for something else: `Id[T]`, `Url`, `Token`.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"

module Spec
  # A `Url` is a String in the normal form of the URL standard, which whoever makes one has seen to: equal ones are one
  # text, and each part only has to be cut out of it.
  module Urls
    PARTS = %r{
      \A (?<scheme>[^:]+) :// (?:[^/?\#]*@)? (?<host>\[[^\]]*\]|[^:/?\#]*) (?::(?<port>\d+))?
      (?<path>[^?\#]*) (?:\?(?<query>[^\#]*))? (?:\#(?<fragment>.*))? \z
    }mx

    def self.scheme(url) = cut(url, :scheme)
    # `[::1]` with its brackets.
    def self.host(url) = cut(url, :host)
    def self.port(url) = option(cut(url, :port)&.to_i)
    # Nothing where nothing follows the host.
    def self.path(url) = cut(url, :path)
    def self.query(url) = option(cut(url, :query))
    def self.fragment(url) = option(cut(url, :fragment))

    def self.cut(url, part) = PARTS.match(url)[part]
    def self.option(part) = part.nil? ? NONE : Some.new(part)
    private_class_method :cut, :option
  end

  class Type
    URL = Scalar.new(:url, "a Url", String) { |value| "url#{Spec.quote(value)}" }
    TOKEN = Scalar.new(:token, "a Token", String) { |value| "Token(#{Spec.quote(value)})" }

    # `of` is what it is the id of.
    def self.id(of) = made([:id, of]) { Scalar.new(:id, "an Id[#{of}]", Integer) { |value| "Id(#{value})" } }
  end
end
