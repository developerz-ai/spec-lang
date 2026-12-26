# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): the document of an app in OpenAPI 3.1.
# The same in every app that uses `http`; change the library, not this file.

require_relative "answer"
require_relative "routes"

module Libs
  module Http
    # Made of the app's declarations and nothing else. The schemas of its types are the compiler's; every language writes
    # the same bytes.
    class Document
      def initialize(app, routes, answers)
        @app = app
        @routes = routes
        @answers = answers
      end

      def to_s
        paths = @routes.all.group_by(&:path).map do |path, own|
          [path, object(own.map { |route| [route.method.downcase, operation(route)] })]
        end
        components = object([["schemas", @answers[:schemas]], ["securitySchemes", (security if @routes.callers.any?)]])
        info = object([["title", quote(@app.executable)], ["version", quote("1")]])
        "#{object([["openapi", quote("3.1.0")], ["info", info], ["paths", object(paths)], ["components", components]])}\n"
      end

      private

      def quote(text) = Answers.quote(text)

      # Members and their JSON; one without is left out.
      def object(members) = "{#{members.filter_map { |name, json| "#{quote(name)}:#{json}" if json }.join(",")}}"

      def array(items) = "[#{items.join(",")}]"

      def json(schema) = object([["application/json", object([["schema", schema]])]])

      # What a scheme is called in the document.
      def scheme(caller) = caller.kind == :bearer ? "bearer" : "#{caller.kind}_#{caller.name}"

      def security
        object(@routes.callers.map do |caller|
          own = if caller.kind == :bearer then [["type", quote("http")], ["scheme", quote("bearer")]]
                else [["type", quote("apiKey")], ["in", quote(caller.kind.to_s)], ["name", quote(caller.name)]]
                end
          [scheme(caller), object(own)]
        end)
      end

      def operation(route)
        words, body = route.params.partition { |param| param.from != :body }
        why = route.asks.why
        object([
          ["operationId", quote(route.asks.name)],
          ["summary", (quote(why) if why)],
          ["parameters", (array(words.map { |param| parameter(route, param) }) if words.any?)],
          ["requestBody", (body(route, body) if body.any?)],
          ["responses", responses(route)],
          ["security", (asked(route.by) if route.by)]
        ])
      end

      def asked(by)
        any = @routes.callers.map { |caller| object([[scheme(caller), "[]"]]) }
        array(Cli::Types.base(by.type).kind == :option ? [*any, "{}"] : any)
      end

      def call(route) = @answers[:calls].fetch(route.asks.name)

      def schema(route, param) = call(route)[:params].fetch(param.at)

      def parameter(route, param)
        required = param.from == :path || param.required?
        object([["name", quote(param.info.name)], ["in", quote(param.from.to_s)], ["required", required.to_s],
                ["schema", schema(route, param)]])
      end

      def body(route, params)
        required = params.select(&:required?).map { |param| quote(param.info.name) }
        schema = object([
          ["type", quote("object")],
          ["properties", object(params.map { |param| [param.info.name, schema(route, param)] })],
          ["required", (array(required) if required.any?)],
          ["additionalProperties", "false"]
        ])
        object([["required", required.any?.to_s], ["content", json(schema)]])
      end

      def responses(route)
        all = Hash.new { |hash, status| hash[status] = [] }
        all[400] << "BadRequest" if route.params.any?
        all[401] << "Unauthorized" if route.by
        call(route)[:fails].each do |name|
          status, said = Answers.status_of(name, @answers[:errors])
          all[status] |= [said]
        end
        refusals = all.sort.map do |status, names|
          each = names.map { |name| refusal(name) }
          schema = each.size == 1 ? each.first : object([["anyOf", array(each)]])
          [status.to_s, object([["description", quote(names.join(", "))], ["content", json(schema)]])]
        end
        object([gives(route), *refusals])
      end

      def gives(route)
        return ["204", object([["description", quote("done")]])] if Cli::Types.base(route.result).kind == :unit

        ["200", object([["description", quote("what it gave")], ["content", json(call(route)[:result])]])]
      end

      def refusal(name)
        said = @answers[:errors][name]
        has_data = said && said[:data].any?
        text = object([["type", quote("string")]])
        is_bad = name == "BadRequest"
        # A sentence that stops is left out, so nobody is promised one.
        says = is_bad || said&.fetch(:says, false)
        properties = object([["error", object([["const", quote(name)]])], ["data", (said[:schema] if has_data)],
                             ["parameter", (text if is_bad)], ["why", (text if says)]])
        required = array(["error", *("data" if has_data)].map { |member| quote(member) })
        object([["type", quote("object")], ["properties", properties], ["required", required]])
      end
    end
  end
end
