# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the `out` handler.
# The same in every app that uses `cli`; change the library, not this file.

module Libs
  module Cli
    # The real `out` handler: lines are kept until the rule commits; a refused rule takes its lines back.
    class Output
      attr_reader :lines

      def initialize = @lines = []

      def perform(operation, args)
        raise ArgumentError, "out.#{operation} is for tests" unless operation == :line

        @lines << args.fetch(0)
        nil
      end

      def mark = @lines.size

      def rewind(mark) = @lines.slice!(mark..)

      # The lines sent since the last take; the handler keeps none.
      def take = @lines.slice!(0..)
    end
  end
end
