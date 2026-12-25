# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): an app in which something waits.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "../log"
require_relative "../store/file_store"
require_relative "calls"
require_relative "clock"
require_relative "sender"
require_relative "turn"

module Libs
  module Cli
    # A command does what is due, its rule and what is ready, and ends when the calls to the outside that it makes are
    # answered; `serve` stays and does what falls due.
    module Waits
      SERVE = "serve"
      SECOND = 1_000_000_000
      # How long it waits for the calls that are out when it was told to end.
      LAST = 5 * SECOND
      # The pause of whoever stays between two tries of a store that cannot be written, in seconds: a disk may have room
      # again.
      PAUSE = 1

      # The code of what ended the evaluation of a program. A bug of a runtime is said; a stack that is full is a recursion
      # that does not end.
      def self.stop_of(error)
        return error.code if error.is_a?(Spec::Stop) || error.is_a?(Spec::Blocked)

        log("error: #{bug_of(error)}") unless error.is_a?(SystemStackError)
        "E-RUNTIME"
      end

      # For whoever runs an app that stays, on standard error, in one write, so that no line stands in another. What nobody
      # takes is dropped: what was done is done.
      def self.log(text, err = $stderr)
        err.write("#{text}\n")
        err.flush
        nil
      rescue SystemCallError, IOError
        nil
      end

      # By its class and its place, for a message can have a value in it: an address, a header, a body.
      def self.bug_of(error)
        at = error.backtrace_locations&.first
        "E-RUNTIME: #{error.class}#{" at #{File.basename(at.path)}:#{at.lineno}" if at}"
      end

      # `waits` says whether something in the app does, `falls` whether something can fall due, `tasks` the hash of each
      # task's body by its name; `asks` the type of what each operation gives that they ask of the outside, `sites` and
      # `errors` what a journal is read by. One of the `libraries` makes those calls. `own`: for each command that a library
      # brings its usage and what does it, given the shell and the arguments.
      def self.run(
        program, app, argv, waits:, falls:, tasks:, asks:, sites:, errors:, out:, err:, env:, libraries:, own: nil,
        patience: Store::Lock::TIMEOUT, **
      )
        path = Cli.store_path(app, env)
        form = Form.new(program, app, tasks, waits:, asks: asks.any?, sites:, errors:)
        store = path ? Store::FileStore.new(path, form, lock_timeout: patience) : Memory.new(form)
        bell = Bell.new
        make = ->(name, *asked) { libraries.find { |one| one.respond_to?(:serves?) && one.serves?(name) }.call(name, *asked) }
        calls = Calls.new(path, asks, make) { bell.ring }
        turns = Turns.new(program, form, store, clock = Clock.new(Cli.told(app, "CLOCK", env)), calls)
        shell = Shell.new(turns, Sender.new(path, turns, out), clock, bell, err)
        own ||= falls ? { SERVE => [SERVE, ->(it, args) { it.serve(args) }] } : {}
        table = Table.new(program, app, own: own.values.map(&:first))
        Cli.answer(table, argv, out:, err:, own: own.keys) do |asked, args|
          err.write(CallLog.none(app, env))
          asked.is_a?(String) ? own.fetch(asked).last.call(shell, args) : shell.call(asked)
        end
      end

      # What a user of the shell sees of the turns.
      class Shell
        attr_reader :turns, :sender, :clock, :bell, :err

        def initialize(turns, sender, clock, bell, err)
          @turns = turns
          @sender = sender
          @clock = clock
          @bell = bell
          @err = err
        end

        # Turns until the call has its answer, nothing is ready and none of its calls to the outside is out.
        def call(invocation)
          reporting do
            call = Call.new(invocation.command.rule, invocation.args)
            @turns.look(call) if call.rule.writes.empty?
            call.answer ? @sender.say(call.answer) : finish(call)
            call.refused ? refuse(call.refused, REFUSED) : OK
          end
        end

        # Turns whenever something is due, a reply came or another process wrote, until a signal ends it between two of them.
        def serve(args)
          raise UsageError, "unexpected argument \"#{args.first}\"" if args.any?

          reporting do
            # Listens first: whoever sees that it has its place may ask it to stop.
            signals = Signals.new(@bell)
            @sender.stay { signals.came? }
            late = Late.new(@err)
            until over?(signals)
              @turns.calls.close if signals.came?
              left = begin
                @sender.turn([])
              rescue Store::Contended
                next
              rescue Store::Unwritable
                sleep(PAUSE)
                next
              end
              late.say(left)
              @turns.calls.go_out
              next sleep(PAUSE) if @sender.send_all(left.lines).any?
              next if left.more

              rest(left.next, signals) { over?(signals) || @turns.changed? || (signals.came? && !@turns.calls.closed?) }
            end
            @sender.finish
            OK
          end
        end

        # What a store or a program says that ends the process, as a message and an exit code.
        def reporting
          # A reader of our output that has gone away is said: lines are kept that were not sent.
          Signal.trap("PIPE", "IGNORE")
          yield
        rescue Store::Contended
          refuse("Contended", REFUSED)
        rescue Store::Failure => e
          refuse(e.message, STORE)
        rescue Errno::EPIPE
          refuse("standard output is closed", REFUSED)
        rescue Spec::Stop, Spec::Blocked => e
          refuse(e.message, REFUSED)
        rescue StandardError, NoMemoryError, SystemStackError => e
          refuse(Waits.bug_of(e), REFUSED)
        end

        def refuse(message, code) = Cli.say(@err, "error: #{message}\n", code)

        # How long until the next thing is due, one second at most: then the clock and the file are looked at.
        def wait(due) = [due ? due - @clock.now : SECOND, SECOND].min

        private

        # Told to end, it waits a while for the calls that are out.
        def over?(signals) = signals.came? && (!@turns.calls.out? || !signals.left.positive?)

        def finish(call)
          late = Late.new(@err)
          is_answered = false
          loop do
            left = @sender.turn(call.answer ? [] : [call])
            late.say(left)
            if call.answer && !is_answered
              is_answered = true
              @sender.say(call.answer)
            end
            @turns.calls.go_out
            @sender.send_all(left.lines)
            next if left.more || call.answer.nil?
            break unless @turns.calls.out?

            rest(left.next)
          end
        end

        # Until the next thing is due, a reply is there or the block says so; a look at the clock and the file each second.
        def rest(due, signals = nil)
          until @turns.calls.ready? || (block_given? && yield)
            left = [wait(due), signals&.left].compact.min
            break unless left.positive?

            @bell.wait(left)
          end
        end
      end

      # What a process waits for between two turns: whoever is told something rings, on any thread and in a trap.
      class Bell
        def initialize = (@reader, @writer = IO.pipe)

        # Whoever waits for more than the bell is told too.
        def also(&block) = @also = block

        def ring
          @writer.write_nonblock("!", exception: false)
          @also&.call
        end

        # So many nanoseconds, none of the milliseconds cut off, or until it rings; each ring is heard once.
        def wait(time)
          @reader.read_nonblock(4096, exception: false) if @reader.wait_readable(time.ceildiv(Clock::MS) / 1000.0)
        end
      end

      # SIGINT and SIGTERM from here on.
      class Signals
        def initialize(bell)
          %w[INT TERM].each do |name|
            Signal.trap(name) do
              @came ||= Process.clock_gettime(Process::CLOCK_MONOTONIC, :nanosecond)
              bell.ring
            end
          end
        end

        def came? = @came ? true : false

        # The nanoseconds that are left since the first came, nil before.
        def left = @came && (LAST - (Process.clock_gettime(Process::CLOCK_MONOTONIC, :nanosecond) - @came))
      end

      # Says on standard error that what was due did not fit into one turn, and when all of it was done.
      class Late
        def initialize(err)
          @err = err
          @fell = 0
          @is_behind = false
        end

        def say(left)
          @fell += left.fell
          if left.more && !@is_behind && left.since && left.fell.positive?
            @is_behind = true
            Waits.log("catching up: due since #{Clock.moment(left.since)}", @err)
          end
          return if left.more

          Waits.log("caught up: #{@fell} done", @err) if @is_behind
          @fell = 0
          @is_behind = false
        end
      end
    end
  end
end
