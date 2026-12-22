# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: laws over random traces.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # A law holds on every prefix of `traces` random traces of `steps` calls. Trace `i` comes from the seed of (law, i):
    # an odd `i` starts at a drawn world that the laws allow, an even one at the initial world after up to `prefix`
    # random calls. The engine draws the same traces from the same seed.
    class LawRun
      WORLD_TRIES = 200

      # The law is false of a trace of `steps` steps.
      class False < Stop
        attr_reader :steps

        def initialize(law, steps)
          @steps = steps
          super("F-LAW", "law #{law.name} is false of a trace of #{steps} steps")
        end
      end

      # A trace: its calls, the start world and the world after each, and the error of the call that has no reply.
      Walk = Data.define(:steps, :worlds, :stopped) do
        def self.at(world) = new(steps: [], worlds: [world], stopped: nil)

        def prefix(count) = Trace.new(steps: steps.first(count), states: worlds.first(count + 1))
      end

      # A drawn world, and the other parameters with which the law itself stops on it.
      Start = Data.define(:world, :stops_with)

      def initialize(suite, law)
        @suite = suite
        @program = suite.program
        @config = suite.config
        @law = law
        @digest = Digest.new
      end

      def outcome
        broken = Testing.heaviest(@config.traces) { |index| Testing.stopped { judge(index) } }
        broken ? Outcome.of(broken) : Outcome.pass(@digest)
      end

      private

      # Raises what breaks the law on a trace, or what stopped the trace.
      def judge(index)
        @rng = Rng.new(Rng.seed_for(@config.seed, @law.name, index))
        @generator = Generator.new(@rng)
        start = index.odd? ? lawful_start : nil
        walk = walk_from(start&.world)
        others = start&.stops_with || other_params(@law, walk.worlds)
        record(walk, others)
        broke = shortest_break(walk, others)
        raise broke if broke && !(start && never_allowed?(broke))
        # Of a trace that stopped nothing more is known.
        raise walk.stopped if walk.stopped
      end

      # Whether the law is only false of the drawn world itself, where it is assumed: the start was drawn before its
      # other parameters, and where they refute it no rule was judged.
      def never_allowed?(broke) = broke.is_a?(False) && broke.steps.zero? && @law.starts_under.include?(@law.name)

      # The law on every prefix, the empty one included. Of what breaks it the heaviest, then that of the shortest.
      def shortest_break(walk, others)
        return if @law.whole_decides && ask(@law, walk.prefix(walk.steps.size), others).nil?

        Testing.heaviest(walk.steps.size + 1) { |count| ask(@law, walk.prefix(count), others) }
      end

      # Why a law does not hold of a trace: that it is false, or what it stopped with.
      def ask(law, trace, others)
        Testing.stopped do
          held = Spec.on(@suite.machine) { law.body.call(*others.dup.insert(law.trace, trace)) }
          Spec.stop!("E-TYPE-MISMATCH", "a law is a Bool") unless [true, false].include?(held)
          raise False.new(law, trace.steps.size) unless held
        rescue Failure => e
          raise Stop.new("F-LAW", "the law failed with #{e.name} instead of giving a Bool")
        end
      end

      def record(walk, others)
        walk.steps.each { |step| @digest.line(Spec.show(step)) }
        @digest.world(@program, walk.worlds.last)
        @digest.values(params_besides_trace(@law), others)
      end

      # Every state drawn from its type, until none of the laws that the starts are under is false of the world. Only a
      # clean false says no: where the law itself stops, it is judged on that world with those parameters.
      def lawful_start
        WORLD_TRIES.times do
          states = Spec.on(@suite.machine) { @program.states.map { |state| @generator.draw(state.type) } }
          start = start_at(@program.world_class.new(*states))
          return start if start
        end
        nil
      end

      def start_at(world)
        stops_with = nil
        @law.starts_under.each do |name|
          law = @program.laws.find { |other| other.name == name }
          others = other_params(law, [world])
          broke = ask(law, Walk.at(world).prefix(0), others)
          return nil if broke.is_a?(False)

          stops_with = others if broke && law == @law
        end
        Start.new(world:, stops_with:)
      end

      def params_besides_trace(law) = law.params.reject.with_index { |_, i| i == law.trace }

      # The law's other parameters, drawn with pools of every world of the trace.
      def other_params(law, worlds)
        params = params_besides_trace(law)
        return [] if params.empty?

        pools = Pools.from_worlds(@program, worlds)
        Spec.on(@suite.machine) { params.map { |param| @generator.draw(param.type, pools) } }
      end

      def walk_from(start)
        machine = @suite.machine
        Spec.on(machine) do
          start ? machine.world = start : reach_a_start(machine)
          steps = []
          worlds = [machine.world]
          stopped = nil
          while steps.size < @config.steps && stopped.nil?
            event = random_event(machine, @law.traced)
            stopped = Testing.stopped do
              reply = call(event)
              worlds << machine.world
              steps << Step.new(event:, reply:, before: worlds[-2], after: worlds[-1])
            end
          end
          Walk.new(steps:, worlds:, stopped:)
        end
      end

      # Random calls from the initial world. Where every rule of the modules reaches a foreign body, only the initial
      # world is known to be reached.
      def reach_a_start(machine)
        calls = @rng.below(@config.prefix + 1)
        calls = 0 if @law.start.empty?
        calls.times { call(random_event(machine, @law.start)) }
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
