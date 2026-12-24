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

    def self.text(url) = url
    # The address that a text is, where a literal writes it so.
    def self.read(text) = written?(text) ? text : nil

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

    # The schemes whose hosts are names of the network, and the port each has when none is written.
    SPECIAL = { "http" => "80", "ws" => "80", "https" => "443", "wss" => "443", "ftp" => "21", "file" => "" }.freeze

    # `.` and `..` are never written: they lead elsewhere.
    STEP = %r{/(?:\.|%2e){1,2}(?:/|\z)}i

    # As a literal writes it, by its parts: what each may have is in the normal form of the URL standard.
    WRITTEN = %r{
      \A (?<scheme>[a-z][a-z0-9+.-]*) ://
      (?:(?<who>[^/:;=@\[\]^`|?\#]+ | [^/:;=@\[\]^`|?\#]*:[^/:;=@\[\]^`|?\#]+)@)?
      (?<host>\[[^\]/?\#]*\] | [^/:@\[\]^|?\#]+) (?::(?<port>0|[1-9]\d{0,4}))?
      (?<path>/[^?\#^`]*)? (?:\?(?<query>[^\#]*))? (?:\#(?<fragment>[^`]*))? \z
    }x

    # Whether an address is written as a literal has it: with a host, in the normal form, without a `\` and a brace.
    def self.written?(text)
      return false unless text.match?(/\A[!-~]*\z/) && !text.match?(/["<>\\{}]/)
      return false unless (parts = WRITTEN.match(text))

      scheme, who, host, port, path, query = parts.values_at(:scheme, :who, :host, :port, :path, :query)
      usual = SPECIAL[scheme]
      return false if port && (port.to_i > 65_535 || port == usual)
      return false if path&.match?(STEP) || !host?(host, special: !usual.nil?)
      return true if usual.nil?
      return false if path.nil? || query&.include?("'")

      # Of a file there is neither a user nor a port, and one here has no host; its `C|` is `C:`.
      scheme != "file" || !(who || port || host == "localhost" || path.match?(%r{\A/[a-z]\|(?:/|\z)}i))
    end

    def self.host?(host, special:)
      return six?(host[1..-2]) if host.start_with?("[")
      return true unless special
      # Which names outside of ASCII there are is in tables that are not here.
      return false if host.match?(/[%A-Z]|(?:\A|\.)xn--/)
      # One that ends in a number is an address of IP version 4.
      return true unless host.match?(/(?:\A|\.)(?:\d+|0x\h*)\.?\z/)

      host.match?(/\A(?:0|[1-9]\d{0,2})(?:\.(?:0|[1-9]\d{0,2})){3}\z/) && host.split(".").all? { |n| n.to_i <= 255 }
    end

    # Eight numbers in hexadecimal, the first of the longest runs of zeros as `::`.
    def self.six?(text)
      before, gap, after = text.partition("::")
      before, after = [before, after].map { |side| side.split(":", -1) }
      all = before + (gap.empty? ? [] : ["0"] * [8 - before.size - after.size, 0].max) + after
      return false unless all.size == 8 && all.all? { |n| n.match?(/\A(?:0|[1-9a-f]\h{0,3})\z/) && n == n.downcase }

      runs = all.each_index.map { |at| all.drop(at).take_while { |n| n == "0" }.size }
      return text == all.join(":") if (longest = runs.max) < 2

      at = runs.index(longest)
      text == "#{all.take(at).join(":")}::#{all.drop(at + longest).join(":")}"
    end
    private_class_method :cut, :option, :written?, :host?, :six?
  end

  class Type
    URL = Scalar.new(:url, "a Url", String, words: Urls) { |value| "url#{Spec.quote(value)}" }
    TOKEN = Scalar.new(:token, "a Token", String) { |value| "Token(#{Spec.quote(value)})" }

    # `of` is what it is the id of.
    def self.id(of) = made([:id, of]) { Scalar.new(:id, "an Id[#{of}]", Integer) { |value| "Id(#{value})" } }
  end
end
