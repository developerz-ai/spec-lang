# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): a line for each request on standard error.
# The same in every app that uses `http`; change the library, not this file.

require_relative "answer"

module Libs
  module Http
    # What is known of a request when it is answered. `by` is the caller as JSON, `stop` the code of a stop, `E-CLAIM`.
    Asked = Struct.new(:method, :route, :by, :stop) do
      # It has no value that somebody sent but who they are, so none with a label.
      def line(answer, at, took)
        members = { "at" => at.utc.strftime("%Y-%m-%dT%H:%M:%S.%LZ"), "method" => method, "path" => route&.path,
                    "call" => route&.asks&.name }.compact.transform_values { |text| Answers.quote(text) }
        members["by"] = by if by
        members["status"] = answer.status
        members["error"] = Answers.quote(answer.error) if answer.error
        members["stop"] = Answers.quote(stop) if stop
        members["ms"] = format("%.1f", took * 1000)
        "{#{members.map { |name, json| "\"#{name}\":#{json}" }.join(",")}}\n"
      end
    end
  end
end
