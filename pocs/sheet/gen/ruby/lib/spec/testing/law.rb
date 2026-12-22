# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: laws over random traces.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # A law holds on every prefix of `traces` random traces of `steps` calls. Trace `i` comes from the seed of (law, i):
    # an odd `i` starts at a drawn world that the laws allow, an even one at the initial world after up to `prefix`
    # random calls. Each trace is judged with several sets of the law's other parameters. The engine draws the same from
    # the same seed.
    class LawRun
      WORLD_TRIES = 200
      # With how many sets of its other parameters a law is asked.
      SETS = 8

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

      def initialize(suite, law, mentions)
        @suite = suite
        @program = suite.program
        @config = suite.config
        @law = law
        @mentions = mentions
        @digest = Digest.new
      end

      def outcome
        broken = Testing.heaviest(@config.traces) { |index| Testing.stopped { judge(index) } }
        broken ? Outcome.of(broken) : Outcome.pass(@digest)
      end

      private

      # Raises what breaks the law on a trace, or what stopped the trace.
      def judge(index)
        @index = index
        @rng = Rng.new(Rng.seed_for(@config.seed, @law.name, index))
        start = index.odd? ? lawful_start : nil
        walk = walk_from(start&.world)
        sets = start&.stops_with ? [start.stops_with] : Array.new(sets_of(@law)) { other_params(@law, walk, @rng) }
        record(walk, sets)
        broke = sets.map { |others| shortest_break(walk, others) }
        return if start && broke.any? { |error| never_allowed?(error) }

        worst = Testing.heaviest(broke.size) { |set| broke[set] }
        raise worst if worst
        # Of a trace that stopped nothing more is known.
        raise walk.stopped if walk.stopped
      end

      # Whether the law is only false of the drawn world itself, where it is assumed: the start was drawn before its
      # other parameters. Where one set refutes it, that world was never allowed, and nothing that came of it counts.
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

      def record(walk, sets)
        walk.steps.each { |step| @digest.line(Spec.show(step)) }
        @digest.world(@program, walk.worlds.last)
        sets.each { |others| @digest.values(params_besides_trace(@law), others) }
      end

      # Every state drawn from its type, until none of the laws that the starts are under is false of the world. Only a
      # clean false says no: where the law itself stops, it is judged on that world with those parameters.
      def lawful_start
        initial = @suite.machine.world
        there = in_reach(initial)
        WORLD_TRIES.times do |attempt|
          own = Rng.new(@rng.next_u64)
          generator = Generator.new(own, @mentions, there)
          world = Spec.on(@suite.machine) { draw_world(generator, initial, whole: attempt.zero?) }
          start = start_at(world, own)
          return start if start
        end
        nil
      end

      # Every state drawn, or some of them as they are in the initial world.
      def draw_world(generator, initial, whole:)
        states = @program.states.zip(initial.deconstruct).map do |state, at_first|
          state.hidden? || (!whole && generator.keeps?) ? at_first : generator.draw(state.type)
        end
        @program.world_class.new(*states)
      end

      def start_at(world, rng)
        stops_with = nil
        alone = Walk.at(world)
        @law.starts_under.each do |name|
          law = @program.laws.find { |other| other.name == name }
          sets_of(law).times do
            others = other_params(law, alone, rng)
            broke = ask(law, alone.prefix(0), others)
            return nil if broke.is_a?(False)

            stops_with ||= others if broke && law == @law
          end
        end
        Start.new(world:, stops_with:)
      end

      def params_besides_trace(law) = law.params.reject.with_index { |_, i| i == law.trace }

      # Without another parameter there is one way to ask.
      def sets_of(law) = law.params.size == 1 ? 1 : SETS

      # One set of the law's other parameters, drawn with one world of the walk in reach and the call that led there.
      def other_params(law, walk, rng)
        params = params_besides_trace(law)
        return [] if params.empty?

        at = rng.below(walk.worlds.size)
        event = at.zero? ? nil : walk.steps[at - 1].event
        generator = Generator.new(rng, @mentions, in_reach(walk.worlds[at], event))
        Spec.on(@suite.machine) { params.map { |param| generator.draw(param.type) } }
      end

      # The values of a world, before them those of the arguments of the call that led there.
      def in_reach(world, event = nil)
        arguments = event ? event.rule.params.map(&:type).zip(event.args) : []
        Seen.all(arguments + Seen.places(@program, world))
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
        generator = Generator.new(@rng, @mentions, rule.params.empty? ? Seen.new : in_reach(machine.world))
        Event.new(rule:, args: rule.params.map { |param| generator.draw(param.type) })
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
