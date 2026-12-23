# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: laws over random traces.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # A law holds on `traces` random traces of `steps` calls. Trace `i` comes from the seed of (law, i): an odd
    # `i` starts at a drawn world on which every law holds, an even one at the initial world after up to `prefix`
    # random calls. The engine draws the same traces from the same seed.
    class LawRun
      WORLD_TRIES = 200

      def initialize(suite, law)
        @suite = suite
        @program = suite.program
        @config = suite.config
        @law = law
        @digest = Digest.new
      end

      def outcome
        broken = @config.traces.times.find { |index| !holds?(index) }
        return Outcome.pass(@digest) if broken.nil?

        Outcome.new("fail", "F-LAW", "law #{@law.name} is false on trace #{broken}")
      rescue StandardError, SystemStackError => e
        Outcome.of(e)
      end

      private

      def holds?(index)
        @rng = Rng.new(Rng.seed_for(@config.seed, @law.name, index))
        @generator = Generator.new(@rng)
        start = index.odd? ? lawful_world : nil
        steps, worlds = trace(start)
        others = other_params(@law, worlds)
        record(steps, worlds.last, others)
        # A start that the drawn parameters refute was never allowed for them: the trace says nothing.
        verdict(@law, steps, worlds, others) || (start && !allowed?(@law, start, others))
      end

      def record(steps, world, others)
        steps.each { |step| @digest.line(Spec.show(step)) }
        @digest.world(@program, world)
        @digest.values(params_besides_trace(@law), others)
      end

      # Every state drawn from its type, kept when every law of the program holds on that world alone.
      def lawful_world
        Spec.on(@suite.machine) do
          WORLD_TRIES.times do
            world = @program.world_class.new(*@program.states.map { |state| @generator.draw(state.type) })
            return world if @program.laws.all? { |law| allowed?(law, world, other_params(law, [world])) }
          end
        end
        nil
      end

      # Whether a law holds on a start world alone: a trace of no steps.
      def allowed?(law, world, others)
        verdict(law, [], [world], others)
      rescue StandardError, SystemStackError
        false
      end

      def params_besides_trace(law) = law.params.reject.with_index { |_, i| i == law.trace }

      # The law's other parameters, drawn with pools of every world of the trace.
      def other_params(law, worlds)
        params = params_besides_trace(law)
        return [] if params.empty?

        pools = Pools.from_worlds(@program, worlds)
        Spec.on(@suite.machine) { params.map { |param| @generator.draw(param.type, pools) } }
      end

      def verdict(law, steps, worlds, others)
        args = others.dup.insert(law.trace, Trace.new(steps:, states: worlds))
        held = Spec.on(@suite.machine) { law.body.call(*args) }
        Spec.stop!("E-TYPE-MISMATCH", "a law is a Bool") unless [true, false].include?(held)
        held
      rescue Failure => e
        raise Stop.new("F-LAW", "the law failed with #{e.name} instead of giving a Bool")
      end

      def trace(start)
        machine = @suite.machine
        Spec.on(machine) do
          if start
            machine.world = start
          else
            @rng.below(@config.prefix + 1).times { call(random_event(machine, @law.start)) }
          end
          worlds = [machine.world]
          steps = Array.new(@config.steps) do
            event = random_event(machine, @law.traced)
            reply = call(event)
            worlds << machine.world
            Step.new(event:, reply:, before: worlds[-2], after: worlds[-1])
          end
          [steps, worlds]
        end
      end

      def random_event(machine, rules)
        Spec.stop!("E-GEN", "a trace with no rules") if rules.empty?
        rule = @program.rules.fetch(@rng.pick(rules))
        pools = rule.params.empty? ? Pools::EMPTY : Pools.from_worlds(@program, [machine.world])
        Event.new(rule:, args: rule.params.map { |param| @generator.draw(param.type, pools) })
      end

      # One call from outside: its value, or the refusal it gave.
      def call(event)
        Ok.new(event.rule.call(event.args))
      rescue Failure => e
        Err.new(e)
      end
    end
  end
end
