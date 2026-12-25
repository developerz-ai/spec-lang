# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): what a request says, before anything runs.
# The same in every app that uses `http`; change the library, not this file.

require_relative "../cli/store/json_reader"
require_relative "answer"
require_relative "routes"

module Libs
  module Http
    # A request cannot become a call.
    class Refused < StandardError
      attr_reader :answer

      def initialize(answer)
        @answer = answer
        super(answer.error)
      end
    end

    # A request that was read as HTTP, on its way to be the arguments of a call.
    module Request
      JSON_TYPE = %r{\Aapplication/json[ \t]*(;[ \t]*charset[ \t]*=[ \t]*(utf-8|"utf-8")[ \t]*)?\z}i
      BEARER = %r{\Abearer +([A-Za-z0-9._~+/=-]+)\z}i
      # A whole number as a word.
      WHOLE = /\A(?:0|-?[1-9][0-9]*)\z/

      module_function

      # The path of a request, and what stands behind its `?`. The `.` and `..` of a path are resolved, as a browser does.
      def target(target)
        path, query = target.sub(/#.*\z/m, "").split("?", 2)
        [resolved(path.to_s), query.to_s]
      end

      def resolved(path)
        parts = path.split(%r{[/\\]}, -1).drop(1)
        out = []
        parts.each_with_index do |part, index|
          word = part.gsub(/%2e/i, ".")
          out.pop if word == ".."
          out << part unless [".", ".."].include?(word)
          out << "" if index == parts.size - 1 && [".", ".."].include?(word)
        end
        "/#{out.join("/")}"
      end

      # `?tag=a&tag=b`, by name; a `+` is a space, as a form sends it.
      def query(text)
        text.split("&").reject(&:empty?).each_with_object({}) do |pair, all|
          name, value = pair.split("=", 2).map { |word| Http.decoded(word.tr("+", " ")) }
          value = "" unless pair.include?("=")
          refuse("the query string is not UTF-8, percent-encoded") if name.nil? || value.nil?
          (all[name] ||= []) << value
        end
      end

      # The members of a body; one that is not there has none.
      def body(bytes)
        return {} if bytes.empty?

        text = bytes.dup.force_encoding(Encoding::UTF_8)
        refuse("the body is not UTF-8") unless text.valid_encoding?
        json = begin
          Cli::Store::JsonReader.parse(text)
        rescue Cli::Store::JsonReader::Twice
          refuse("an object of the body has a key twice")
        rescue Cli::Store::JsonReader::Deep
          refuse("the body has more than 64 arrays and objects one in another")
        rescue Cli::Store::JsonReader::Invalid
          refuse("the body is not JSON")
        end
        json.is_a?(Hash) ? json : refuse("the body is not a JSON object")
      end

      # The arguments of the call but for the caller, by their places; one that takes its default is Spec::ABSENT.
      def arguments(route, words, query, body)
        { query:, body: }.each do |from, given|
          extra = given.keys.find { |name| route.params.none? { |p| p.info.name == name && p.from == from } }
          refuse("no parameter of this request", extra) if extra
        end
        route.params.to_h { |param| [param.at, argument(param, words, query, body)] }
      end

      def argument(param, words, query, body)
        name, type = param.info.name, param.info.type
        reader = Cli::Store::Reader.new(at: name, asked: true)
        given = case param.from
                when :path then [word(type, words.fetch(name))]
                when :query then of_query(type, name, query[name], param)
                else body.key?(name) ? [body[name]] : nil
                end
        return reader.value(type, given.first) if given
        return Spec::ABSENT if param.info.optional?

        Cli::Types.base(type).kind == :option ? Spec::NONE : reader.missing(type)
      rescue Cli::Store::Malformed => e
        refuse(e.message, e.at)
      end

      # What the words of a query string say, in a list; nil where nothing is said.
      def of_query(type, name, words, param)
        base = Cli::Types.base(type)
        if %i[list set].include?(base.kind)
          return if words.nil? && param.info.optional?

          return [words.to_a.map { |word| word(base.of, word) }]
        end
        refuse("given twice", name) if words && words.size > 1
        words && [word(type, words.first)]
      end

      # What a word says for the type: a word for a number is one of JSON, any other is a string.
      def word(type, word)
        base = Cli::Types.base(type)
        case base.kind
        when :option then word(base.of, word)
        when :bool then { "true" => true, "false" => false }.fetch(word, word)
        when :int, :range, :id, :word then word.match?(WHOLE) ? Integer(word, 10) : word
        else word
        end
      end

      # The first caller whose key the request has, and that key.
      def key(callers, head)
        callers.each do |caller|
          key = key_in(caller, head)
          return [caller, key.dup.force_encoding(Encoding::UTF_8).freeze] if key
        end
        nil
      end

      def key_in(caller, head)
        case caller.kind
        when :bearer then head["authorization"].to_s[BEARER, 1]
        when :cookie
          pairs = head["cookie"].to_s.split(";").map(&:strip)
          values = pairs.filter_map { |pair| pair.delete_prefix("#{caller.name}=") if pair.start_with?("#{caller.name}=") }
          # One that stands twice was put there by somebody else.
          values.first if values.size == 1 && values.first.match?(/\A[!#-+\--:<-\[\]-~]+\z/)
        else
          value = head[caller.name.downcase]
          value if value&.match?(/\A[ -~]+\z/)
        end
      end

      # A browser says of which site the page is that sends it.
      def of_another_site?(head)
        origin = head["origin"]
        !origin.nil? && origin.sub(%r{\Ahttps?://}, "") != head["host"]
      end

      def refuse(why, parameter = nil) = raise(Refused.new(Answers.bad(why, parameter)))
    end
  end
end
