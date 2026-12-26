# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): one run of the command line.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "cli/command"
require_relative "cli/parser"

module Libs
  # A program its user runs from a shell: one command per rule with `@on(cli("name"))`, its parameters the
  # arguments, every state kept between runs in the file `@store` names, if the app has one. Everything is read
  # from the app's manifest (`PROGRAM.apps`) and the declared types of the rules' parameters and of the states.
  module Cli
    OK = 0
    REFUSED = 1
    USAGE = 2
    STORE = 3

    # Help and usage errors are answered from the rules' parameters alone; the store is opened only once a
    # command is known to run. `sentences`: what the program has for whoever is refused, by the name of the error. Returns
    # the exit code.
    def self.run(program, app, argv, out:, err:, env:, sentences: {}, **)
      answer(Table.new(program, app), argv, out:, err:) do |invocation|
        require_relative "cli/dispatch"
        Dispatch.call(program, app, invocation, sentences:, env:, out:, err:)
      end
    end

    # The block runs a command. `own` are those that no rule of the program is: for one of them the block is given its name
    # and its arguments.
    def self.answer(table, argv, out:, err:, own: [])
      args = argv.map { |arg| arg.dup.force_encoding(Encoding::UTF_8) }
      return say(err, table.help, USAGE) if args.empty?
      return say(out, table.help, OK) if Parser.help?(args)
      return yield(args.first, args.drop(1)) if own.include?(args.first)

      yield(Parser.parse(table, args))
    rescue UsageError => e
      say(err, "error: #{e.message}\n", USAGE)
    end

    # What `<BIN>_<NAME>` says, when it is set and not empty: `BOOK_SHELF_STORE` for `STORE` and `@bin("book-shelf")`.
    def self.told(app, name, env)
      said = env["#{app.variables}_#{name}"]
      said unless said.nil? || said.empty?
    end

    # `@store(file(path))`, or where `<BIN>_STORE` says; nil for an app that keeps nothing.
    def self.store_path(app, env)
      note = app.note("store") or return
      at = note["at"]
      raise ArgumentError, "@store(#{at.name}(...)): this runtime keeps a store in a file" unless at.name == "file"

      told(app, "STORE", env) || at.args.fetch("path")
    end

    # The sentence of a refusal, or nil where the program has nothing to say. One that stops is none: the call was refused
    # for a reason of its own, and that is told.
    def self.sentence(sentences, failure)
      said = sentences[failure.name]&.call(failure.data)
      said unless said.nil? || said.empty?
    rescue StandardError, SystemStackError, NoMemoryError
      nil
    end

    # What breaks a line, or moves or turns what is on the screen: the control characters, and those of the direction.
    MOVES = /[\p{Cc}\u061C\u200E\u200F\u2028-\u202E\u2066-\u2069]/

    # `NotPaid: ticket 2 is not paid`. Such a sign of a value stands there as in a literal.
    def self.refusal(sentences, failure)
      said = sentence(sentences, failure) or return failure.name
      line = said.gsub(MOVES) { |c| { "\n" => "\\n", "\t" => "\\t" }.fetch(c) { format("\\u{%X}", c.ord) } }
      "#{failure.name}: #{line}"
    end

    # What is wrong with a runtime or a printer, by its class and its place, for a message can have a value in it: an address,
    # a header, a body.
    def self.bug_of(error)
      at = error.backtrace_locations&.first
      "E-RUNTIME: #{error.class}#{" at #{File.basename(at.path)}:#{at.lineno}" if at}"
    end

    def self.say(stream, text, code)
      stream.write(text)
      code
    end
  end
end
