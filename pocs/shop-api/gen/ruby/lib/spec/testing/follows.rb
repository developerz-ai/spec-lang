# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: how much may follow one call.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What follows one call: each turn, and what falls due while the call waits.
    class Follows
      # The most turns that may follow one call.
      MOST = 100_000
      # Who keeps it going is asked in so many turns at the end. A circle comes round in them.
      LAST = 1_000

      # Whose turn among the last left as much under way as there was.
      attr_reader :going

      def initialize
        @turns = 0
        @going = []
      end

      # One turn more, or an answer to a call that nothing ever ends. Whether it is one of the last.
      def turn
        Spec.stop!("E-RUNTIME", "#{endless}: #{MOST} turns followed one call") if @turns == MOST
        @turns += 1
        @turns > MOST - LAST
      end

      private

      def endless
        *names, last = going.uniq.sort.map { |name| "`#{name}`" }
        return "what waits does not come to an end" if last.nil?
        return "#{last} starts again and again" if names.empty?

        "#{names.join(", ")} and #{last} start each other again and again"
      end
    end
  end
end
