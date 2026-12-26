# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: laws over two traces.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What makes a LawRun one of two runs: the second begins in the same world and is the first with a few of its choices
    # left out, calls changed, or others added between them, drawn as the engine draws them.
    module Paired
      # How often the second run goes its own way, at most.
      EDITS = 4
      # How many identities one choice can make here.
      IDS = 1 << 20

      # One of the two: its machine, what happened so far and what stopped it.
      Side = Struct.new(:machine, :rows, :stopped)

      # What the second run does where the first has a choice, and behind the last: how many of its own it makes before, and
      # whether it makes this one, not (:without), or a call with another argument (:changed).
      Place = Struct.new(:own, :way)

      # The chance of the two. A choice draws from a row of its own, which is given by the call, or by the order of any
      # other, and by how many like it came before: so what one caller is answered does not hang on what the others did.
      class Chances
        # `numbers` has the number of each choice of either run, in the order they were made, those of the first run first,
        # and `from` is that of the first. The identities of a choice are counted from its number.
        def initialize(seed, from, numbers = {})
          @seed = seed
          @from = from
          @numbers = numbers
          @likes = Hash.new(0)
        end

        # Of the run beside this one, which is over.
        def beside = Chances.new(@seed, @from, @numbers)

        # Where the numbers of the choice begin, and its identities.
        def row(choice)
          call = Spec.show(choice.of) if choice.kind == :call
          what = call || choice.order
          like = @likes[what]
          @likes[what] += 1
          number = @numbers[[what, like]] ||= @from + @numbers.size
          [call ? Rng.seed_for(@seed, call, like) : choice.order, number * IDS]
        end
      end

      private

      def runs_from(start)
        machine = begun(start)
        world = machine.seen
        begins = machine.now
        first, second = [machine, twin(machine)].map { |one| Side.new(one, rows_of(one), nil) }
        chances = Chances.new(Rng.seed_for(@config.seed, "#{@law.name}#world", @index), (made_by(machine) / IDS) + 1)
        ends = beside(alone(first, chances), second, chances.beside)
        walks = [first, second].map { |side| walked(world, begins, side.rows, stopped: side.stopped) }
        LawRun::Runs.new(walks:, ends:)
      end

      # Makes the first run: its choices that were possible, each with how many steps there were after it.
      def alone(first, chances)
        choices = []
        close = Close.draw(@rng, @law, @index)
        @config.steps.times do
          break if first.rows.size >= LawRun::LONG

          choice = possible = nil
          first.stopped = Testing.stopped do
            choice = choice_on(first, close)
            possible = choice && make(first, chances, choice, @rng)
          end
          break if first.stopped || choice.nil?

          choices << [choice, first.rows.size] if possible
        end
        choices
      end

      def choice_on(side, close = nil) = Spec.on(side.machine) { next_choice(side.machine, close) }

      # Another machine that stands where this one does.
      def twin(machine)
        machine.dup.tap do |twin|
          twin.trail = Trail.begin(fires: machine.trail.fires, outside: machine.trail.outside) if @program.schedule
        end
      end

      # How many identities the machine has made. Only one with a schedule makes any, or draws.
      def made_by(machine) = @program.schedule ? machine.ids : 0

      # Makes the second run beside the choices of the first, and says how many steps the two have wherever the law is
      # asked: at the start, then after each turn.
      def beside(choices, second, chances)
        ends = [[0, 0]]
        done = 0
        turn = lambda do |choice|
          second.stopped = Testing.stopped { make(second, chances, choice, Rng.new(choice.order)) } if choice
          ends << [done, second.rows.size]
        end
        places(choices.size).each_with_index do |place, at|
          place.own.times do
            own = choice_on(second)
            next if own.nil?

            turn.call(own.with(order: @rng.next_u64))
            return ends if second.stopped
          end
          break if at == choices.size

          choice, steps = choices[at]
          other = choice_beside(place.way, second, choice)
          done = steps
          turn.call(other)
          break if second.stopped
        end
        ends
      end

      # `below(EDITS) + 1` times the second run goes its own way; what is left out is not changed as well.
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

      # What the second run does in the place of the choice. A changed call has one argument of another call of the rule,
      # drawn where the second run is.
      def choice_beside(way, second, choice)
        return choice if way.nil?
        return if way == :without || choice.kind != :call

        event = choice.of
        rules = callable(second.machine, [event.rule.name])
        return if event.args.empty? || rules.empty?

        other = Spec.on(second.machine) { random_event(second.machine, rules) }
        at = @rng.below(event.args.size)
        args = event.args.dup
        args[at] = other.args[at]
        choice.with(of: event.with(args:))
      end

      # Makes the choice happen on this side. False when it is not possible there.
      def make(side, chances, choice, rng)
        seed, ids = chances.row(choice)
        machine = side.machine
        possible = Spec.on(machine) do
          machine.chance_from(seed, ids) if @program.schedule
          does(machine, choice, side.rows, rng)
        end
        return possible if made_by(machine) <= ids + IDS

        Spec.stop!("E-RUNTIME", "one call took more than #{IDS} fresh ids, where two runs are compared")
      end
    end
  end
end
