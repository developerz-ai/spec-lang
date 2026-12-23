# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: laws over random traces.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # One thing that happened in a trace, and the world after it.
    Happened = Data.define(:event, :reply, :at, :world)

    # A law over a trace holds on every prefix of `traces` random traces of `steps` calls. Trace `i` comes from the seed of
    # (law, i): an odd `i` starts at a drawn world that the laws allow, an even one at the initial world after up to
    # `prefix` random calls, and every one of a law with a `@given` in the world that it makes. Each trace is judged with
    # several sets of the law's other parameters. The engine draws the same from the same seed.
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
        def self.at(world) = new(steps: [], worlds: [world])

        def initialize(stopped: nil, **) = super

        def prefix(count) = Trace.new(steps: steps.first(count), states: worlds.first(count + 1))
      end

      # What a law is judged on: a run, or two that begin in one world. `ends` has how many steps each has wherever the law
      # is asked: on every prefix of one, and of two as far as they had come after each turn.
      Runs = Data.define(:walks, :ends) do
        def self.one(walk) = new(walks: [walk], ends: (0..walk.steps.size).map { |count| [count] })

        # The traces, each with so many steps, in the order the law names them.
        def at(counts) = walks.zip(counts).map { |walk, count| walk.prefix(count) }

        def whole = at(walks.map { |walk| walk.steps.size })
      end

      # A drawn world, and the other parameters with which the law itself stops on it.
      Start = Data.define(:world, :stops_with)

      # `given`: the items of a `@given`, whose world every trace starts from.
      def initialize(suite, law, mentions, given)
        @suite = suite
        @program = suite.program
        @config = suite.config
        @law = law
        @mentions = mentions
        @given = given
        @digest = Digest.new
      end

      def outcome
        @begin = given_machine if @given.any?
        broken = Testing.heaviest(@config.traces) { |index| Testing.stopped { judge(index) } }
        broken ? Outcome.of(broken) : Outcome.pass(@digest)
      end

      private

      # Raises what breaks the law on a trace, or what stopped the trace.
      def judge(index)
        @index = index
        @rng = Rng.new(Rng.seed_for(@config.seed, @law.name, index))
        start = @begin.nil? && index.odd? ? lawful_start : nil
        runs = runs_from(start&.world)
        first = runs.walks.first
        sets = start&.stops_with ? [start.stops_with] : Array.new(sets_of(@law)) { other_params(@law, first, @rng) }
        ask_with(runs, sets, drawn: !start.nil?)
      end

      # The law of these runs, with each set of its other parameters. `drawn`: they start in a drawn world.
      def ask_with(runs, sets, drawn: false)
        record(runs.walks, sets)
        broke = sets.map { |others| shortest_break(runs, others) }
        return if drawn && broke.any? { |error| never_allowed?(error) }

        worst = Testing.heaviest(broke.size) { |set| broke[set] }
        raise worst if worst
        # Of a trace that stopped nothing more is known.
        stopped = runs.walks.filter_map(&:stopped).first
        raise stopped if stopped
      end

      # The machine in the world of the `@given`, once for all traces. No law that the starts are under is false of it.
      def given_machine
        machine = @suite.begin_at(@given)
        return machine if start_at(machine.seen, Rng.new(0))

        raise Ended.new("E-WORLD", "a law that the starts are under is false of the world this `@given` makes")
      end

      def runs_from(start) = Runs.one(walk_from(start))

      # Whether the law is only false of the drawn world itself, where it is assumed: the start was drawn before its
      # other parameters. Where one set refutes it, that world was never allowed, and nothing that came of it counts.
      def never_allowed?(broke) = broke.is_a?(False) && broke.steps.zero? && @law.starts_under.include?(@law.name)

      # The law at every place, the start included. Of what breaks it the heaviest, then the first.
      def shortest_break(runs, others)
        return if @law.whole_decides && ask(@law, runs.whole, others).nil?

        Testing.heaviest(runs.ends.size) { |place| ask(@law, runs.at(runs.ends[place]), others) }
      end

      # Why a law does not hold of its traces: that it is false, or what it stopped with.
      def ask(law, traces, others)
        Testing.stopped do
          args = others.dup.insert(law.trace, traces.first)
          args.insert(law.beside, traces.last) if law.beside
          raise False.new(law, traces.first.steps.size) unless Testing.holds?(law, args, @suite.machine)
        end
      end

      def record(walks, sets)
        walks.each do |walk|
          walk.steps.each { |step| @digest.line(Spec.show(step)) }
          @digest.world(@program, walk.worlds.last)
        end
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
          state.hidden? || (!whole && generator.keeps?) ? at_first : generator.draw(state.type, state.labels)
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
            broke = ask(law, [alone.prefix(0)], others)
            return nil if broke.is_a?(False)

            stops_with ||= others if broke && law == @law
          end
        end
        Start.new(world:, stops_with:)
      end

      def params_besides_trace(law) = law.params.reject.with_index { |_, i| [law.trace, law.beside].include?(i) }

      # Without another parameter there is one way to ask.
      def sets_of(law) = params_besides_trace(law).empty? ? 1 : SETS

      # One set of the law's other parameters, drawn with one world of the walk in reach and the call that led there.
      def other_params(law, walk, rng)
        params = params_besides_trace(law)
        return [] if params.empty?

        at = rng.below(walk.worlds.size)
        event = at.zero? ? nil : walk.steps[at - 1].event
        generator = Generator.new(rng, @mentions, in_reach(walk.worlds[at], event))
        Spec.on(@suite.machine) { params.map { |param| generator.draw(param.type, param.labels) } }
      end

      # The values of a world, before them those of the arguments of the call that led there.
      def in_reach(world, event = nil)
        params = event ? event.rule.params : []
        arguments = params.each_with_index.map { |param, i| [param.type, event.args[i], param.labels] }
        Sights.new(arguments + Seen.places(@program, world))
      end

      # The machine where a trace starts: in the world of the `@given`, at a drawn world, or where random calls lead.
      def begun(start)
        return @begin.dup if @begin

        machine = @suite.machine
        Spec.on(machine) { start ? machine.world = start : reach_a_start(machine) }
        machine
      end

      def walk_from(start)
        machine = begun(start)
        first = machine.seen
        rows = []
        stopped = nil
        Spec.on(machine) do
          @config.steps.times do
            break if stopped

            stopped = Testing.stopped { rows.concat([made(machine, random_event(machine, @law.traced))].compact) }
          end
        end
        walked(first, rows, stopped)
      end

      # The trace of what happened since the world was `first`.
      def walked(first, rows, stopped)
        worlds = [first, *rows.map(&:world)]
        steps = rows.zip(worlds).map do |row, before|
          Step.new(event: row.event, reply: row.reply, before:, after: row.world, at: row.at)
        end
        Walk.new(steps:, worlds:, stopped:)
      end

      # A call from outside, and what it did; nil when it was not made.
      def made(machine, event)
        machine.drawn(event.rule) { Happened.new(event:, reply: call(event), at: machine.now, world: machine.seen) }
      end

      # Random calls from the initial world. Where every rule of the modules reaches a foreign body, only the initial
      # world is known to be reached.
      def reach_a_start(machine)
        calls = @rng.below(@config.prefix + 1)
        calls = 0 if @law.start.empty?
        calls.times { lead(machine, random_event(machine, @law.start)) }
      end

      # A call that leads to a start.
      def lead(machine, event) = machine.drawn(event.rule) { call(event) }

      def random_event(machine, rules)
        Spec.stop!("E-GEN", "a trace with no rules") if rules.empty?
        rule = @program.rules.fetch(@rng.pick(rules))
        generator = Generator.new(@rng, @mentions, rule.params.empty? ? Sights.new : in_reach(machine.world))
        Event.new(rule:, args: rule.params.map { |param| generator.draw(param.type, param.labels) })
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
