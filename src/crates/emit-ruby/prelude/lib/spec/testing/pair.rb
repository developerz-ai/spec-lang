# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: laws over two traces.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What makes a LawRun one of two runs: the second begins in the same world and is the first with a few of its calls
    # left out, changed, or others added between them, drawn as the engine draws them. In neither does anything happen
    # but calls.
    module Paired
      # How often the second run goes its own way, at most.
      EDITS = 4
      # How many identities one call can make here.
      IDS = 1 << 20

      # One of the two: its machine, what happened so far and the error of the call that has no reply.
      Side = Struct.new(:machine, :rows, :stopped)

      # What the second run does where the first makes a call, and behind the last: how many calls of its own it makes
      # before, and whether it makes this one, not (:without), or with another argument (:changed).
      Place = Struct.new(:own, :way)

      # The chance of the two. A call draws from a row of its own, which is given by the call and by how many like it came
      # before: so what one caller is answered does not hang on what the others did.
      class Chances
        # `numbers` has the number of each call of either run, in the order they were made, those of the first run first,
        # and `from` is that of the first. The identities of a call are counted from its number.
        def initialize(seed, from, numbers = {})
          @seed = seed
          @from = from
          @numbers = numbers
          @likes = Hash.new(0)
        end

        # Of the run beside this one, which is over.
        def beside = Chances.new(@seed, @from, @numbers)

        # Where the numbers of the event begin, and its identities.
        def row(event)
          call = Spec.show(event)
          like = @likes[call]
          @likes[call] += 1
          number = @numbers[[call, like]] ||= @from + @numbers.size
          [Rng.seed_for(@seed, call, like), number * IDS]
        end
      end

      private

      def runs_from(start)
        machine = begun(start)
        world = machine.seen
        begins = machine.now
        first, second = [machine, twin(machine)].map { |one| Side.new(one, [], nil) }
        chances = Chances.new(Rng.seed_for(@config.seed, "#{@law.name}#world", @index), (made_by(machine) / IDS) + 1)
        @config.steps.times do
          break if first.stopped || callable(first.machine, @law.traced).empty?

          first.stopped = Testing.stopped { make(first, chances, drawn(first, @law.traced)) }
        end
        ends = beside(first.rows, second, chances.beside)
        walks = [first, second].map { |side| walked(world, begins, side.rows, stopped: side.stopped) }
        LawRun::Runs.new(walks:, ends:)
      end

      # Another machine that stands where this one does.
      def twin(machine)
        machine.dup.tap do |twin|
          twin.trail = Trail.begin(fires: machine.trail.fires, outside: machine.trail.outside) if @program.schedule
        end
      end

      # How many identities the machine has made. Only one with a schedule makes any, or draws.
      def made_by(machine) = @program.schedule ? machine.ids : 0

      # Makes the second run beside the steps of the first, and says how many steps the two have wherever the law is
      # asked: at the start, then after each turn.
      def beside(rows, second, chances)
        ends = [[0, 0]]
        turn = lambda do |event, done|
          second.stopped = Testing.stopped { make(second, chances, event) } if event
          ends << [done, second.rows.size]
        end
        places(rows.size).each_with_index do |place, at|
          place.own.times do
            next if callable(second.machine, @law.traced).empty?

            own = drawn(second, @law.traced)
            # The order in which what a call causes would come.
            @rng.next_u64
            turn.call(own, at)
            return ends if second.stopped
          end
          break if at == rows.size

          turn.call(event_beside(place.way, second, rows[at].event), at + 1)
          break if second.stopped
        end
        ends
      end

      # `below(EDITS) + 1` times the second run goes its own way; a call that is left out is not changed as well.
      def places(count)
        places = Array.new(count + 1) { Place.new(0, nil) }
        (@rng.below(EDITS) + 1).times do
          at = @rng.below(count + 1)
          how = @rng.below(4)
          place = places[at]
          if how == 3 || at == count then place.own += 1
          elsif how < 2 then place.way = :without
          else place.way ||= :changed
          end
        end
        places
      end

      # The call that the second run makes in the place of `event`. A changed one has one argument of another call of the
      # rule, drawn where the second run is.
      def event_beside(way, second, event)
        return event if way.nil?
        return if way == :without || event.args.empty? || callable(second.machine, [event.rule.name]).empty?

        other = drawn(second, [event.rule.name])
        at = @rng.below(event.args.size)
        args = event.args.dup
        args[at] = other.args[at]
        event.with(args:)
      end

      def drawn(side, rules)
        Spec.on(side.machine) { random_event(side.machine, callable(side.machine, rules)) }
      end

      # A call from outside, and what it did.
      def make(side, chances, event)
        seed, ids = chances.row(event)
        machine = side.machine
        Spec.on(machine) do
          machine.chance_from(seed, ids) if @program.schedule
          row = made(machine, event)
          side.rows << row if row
        end
        return if made_by(machine) <= ids + IDS

        Spec.stop!("E-RUNTIME", "one call took more than #{IDS} fresh ids, where two runs are compared")
      end
    end
  end
end
