# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): a turn of an app in which something waits.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "../output"
require_relative "form"

module Libs
  module Cli
    module Waits
      # A call that the user of a shell makes: its lines, which are the answer to it, once a turn got to it, and the name of
      # its refusal. Whatever else a turn is given has `make(held)`, and `stopped(code)` when a stop undoes it alone.
      Call = Struct.new(:rule, :args, :answer, :refused) do
        def make(held)
          self.refused = nil
          held.call(rule, args)
        rescue Spec::Failure => e
          self.refused = e.name
        ensure
          self.answer = held.said
        end
      end

      # What a turn leaves. `more`: something is ready or due that it had no room for; `next`: when the next thing falls
      # due, or nil; `lines`: those that nobody has sent yet; `fell` and `since`: how many things fell due in it, and when
      # the first of them was.
      Left = Data.define(:more, :next, :lines, :fell, :since)

      # The world of an app without a store lives as long as the process.
      class Memory
        def initialize(form) = @kept = form.initial

        def transact(_writes, last: nil)
          @kept = (yield @kept) || @kept
          last&.call(nil, nil)
        end

        def mark = nil
      end

      # The machine of a turn, on what was kept.
      class Held
        attr_accessor :lines
        attr_reader :machine, :live, :now

        # `waits`: whether something in the app does.
        def initialize(program, waits, kept, clock)
          @machine = (waits ? Spec::AppWorld : Spec::Machine).new(program)
          @machine.world = kept.world
          @live = @machine if waits
          @live.calls = kept.calls if @live
          @machine.serve("cli.out", @out = Output.new)
          @lines = kept.lines
          @now = clock
          return if @live.nil?

          Spec.on(@live) { @live.start(clock) } if kept.begins
          # Never less than the world has seen.
          @now = [clock, @live.now].max
        end

        def kept = Kept.new(world: @machine.world, calls: @live ? @live.calls : [], lines: @lines, begins: false)

        # What was said since the last look is kept until somebody has sent it.
        def keep_lines = @lines += @out.take

        # One commit, or nothing at all and the refusal.
        def call(rule, args) = @live ? @live.outside(rule, args) : rule.call(args)

        # The lines since the last look, which nobody but the caller is to have.
        def said = @out.take

        # Makes the call, then what the block does behind it. One that is told of a stop is undone by it, and nothing else
        # is; whatever is raised is a stop.
        def attempt(call)
          lines, calls = @lines, @live&.calls
          @machine.atomic do
            call.make(self)
            keep_lines
            yield
          end
        rescue StandardError, NoMemoryError, SystemStackError => e
          raise unless call.respond_to?(:stopped)

          @lines = lines
          @live.calls = calls if @live
          call.stopped(Waits.stop_of(e))
        end

        def left(fell = 0, since = nil)
          Left.new(more: @live&.busy?(@now) || false, next: @live&.falls_at, lines: @lines, fell:, since:)
        end
      end

      # One hold of the store's lock, some commits, one write. Killed before the write, nothing of it happened. The calls to
      # the outside that it came to go out when it has let go.
      class Turns
        # How much one turn does: whoever waits for the lock has it soon.
        MOST = 10_000

        attr_reader :calls

        def initialize(program, form, store, clock, calls)
          @program = program
          @form = form
          @store = store
          @clock = clock
          @calls = calls
        end

        # Takes out so many lines that were said, then does what is due, then what the replies make ready, then each of the
        # calls with what that makes ready. The block runs before the lock is let go, and is told what is left. What it takes
        # of the calls to the outside is made by `calls.go_out`.
        def take(calls, said = 0, &)
          hold(true, lambda { |held|
            held.lines = held.lines.drop(said)
            perform(held, calls)
          }, &)
        end

        # From here on a turn waits so many seconds for others that use the store.
        def wait_for(seconds) = @store.lock_timeout = seconds

        # Takes out so many lines, for they were sent, and does nothing else.
        def sent(count, &)
          hold(true, lambda { |held|
            held.lines = held.lines.drop(count)
            held.left
          }, &)
        end

        # A call that only reads; whether it was made. It was not when something is due, ready or not sent, which goes first;
        # or when it has said a line that is not its answer, for that is kept by the write of a turn. Whoever `stays` sends
        # in its own time what is not sent, and answers meanwhile.
        def look(call, stays: false)
          hold(false, lambda { |held|
            said = held.lines.size
            next if said.positive? && !stays
            next if held.live && (held.live.busy?(held.now) || @calls.idle?(held.live.calls))

            held.live&.reach(held.now)
            held.attempt(call) {}
            held.lines.size == said
          })
        end

        # Whether another process wrote the store since the last turn.
        def changed? = @store.mark != @mark

        private

        def hold(writes, body)
          given = nil
          before = @calls.before
          last = lambda { |*|
            @mark = @store.mark
            yield given if block_given?
          }
          @store.transact(writes, last:) do |kept|
            held = Held.new(@program, @form.waits?, kept, @clock.now)
            given = Spec.on(held.machine) { body.call(held) }
            held.kept if writes && @form.news?(kept, held.kept)
          end
          before = nil
          given
        ensure
          @calls.go_back(before) if before
        end

        def perform(held, calls)
          since = held.live&.falls_at
          room, fell = go_on(held, MOST)
          if held.live && room.positive?
            held.live.reach(held.now)
            @calls.arrive(held.live)
            room, more = go_on(held, room)
            fell += more
          end
          calls.each do |call|
            break unless room.positive?

            room -= 1
            held.attempt(call) do
              room, more = go_on(held, room)
              fell += more
            end
          end
          @calls.take(held.live) if held.live
          held.left(fell, since)
        end

        # Does what is ready and what is due while there is room; how much room is left, and how many things fell due.
        def go_on(held, room)
          fell = 0
          while room.positive? && (did = held.live&.move(held.now))
            room -= 1
            fell += 1 if did == :fell
          end
          held.keep_lines
          [room, fell]
        end
      end
    end
  end
end
