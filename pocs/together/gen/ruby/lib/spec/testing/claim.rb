# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: laws over values.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # Whether a law holds of these arguments. Raises what it stops with: a failure is no answer.
    def self.holds?(law, args, machine)
      held = Spec.on(machine) { law.body.call(*args) }
      Spec.stop!("E-TYPE-MISMATCH", "a law is a Bool") unless [true, false].include?(held)
      held
    rescue Failure => e
      raise Stop.new("F-LAW", "the law failed with #{e.name} instead of giving a Bool")
    end

    # A law without a trace is a property that is one claim: it holds in each of `runs` runs, whose values come from the
    # seed of (law, run). Without a parameter there is one way to ask it.
    class ClaimRun
      def initialize(suite, law, mentions)
        @suite = suite
        @law = law
        @mentions = mentions
        @digest = Digest.new
      end

      def outcome
        runs = @law.params.empty? ? 1 : @suite.config.runs
        broken = Testing.heaviest(runs) { |run| Testing.stopped { judge(run) } }
        broken ? Outcome.of(broken) : Outcome.pass(@digest)
      end

      private

      def judge(run)
        values = @suite.arguments(@law, @mentions, run)
        @digest.values(@law.params, values)
        return if Testing.holds?(@law, values, @suite.machine)

        raise Stop.new("F-LAW", "law #{@law.name} is false in run #{run}")
      end
    end
  end
end
