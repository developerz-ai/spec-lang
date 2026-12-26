# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: what happens between two commits.
# The same in every generated project; change the printer, not this file.

require_relative "follows"
require_relative "passes"

module Spec
  module Testing
    # What a trace adds to a machine: what happened, each a Happened; the timers that fire; what becomes of the calls to the
    # outside when no test asked for something (a Chance or a Plan, nil: they are answered); the deliveries that may come
    # once more.
    Trail = Struct.new(:steps, :fires, :outside, :again) do
      def self.begin(fires: [], outside: nil) = new([], fires, outside, [])
    end

    # The calls to the outside in a drawn trace: now and then one is lost, or cut off by a crash. A call that names no
    # failure is never lost.
    Chance = Data.define(:crash) do
      def answer(machine, fails, asked)
        return asked if asked

        case machine.pick(8)
        when 5 then :replies if fails
        when 6 then :requests if fails
        when 7 then :crash if crash
        end
      end
    end

    # A machine with a clock, a queue and runs of tasks. What they are is states and rules of the program; this says when
    # something is a commit, and what comes next.
    class Scheduler < Machine
      include Passes

      # How many of the commits of one call may lose a race.
      CONFLICTS = 5
      # How much falls due in one length of time of a trace: with a second and a week in a program there is no end else.
      FALLEN = 100
      MOST = (1 << 32) - 1

      # When, what (a Schedule::Fall) and the fields it has.
      Due = Data.define(:at, :fall, :fields)

      # `order` is the Rng that says which of several things comes first, or nil: the first. `trail` is a trace's Trail,
      # or nil in a test.
      attr_accessor :order, :trail

      def initialize(program, **)
        super
        @plan = program.schedule
        @faults = Hash.new(0)
        @goes_on = false
        @seeded = false
      end

      # Another that stands in the same world: what a trace saw stays behind.
      def initialize_copy(source)
        super
        @faults = @faults.dup
        @goes_on = false
        @order = @trail = nil
      end

      # ---- calls ----

      # A call as a body writes it. From a test it is a commit, and all that it causes happens at once.
      def call(name, args)
        rule = rule(name)
        return @plan.start?(name) ? outside(rule, args) : unwrap(outcome(rule, args)) if @strand

        run = @plan.runs_of(name)
        given = answer { run ? direct(run, args) : outside(rule, args) }
        settle
        unwrap(given)
      end

      # A call from outside every rule: one commit, or nothing at all. The block hears the arguments once all are there, the
      # defaults too.
      def outside(rule, args)
        lost = 0
        loop do
          before = [@world, @handlers]
          all = rule.fill(args)
          yield all if block_given?
          given = rule.call(all)
          if @faults[:conflicts].zero?
            committed
            return given
          end
          @world, @handlers = before
          @faults[:conflicts] -= 1
          lost += 1
          Spec.fail!("Contended") if lost == CONFLICTS
        end
      end

      # The same as a step of a trace: what it gave, or the refusal. One whose default failed is no call, and no step.
      def outcome(rule, args)
        made = nil
        given = answer { outside(rule, args) { |all| made = all } }
        happened(rule, made, given) if made
        given
      end

      # The start of a task from outside. It is a step of a trace when a kept reply answers it, or when it is refused.
      def start_run(run, args)
        made = nil
        given = answer { outside(rule(run.start), args) { |all| made = all } }
        return if made.nil?

        if given.is_a?(Err)
          happened(rule(run.task), made, given)
        elsif given.value.variant_name == "Known"
          happened(rule(run.task), made, Ok.new(given.value.spec_fields.first))
        end
      end

      # A call that no body wrote: of a trace, or of what waited.
      def happens(rule, args)
        run = @plan.runs_of(rule.name)
        run ? start_run(run, args) : outcome(rule, args)
      end

      # ---- the queue ----

      # What may run now.
      def ready = fn(@plan.ready).call([])

      # Runs what waits, and what that causes, until nothing does: all that follows a call, or more of it.
      def settle(call = Follows.new)
        until (waiting = ready).empty?
          turn = waiting[pick(waiting.size)]
          next perform(turn) unless call.turn

          who = fn(@plan.who).call([turn])
          before = unfinished
          perform(turn)
          call.going << who if unfinished >= before
        end
      end

      # How much is under way: deliveries that wait, and runs that have not ended.
      def unfinished = fn(@plan.unfinished).call([])

      # One of `count`: the first, unless an order is drawn.
      def pick(count) = @order && count > 1 ? @order.below(count) : 0

      # Runs one of what is ready: an item of the queue, or a run.
      def perform(turn)
        if turn.spec_tag.zero?
          queued = rule(@plan.take).call(turn.spec_fields)
          delivered(queued)
          deliver(queued)
        else
          advance_run(@plan.runs.fetch(turn.spec_tag - 1), turn.spec_fields.last)
        end
      end

      # Calls whom the item waits for. When that refuses, the delivery was made all the same.
      def deliver(queued)
        wait = @plan.waits.fetch(queued.item.spec_tag)
        fields = queued.item.spec_fields.each
        args = wait.given.map { |given| given ? fields.next : ABSENT }
        happens(rule(wait.rule), args)
      end

      # ---- time ----

      def now = @world.public_send(@plan.now)

      # `clock.at(t)`
      def clock_at(time)
        Spec.stop!("E-CLAIM", "a time before the world began") if time.negative?
        rule(@plan.set).call([time])
      end

      # `clock.advance(d)`: what falls due on the way happens at its time.
      def advance(length)
        Spec.stop!("E-CLAIM", "time does not go back: `clock.advance` of less than nothing") if length.negative?
        target = Spec.int(now + length)
        fallen = 0
        until fallen == FALLEN && @trail
          falls = due
          return rule(@plan.set).call([target]) if falls.empty? || falls.first.at > target

          first_due(falls)
          settle
          fallen += 1
        end
      end

      # `tasks.drain()`: until no run sleeps. Timers stand still.
      def drain
        call = Follows.new
        settle(call)
        loop do
          falls = due
          break if falls.none? { |one| one.fall.kind == :wake }

          call.turn
          first_due(falls.reject { |one| one.fall.kind == :timer })
          settle(call)
        end
        rule(@plan.set).call([now])
      end

      # What falls due, the first first; in a trace without the timers that do not fire there.
      def due
        falls = fn(@plan.due).call([]).map do |one|
          Due.new(one.at, @plan.falls.fetch(one.what.spec_tag), one.what.spec_fields)
        end
        return falls if @trail.nil?

        falls.reject { |one| one.fall.kind == :timer && !@trail.fires.include?(@plan.timers.fetch(one.fall.of).rule) }
      end

      # Does the first thing that is due, of several at one time the first in the source.
      def next_due
        first = due.first
        fall(first) if first
      end

      # Whether a run goes on at a time that is still to come.
      def asleep? = due.any? { |one| one.fall.kind == :wake }

      # The tasks with a run that has not ended, whether it sleeps or not.
      def under_way
        live = @plan.runs.select do |run|
          @world.public_send(run.runs).any? { |_, record| record.end_.spec_tag.zero? }
        end
        live.map(&:task)
      end

      # Does the first thing that is due. Of several at one time a test takes the first in the source, a trace any.
      def first_due(falls)
        tied = first_of(falls)
        fall(tied[@trail ? pick(tied.size) : 0]) if tied.any?
      end

      # All that is due at the time that comes first.
      def due_next = first_of(due)

      # It happens at its time, and nothing yet that it causes.
      def fall(due)
        @world = @world.with(@plan.now => [now, due.at].max)
        case due.fall.kind
        when :timer then fire(@plan.timers.fetch(due.fall.of))
        when :deadline
          deadline = rule(due.fall.of)
          deadline.call(due.fields)
          committed
          happened(deadline, due.fields, Ok.new(nil))
        when :wake then rule(@plan.runs.fetch(due.fall.of).wake).call([due.fields.last])
        end
      end

      # ---- chance ----

      # The seed of a world that no other handed on.
      def seed(number)
        return if @goes_on

        count(:seed) { number }
        count(:words) { number } unless @seeded
      end

      # `random.seed(n)`
      def seed_words(number)
        count(:words) { number & Rng::MASK }
        @seeded = true
      end

      # What is drawn from here on begins at the seed, and identities are counted from `ids`.
      def chance_from(seed, ids)
        count(:words) { seed }
        count(:ids) { ids }
      end

      def ids = @world.public_send(@plan.counters).ids

      # The world is the end of another test's: its seed too.
      def go_on(world)
        @world = world
        @goes_on = true
      end

      # What was still to go wrong there, too.
      def take_over(ended, began, own)
        return false unless super

        left = ended.faults_left
        return true if left.empty? || left == faults_left
        return false if faults_left.any?

        @faults.update(left)
        true
      end

      def faults_left = @faults.reject { |_, times| times.zero? }

      def fresh_id
        number = count(:ids) { |ids| ids + 1 }
        Spec.stop!("E-RUNTIME", "2^32 fresh ids were taken") if number > MOST
        low = @world.public_send(@plan.counters).seed & MOST
        MOST + 1 + (((number ^ low) * 0x9E37_79B1) & MOST)
      end

      def random_int(range)
        last = range.exclude_end? ? range.end - 1 : range.end
        Spec.stop!("E-CLAIM", "a number of an empty range") if last < range.begin
        range.begin + (two_words % (last - range.begin + 1))
      end

      def random_token = format("%032x", two_words)

      # ---- what a test makes go wrong ----

      def conflict(times) = fault(:conflicts, times)

      def duplicate(times) = fault(:twice, times)

      # `net.drop(n, leg: request)`; the first leg is the reply.
      def drop(times, leg) = fault(leg.spec_tag.zero? ? :replies : :requests, times)

      # Between two steps of a test nothing is under way but runs that sleep, and those lose nothing.
      def crash = nil

      # A call to the outside: its request or its reply may be lost, and it may arrive twice.
      def effect(key, name, args)
        operation = @program.handlers.fetch(key).ops[name]
        return super unless operation&.kind == :task

        how = answered(operation.fails)
        Spec.fail!(operation.fails) if how == :requests
        given = super
        case how
        when :replies then Spec.fail!(operation.fails)
        when :twice then super
        when :crash then throw :paused
        end
        given
      end

      # ---- worlds ----

      # A drawn world: the schedule begins with it.
      def stand(world)
        @program.states.reject(&:hidden?).each do |state|
          @world = @world.with(state.member => world.public_send(state.member))
          placed(state)
        end
      end

      # The state was written from outside every rule: each place of a flow in it takes its variant now.
      def placed(state)
        @plan.since.select { |since| since.state == state.member }.each do |since|
          stays = fn(since.stays).call([@world.public_send(state.member), now])
          @world = @world.with(since.since => stays)
        end
      end

      # Whatever is still under way is gone.
      def forget = rule(@plan.forget).call([])

      # `core.crash()` as a step of a trace: a pass that stopped half way is lost, and nothing else.
      def crashed = happened(rule(@plan.crash), [], Ok.new(nil))

      private

      def rule(name) = @program.rules.fetch(name)

      def fn(name) = @program.fns.fetch(name)

      # The block's value, or the refusal it ended in.
      def answer
        Ok.new(yield)
      rescue Failure => e
        Err.new(e)
      end

      def unwrap(reply) = reply.is_a?(Err) ? raise(reply.error) : reply.value

      def committed = count(:commits) { |commits| commits + 1 }

      # Changes one of the schedule's counters; gives what it was.
      def count(name)
        counters = @world.public_send(@plan.counters)
        was = counters.public_send(name)
        @world = @world.with(@plan.counters => counters.with(name => yield(was)))
        was
      end

      def first_of(falls) = falls.take_while { |one| one.at == falls.first.at }

      def happened(rule, args, reply)
        rule, args = rule(rule.on_behalf), args.drop(1) if rule.on_behalf
        @trail&.steps&.push(Happened.new(event: Event.new(rule:, args:), reply:, at: now, world: seen))
      end

      # A delivery was made: in a trace it may come once more, and the one before it, to the same listener of the same
      # commit, no longer.
      def delivered(queued)
        wait = @plan.waits.fetch(queued.item.spec_tag)
        return if @trail.nil? || !wait.event

        @trail.again.reject! do |other|
          other.commit == queued.commit && @plan.waits.fetch(other.item.spec_tag).rule == wait.rule
        end
        @trail.again << queued
      end

      # The rule of a timer. It is no step of a trace when it changed nothing, refused nothing and made nothing run.
      def fire(timer)
        rule(timer.fired).call([])
        called = rule(timer.rule)
        args = Array.new(called.params.size, ABSENT)
        return happens(called, args) if @trail.nil? || @plan.runs_of(timer.rule)

        before = [seen, ready.size]
        @trail.steps.pop if happens(called, args).is_a?(Ok) && before == [seen, ready.size]
      end

      def word
        state = count(:words) { |words| (words + Rng::GOLDEN) & Rng::MASK }
        Rng.new(state).next_u64
      end

      def two_words = (word << 64) | word

      def fault(kind, times)
        Spec.stop!("E-CLAIM", "a count of faults counts from 0") unless times.between?(0, MOST)
        @faults[kind] += times
        nil
      end

      # What becomes of a call to the outside; one that names no failure is never lost. What a test asked for comes first,
      # also in a trace that starts where the test ended.
      def answered(fails)
        asked = %i[requests replies twice].find { |kind| @faults[kind].positive? } if fails
        @faults[asked] -= 1 if asked
        @trail&.outside ? @trail.outside.answer(self, fails, asked) : asked
      end
    end
  end
end
