# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): the paths of an app, from its manifest.
# The same in every app that uses `http`; change the library, not this file.

module Libs
  module Http
    # Where a request has the value of a parameter (:path, :query or :body), and its place in the call.
    Param = Data.define(:info, :at, :from) do
      # Whether a request has to say it.
      def required?
        kind = Cli::Types.base(info.type).kind
        return false if from == :query && %i[list set].include?(kind)

        !info.optional? && kind != :option
      end
    end

    # What answers one method of one path. `path` is as the program has it, `/orders/{id}`, and `parts` what stands between
    # its slashes; `params` are all but the caller, `by`, and `result` is the declared type of what it gives.
    # `hides_caller`: `by` has a label, so no line of the log says who asks.
    Route = Data.define(:method, :path, :parts, :asks, :params, :by, :result, :hides_caller) do
      # A question changes nothing.
      def reads? = asks.writes.empty?
    end

    # A `fn` that says whose a key is: `kind` is :bearer, :cookie or :header, with its `name`.
    Caller = Data.define(:kind, :name, :fn)

    # That a path has one rule, that its names are parameters and that a word can say each of them, `spec-lang build` has
    # seen to.
    class Routes
      METHODS = %w[GET POST PUT PATCH DELETE].freeze
      KEYS = { "http.bearer" => :bearer, "http.cookie" => :cookie, "http.header" => :header }.freeze

      # What answers a path, and what stands where the path has a name, decoded.
      Found = Data.define(:route, :words)

      attr_reader :all, :callers

      # `calls` is what the compiler says of each that is asked for: `gives`, its result.
      def initialize(program, app, calls)
        @calls = calls
        @hidden = app.hidden.calls
        named = ->(param, of) { app.params.fetch(param, []).map { |name| of.fetch(name) } }
        asked = named.call("rules", program.rules) + named.call("queries", program.fns)
        @all = asked.flat_map { |asks| own(asks).filter_map { |note| route(asks, note) } }
        @callers = named.call("callers", program.fns).flat_map do |fn|
          own(fn).filter { |note| KEYS.key?(note.name) }.map do |note|
            Caller.new(kind: KEYS[note.name], name: note.args.values.first, fn:)
          end
        end
      end

      # What answers the path by some method, the one that is meant first; nil for a path that is no text.
      def find(path)
        parts = path.split("/", -1).drop(1).map { |part| Http.decoded(part) }
        return if parts.any?(&:nil?)

        found = @all.filter_map { |route| (words = words(route, parts)) && Found.new(route:, words:) }
        # At the first part in which two paths differ, the one with a word goes before the one with a name.
        found.sort_by { |f| f.route.parts.map { |part| name(part) ? 1 : 0 } }
      end

      private

      def own(asks) = asks.triggers.filter { |note| note.library == "http" }

      def route(asks, note)
        method = note.name.delete_prefix("http.").upcase
        return unless METHODS.include?(method)

        path = note.args.values.first
        parts = path.split("/", -1).drop(1)
        other = %w[GET DELETE].include?(method) ? :query : :body
        params = asks.params.each_with_index.map do |info, at|
          Param.new(info:, at:, from: parts.include?("{#{info.name}}") ? :path : other)
        end
        callers, params = params.partition { |param| param.info.name == "by" }
        Route.new(method:, path:, parts:, asks:, params:, by: callers.first&.info,
                  result: @calls.fetch(asks.name)[:gives].call,
                  hides_caller: @hidden.fetch(asks.name, []).include?("by"))
      end

      def name(part) = part[/\A\{(.*)\}\z/, 1]

      def words(route, parts)
        return unless route.parts.size == parts.size

        words = {}
        fits = route.parts.zip(parts).all? do |part, given|
          name = name(part)
          next part == given if name.nil? || given.empty?

          words[name] = given
        end
        words if fits
      end
    end

    # Percent-encoded UTF-8 as text; nil when it is none.
    def self.decoded(text)
      return if text.match?(/%(?!\h\h)/n)

      text = text.b.gsub(/%(\h\h)/n) { $1.hex.chr }.force_encoding(Encoding::UTF_8)
      text.freeze if text.valid_encoding?
    end
  end
end
