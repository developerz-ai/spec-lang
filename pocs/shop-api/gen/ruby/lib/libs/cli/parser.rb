# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the argument parser.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "command"

module Libs
  module Cli
    # A rule and its arguments in the order of its parameters; one left out is Spec::ABSENT.
    Invocation = Data.define(:command, :args)

    # Arguments to an Invocation, or the first problem from the left as a UsageError.
    class Parser
      HELP_FLAGS = ["--help", "-h"].freeze
      END_OF_FLAGS = "--"

      # `--help` or `-h` anywhere before the first `--`.
      def self.help?(args)
        args.take_while { |arg| arg != END_OF_FLAGS }.intersect?(HELP_FLAGS)
      end

      # `args` is not empty: its first item is the command, whatever it looks like.
      def self.parse(table, args)
        name, *rest = args
        command = table.find(name) or raise UsageError, unknown(table, name)
        new(command).parse(rest)
      end

      # Whoever leaves the command out says a value first.
      def self.unknown(table, name)
        table.commands.any?(&:hides) ? "argument 1: unknown command" : "unknown command \"#{name}\""
      end

      def initialize(command)
        @command = command
        @given = {}
        @pending = command.positionals.dup
      end

      def parse(rest)
        queue = rest.dup
        @count = rest.size
        flags_open = true
        until queue.empty?
          arg = queue.shift
          if flags_open && arg == END_OF_FLAGS then flags_open = false
          elsif flags_open && arg.start_with?("--") then flag(arg, queue)
          else
            positional(arg, queue)
          end
        end
        raise UsageError, "missing #{@pending.first.shown}" unless @pending.empty?

        Invocation.new(command: @command, args: arguments)
      end

      private

      def arguments
        Array.new(@command.rule.params.size) { |index| @given.fetch(index, Spec::ABSENT) }
      end

      def flag(shown, queue)
        flag = @command.flag(shown) or wrong("unknown flag #{shown}", "unknown flag", queue)
        return switch(flag) if flag.kind == :switch
        raise UsageError, "#{shown} needs a value" if queue.empty?

        valued(flag, queue.shift)
      end

      # A flag seen before is refused before its new value is looked at; only a Set repeats.
      def valued(flag, text)
        if flag.kind == :set
          items = @given.fetch(flag.index, Spec::Sets::EMPTY).to_a
          @given[flag.index] = Spec::Sets.of(items << value(flag, text))
        else
          raise UsageError, "#{flag.shown} given twice" if @given.key?(flag.index)

          found = value(flag, text)
          @given[flag.index] = flag.kind == :option ? Spec::Some.new(found) : found
        end
      end

      def value(param, text)
        found = Arguments.parse(param.type, text)
        raise UsageError, "#{param.shown}: not a #{param.wanted}" if found.nil?

        found.first
      end

      def switch(flag)
        raise UsageError, "#{flag.shown} given twice" if @given.key?(flag.index)

        @given[flag.index] = true
      end

      def positional(text, queue)
        param = @pending.shift or wrong("unexpected argument \"#{text}\"", "unexpected", queue)
        @given[param.index] = value(param, text)
      end

      # `at` stands behind the place of the word, which is the last one taken; the command is the first argument.
      def wrong(says, at, queue)
        raise UsageError, @command.hides ? "argument #{@count - queue.size + 1}: #{at}" : says
      end
    end
  end
end
