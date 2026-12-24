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
    # command is known to run. Returns the exit code.
    def self.run(program, app, argv, out:, err:, env:, **)
      answer(Table.new(program, app), argv, out:, err:) do |invocation|
        require_relative "cli/dispatch"
        Dispatch.call(program, app, invocation, env:, out:, err:)
      end
    end

    # The block runs a command. `stays` is one that no rule of the program is: it takes no arguments, and the block is
    # given nil for it.
    def self.answer(table, argv, out:, err:, stays: nil)
      args = argv.map { |arg| arg.dup.force_encoding(Encoding::UTF_8) }
      return say(err, table.help, USAGE) if args.empty?
      return say(out, table.help, OK) if Parser.help?(args)
      return yield(Parser.parse(table, args)) unless stays && args.first == stays

      raise UsageError, "unexpected argument \"#{args[1]}\"" if args.size > 1

      yield nil
    rescue UsageError => e
      say(err, "error: #{e.message}\n", USAGE)
    end

    # The executable's name: `@bin`, or the app's own.
    def self.bin(app) = app.note("bin")&.[]("name") || app.name

    # `BOOK_SHELF_STORE` for `STORE` and `@bin("book-shelf")`.
    def self.variable(app, name) = "#{bin(app).upcase.tr("-", "_")}_#{name}"

    # What the variable says, when it is set and not empty.
    def self.told(app, name, env)
      said = env[variable(app, name)]
      said unless said.nil? || said.empty?
    end

    # `@store(file(path))`, or where `<BIN>_STORE` says; nil for an app that keeps nothing.
    def self.store_path(app, env)
      note = app.note("store") or return
      at = note["at"]
      raise ArgumentError, "@store(#{at.name}(...)): this runtime keeps a store in a file" unless at.name == "file"

      told(app, "STORE", env) || at.args.fetch("path")
    end

    def self.say(stream, text, code)
      stream.write(text)
      code
    end
  end
end
