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
        machine = @begin ? @begin.dup : @suite.machine
        Spec.on(machine) do
          machine.seed(seed)
          machine.trail = Trail.begin
          yield machine unless @begin
          machine.trail = Trail.begin(fires: @law.fires, outside:)
        end
        machine
      end

      def rows_of(machine) = machine.trail.steps

      def tail_of(machine, steps) = FairEnd.new(machine, @law, steps).tail

      # A call of a trace; nil when it was not made.
      def made(machine, event)
        machine.drawn(event.rule) do
          machine.happens(event.rule, event.args)
          true
        end
      end

      def reach_a_start(machine)
        super
        machine.forget
      end

      # A call that leads to a start, and what it caused.
      def lead(machine, event)
        in_order(machine, @rng) do
          made(machine, event)
          SETTLED.times do
            waiting = machine.ready
            break if waiting.empty?

            machine.perform(waiting[machine.pick(waiting.size)])
          end
        end
      end

      # The numbers of `rng` say what comes first.
      def in_order(machine, rng)
        machine.order = rng
        yield
      ensure
        machine.order = nil
      end

      def next_choice(machine, close = nil)
        ready = machine.ready
        rules = callable(machine, close ? close.rules : @law.traced)
        case kind = next_kind(machine, rules, ready)
        when :call then choice(kind, random_event(machine, rules, close))
        when :ready then choice(kind, one_of(ready.size))
        when :again then choice(kind, one_of(machine.trail.again.size))
        when :advance then (next_moment(machine) if close && @rng.chance(3, 4)) || next_time(machine)
        when :crash then choice(kind)
        end
      end

      def does(machine, choice, _rows, rng)
        of = choice.of
        in_order(machine, rng) do
          case choice.kind
          when :call then return !made(machine, of).nil?
          when :ready then return among(machine.ready, of) { |turn| machine.perform(turn) }
          when :again then return among(machine.trail.again, of) { machine.deliver(machine.trail.again.delete_at(of)) }
          when :due then return among(machine.due_next, of) { |due| machine.fall(due) }
          when :advance then machine.advance(of)
          when :crash then machine.crashed
          end
        end
        true
      end

      # The block takes the item with this number. False when there are fewer.
      def among(items, number)
        return false if number >= items.size

        yield items[number]
        true
      end

      # Which kind of choice, by weight among those that are possible. Where only a call is, nothing is drawn.
      def next_kind(machine, rules, waiting)
        passes = @law.timed && !(@law.prompt && waiting.any?)
        possible = [
          [:call, 4, rules.any?], [:ready, 4, waiting.any?], [:advance, 2, passes],
          [:again, 1, machine.trail.again.any?], [:crash, 1, @law.crash]
        ].select(&:last)
        return possible.first&.first if possible.empty? || possible.map(&:first) == [:call]

        at = @rng.below(possible.sum { |_, weight, _| weight })
        possible.find { |_, weight, _| (at -= weight).negative? }.first
      end

      def one_of(count) = count > 1 ? @rng.below(count) : 0

      # One thing that is due, alone so that a call may come before the next, or a length of time and all that falls due
      # in it.
      def next_time(machine)
        due = machine.due_next
        return choice(:due, one_of(due.size)) if due.any? && @rng.below(2).zero?

        choice(:advance, [a_length, 1].max)
      end

      # Time goes to the next moment, just before it or just after it: one at which something is due, or one that the world
      # keeps, or a length of the program after it. Nil where none is to come.
      def next_moment(machine)
        due = machine.due_next
        falls = [due.first.at, machine.now].max if due.any?
        edge = next_edge(machine)
        at = falls && (edge.nil? || @rng.chance(1, 2)) ? falls : edge
        return if at.nil?

        by = at - machine.now
        case @rng.below(4)
        when 0 then at == falls ? choice(:due, one_of(due.size)) : choice(:advance, by)
        when 1 then choice(:advance, [by - 1, 1].max)
        else choice(:advance, by + 1)
        end
      end

      def next_edge(machine)
        lengths = @program.schedule.durations
        kept = Seen.all(Seen.places(@program, machine.world)).times
        kept.product(lengths).map(&:sum).select { |at| at > machine.now }.min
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
