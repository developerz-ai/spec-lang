# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: what comes after a trace.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What happens after the last of `steps` steps, when nobody calls any more and nothing goes wrong: what waits runs, and
    # what is due happens at its time. Nothing is drawn.
    class FairEnd
      # How many things may fall due, and how much may run after each of them, before nobody looks any longer.
      WATCHED = 1000
      # The same where the law says for how long it asks: that may be an hour of a timer that rings every second.
      WATCHED_FOR_A_TIME = 10_000

      def initialize(machine, law, steps)
        @machine = machine
        @law = law
        @steps = steps
        @last = machine.seen
        @worlds = []
        # The timers that rang since something changed, and changed nothing.
        @idle = []
      end

      def tail
        @machine.trail = Trail.begin(fires: @law.fires)
        limit = @law.horizon && (@machine.now + @law.horizon)
        ends = 0
        (limit ? WATCHED_FOR_A_TIME : WATCHED).times do
          settle
          break unless @machine.ready.empty?

          due = @machine.due
          return Tail.new(worlds: @worlds, until: ends, rest: true) if due.all? { |one| idle?(one.fall) }

          ends = due.first.at
          break if limit && ends > limit

          happen(due.first.fall)
        end
        Tail.new(worlds: @worlds, until: ends, rest: false)
      end

      private

      def settle
        WATCHED.times do
          first = @machine.ready.first
          break if first.nil?

          @machine.perform(first)
        end
        @idle.clear if changed?
      end

      def happen(fall)
        @machine.next_due
        if !changed? && fall.kind == :timer && @machine.ready.empty? then @idle << fall.of
        else @idle.clear
        end
      end

      def idle?(fall)
        fall.kind == :timer && @idle.include?(fall.of) && @machine.program.schedule.timers.fetch(fall.of).timeless
      end

      # Takes the worlds of what happened now; whether one of them is another than the one before it.
      def changed?
        rows = @machine.trail.steps
        changed = [@last, *rows.map(&:world)].each_cons(2).any? { |before, after| before != after }
        rows.each { |row| @worlds << @machine.program.moment(row.world, row.at, @steps + @worlds.size + 1) }
        @last = rows.last.world if rows.any?
        rows.clear
        changed
      end
    end
  end
end
