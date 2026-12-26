# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): what `use http;` adds to an app.
# The same in every app that uses `http`; change the library, not this file.

require_relative "cli/waits/main"
require_relative "http/openapi"
require_relative "http/server"

module Libs
  # An app that answers whoever asks over HTTP. A request is a call of a rule or a `fn` of the program, or it is answered
  # before the program hears of it. Everything is read from the app's manifest, the declared types and what the compiler
  # says of errors and schemas, `answers`.
  module Http
    USAGE = "openapi  prints what can be asked of it, as an OpenAPI document"

    def self.run(program, app, argv, answers:, **)
      routes = Routes.new(program, app, answers[:calls])
      own = {
        "openapi" => [USAGE, lambda { |shell, args|
          raise Cli::UsageError, "unexpected argument \"#{args.first}\"" if args.any?

          Cli.say(shell.sender.out, Document.new(app, routes, answers).to_s, Cli::OK)
        }],
        "serve" => [Server::USAGE, ->(shell, args) { Server.new(shell, routes, answers[:errors]).run(args) }]
      }
      # A turn waits for nobody: whoever has the store meanwhile, other connections go on.
      patience = argv.first == "serve" ? 0 : Cli::Store::Lock::TIMEOUT
      Cli::Waits.run(program, app, argv, **, own:, patience:)
    end
  end
end
