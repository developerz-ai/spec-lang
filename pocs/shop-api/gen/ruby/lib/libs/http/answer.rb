# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): what an answer is. libs/http/README.md has the tables.
# The same in every app that uses `http`; change the library, not this file.

require_relative "../cli/store/codec"

module Libs
  module Http
    # `body`: JSON; none for a status that has no body. `error`: the name of what went wrong, for the log.
    Answer = Data.define(:status, :body, :headers, :error) do
      def initialize(status:, body: nil, headers: {}, error: nil) = super
    end

    # What the program and the store say, as answers.
    module Answers
      AGAIN = { "Retry-After" => "1" }.freeze

      # What the table of refusals says of the errors of the language; any other is the program's.
      OWN = {
        "Missing" => [404, "NotFound"], "NotFound" => [404, "NotFound"], "Forbidden" => [403, "Forbidden"],
        "Contended" => [503, "Contended"]
      }.freeze

      module_function

      def quote(text) = Cli::Store::Codec.quote(text, +"")

      def json(type, value)
        out = +""
        Cli::Store::Writer.new(out, whole: true).value(type, value)
        out
      end

      # `{"error":"Taken", ..}`: the members after the name are JSON.
      def wrong(status, error, members = {}, headers = {})
        more = members.map { |name, json| ",#{quote(name)}:#{json}" }.join
        Answer.new(status:, error:, body: "{\"error\":#{quote(error)}#{more}}", headers:)
      end

      # A request that cannot become a call.
      def bad(why, parameter = nil)
        named = parameter ? { "parameter" => quote(parameter) } : {}
        wrong(400, "BadRequest", { **named, "why" => quote(why) })
      end

      # `result` is the declared type of what the call gave.
      def gave(result, value)
        return Answer.new(status: 204) if Cli::Types.base(result).kind == :unit

        Answer.new(status: 200, body: json(result, value))
      end

      # What an error of the program is answered with: its status, and the name that is said.
      def status_of(name, errors)
        own = errors.dig(name, :status)
        own ? [own, name] : OWN.fetch(name, [409, name])
      end

      # `why`: the sentence that the program has for it, if any.
      def refused(failure, errors, why)
        status, said = status_of(failure.name, errors)
        fields = said == failure.name ? errors.dig(said, :data).to_a : []
        members = fields.zip(failure.data).map { |(name, type), value| "#{quote(name)}:#{json(type.call, value)}" }
        more = members.empty? ? {} : { "data" => "{#{members.join(",")}}" }
        more["why"] = quote(why) if why
        wrong(status, said, more, status == 503 ? AGAIN : {})
      end

      # The store took nothing, so nothing was done.
      def unstored(error)
        error.is_a?(Cli::Store::Full) ? wrong(507, "Full") : wrong(503, "Contended", {}, AGAIN)
      end
    end
  end
end
