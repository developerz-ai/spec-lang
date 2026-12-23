# frozen_string_literal: true

# The Ruby runtime of the `pipe` library (libs/pipe/real/ruby): the app's one rule with `@on(piped)` gets standard
# input and the words after the program's name; what it wrote goes to standard output when it has ended well.
# The same in every app that uses `pipe`; change the library, not this file.

module Libs
  module Pipe
    DONE = 0
    REFUSED = 1
    NOT_TEXT = 2

    # The real `out` handler: a refused rule takes back what it wrote.
    class Output
      def initialize = @written = []

      def text = @written.join

      def perform(operation, args)
        raise ArgumentError, "out.#{operation} is for tests" unless operation == :write

        @written << args.fetch(0)
        nil
      end

      def mark = @written.size

      def rewind(mark) = @written.slice!(mark..)
    end

    # One whole run; gives the exit code.
    def self.run(program, app, argv, stdin:, out:, err:, **)
      input, *words = [stdin.read, *argv].map { |text| text.dup.force_encoding(Encoding::UTF_8) }
      return refuse(err, "standard input: not UTF-8", NOT_TEXT) unless input.valid_encoding?
      return refuse(err, "a word is not UTF-8", NOT_TEXT) unless words.all?(&:valid_encoding?)

      out.write(perform(program, app, input, words))
      DONE
    rescue Spec::Failure => e
      refuse(err, Spec.show(e).delete_prefix("fail "), REFUSED)
    rescue Spec::Stop => e
      refuse(err, e.message, REFUSED)
    end

    def self.perform(program, app, input, words)
      rule = app.params.fetch("rules", []).map { |name| program.rules.fetch(name) }.find { |each| piped?(each) }
      raise ArgumentError, "no rule has @on(piped)" unless rule

      output = Output.new
      machine = Spec::Machine.new(program)
      machine.serve("pipe.out", output)
      Spec.on(machine) { rule.call([input, words]) }
      output.text
    end

    def self.piped?(rule) = rule.triggers.any? { |note| note.library == "pipe" && note.name == "piped" }

    def self.refuse(err, message, code)
      err.write("error: #{message}\n")
      code
    end

    private_class_method :perform, :piped?, :refuse
  end
end
