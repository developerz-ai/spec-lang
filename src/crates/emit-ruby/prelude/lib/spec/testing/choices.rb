# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: traces in which things wait and time passes.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # A law of a program with a Schedule. Its trace is a list of choices: a call, something that waits, a length of time,
    # a delivery that comes once more, a crash.
    class ScheduledRun < LawRun
      # How much of what waits runs after each call that leads to a start.
      SETTLED = 100

      private

      def given_machine
        super.tap do |machine|
          waits = machine.under_way - @law.caused
          next if waits.empty?

          raise Ended.new("E-OPEN", "`#{waits.first}` waits in the world of this `@given`, and the law does not trace it")
        end
      end

      def begun(start)
        seed = Rng.seed_for(@config.seed, "#{@law.name}#world", @index)
        machine_at(seed, Chance.new(crash: @law.crash)) do |machine|
          start ? machine.stand(start) : reach_a_start(machine)
        end
      end

      # The machine where a trace starts, whose world has this seed: in the world of the `@given`, or where the block leads.
      # `outside` says from there on what becomes of the calls to the outside.
      def machine_at(seed, outside)
        @machine = @begin ? @begin.dup : @suite.machine
        Spec.on(@machine) do
          @machine.seed(seed)
          @machine.trail = Trail.begin
          yield @machine unless @begin
          @machine.trail = Trail.begin(fires: @law.fires, outside:)
        end
        @machine
      end

      def made(machine, event)
        machine.drawn(event.rule) do
          machine.happens(event.rule, event.args)
          machine.trail.steps.last
        end
      end

      def walk_from(start)
        begun(start)
        followed do
          choices.times { break unless choose }
        end
      end

      # The trace of what the block makes happen, and what comes after it where the law asks for that.
      def followed(&)
        first = @machine.seen
        begins = @machine.now
        Spec.on(@machine) do
          stopped = Testing.stopped(&)
          rows = @machine.trail.steps
          tail = nil
          stopped ||= Testing.stopped { tail = FairEnd.new(@machine, @law, rows.size).tail } if @law.ahead
          walked(first, begins, rows, stopped:, tail:)
        end
      end

      def reach_a_start(machine)
        super
        machine.forget
      end

      # A call that leads to a start, and what it caused.
      def lead(_machine, event)
        in_order do
          happens(event)
          SETTLED.times do
            waiting = @machine.ready
            break if waiting.empty?

            @machine.perform(waiting[@machine.pick(waiting.size)])
          end
        end
      end

      # The trace's own numbers say what comes first.
      def in_order
        @machine.order = @rng
        yield
      ensure
        @machine.order = nil
      end

      def happens(event) = @machine.drawn(event.rule) { @machine.happens(event.rule, event.args) }

      # One choice. False when nothing can happen.
      def choose
        waiting = @machine.ready
        rules = callable(@machine, @law.traced)
        case kind(rules, waiting)
        when nil then return false
        when :call
          event = random_event(@machine, rules)
          in_order { happens(event) }
        when :ready
          turn = waiting[one_of(waiting.size)]
          in_order { @machine.perform(turn) }
        when :advance then pass_time
        when :again
          again = @machine.trail.again
          index = one_of(again.size)
          in_order { @machine.deliver(again.delete_at(index)) }
        when :crash then @machine.crashed
        end
        true
      end

      # Which kind of choice, by weight among those that are possible. Where only a call is, nothing is drawn.
      def kind(rules, waiting)
        possible = [
          [:call, 4, rules.any?], [:ready, 4, waiting.any?], [:advance, 2, @law.timed],
          [:again, 1, @machine.trail.again.any?], [:crash, 1, @law.crash]
        ].select(&:last)
        return possible.first&.first if possible.empty? || possible.map(&:first) == [:call]

        at = @rng.below(possible.sum { |_, weight, _| weight })
        possible.find { |_, weight, _| (at -= weight).negative? }.first
      end

      def one_of(count) = count > 1 ? @rng.below(count) : 0

      # One thing that is due, or a length of time and all that falls due in it.
      def pass_time
        if @machine.due.any? && @rng.below(2).zero?
          in_order { @machine.first_due(@machine.due) }
        else
          length = [a_length, 1].max
          in_order { @machine.advance(length) }
        end
      end

      # One of the lengths the program is written with, one more, one less, or any up to twice the longest.
      def a_length
        lengths = @program.schedule.durations
        way = @rng.below(4)
        return @rng.between(0, (lengths.max || 0) * 2) if way == 3

        [(@rng.pick(lengths) || 0) + [0, 1, -1][way], 0].max
      end
    end
  end
end
