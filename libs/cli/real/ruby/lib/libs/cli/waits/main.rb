# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): an app in which something waits.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "../store/file_store"
require_relative "clock"
require_relative "sender"
require_relative "turn"

module Libs
  module Cli
    # A command does what is due, its rule and what is ready, and ends; `serve` stays and does what falls due.
    module Waits
      SERVE = "serve"
      SECOND = 1_000_000_000

      # `falls` says whether something can fall due, `tasks` the hash of each task's body by its name. `own`: for each
      # command that a library brings its usage and what does it, given the shell and the arguments.
      def self.run(program, app, argv, falls:, tasks:, out:, err:, env:, own: nil, patience: Store::Lock::TIMEOUT, **)
        path = Cli.store_path(app, env)
        form = Form.new(program, app, tasks)
        store = path ? Store::FileStore.new(path, form, lock_timeout: patience) : Memory.new(form)
        turns = Turns.new(program, form, store, clock = Clock.new(Cli.told(app, "CLOCK", env)))
        shell = Shell.new(turns, Sender.new(path, turns, out), clock, err)
        own ||= falls ? { SERVE => [SERVE, ->(it, args) { it.serve(args) }] } : {}
        table = Table.new(program, app, own: own.values.map(&:first))
        Cli.answer(table, argv, out:, err:, own: own.keys) do |asked, args|
          asked.is_a?(String) ? own.fetch(asked).last.call(shell, args) : shell.call(asked)
        end
      end

      # What a user of the shell sees of the turns.
      class Shell
        attr_reader :turns, :sender, :clock, :err

        def initialize(turns, sender, clock, err)
          @turns = turns
          @sender = sender
          @clock = clock
          @err = err
        end

        # Turns until the call has its answer and nothing is ready.
        def call(invocation)
          reporting do
            call = Call.new(invocation.command.rule, invocation.args)
            @turns.look(call) if call.rule.writes.empty?
            call.answer ? @sender.say(call.answer) : finish(call)
            call.refused ? refuse(call.refused, REFUSED) : OK
          end
        end

        # Turns whenever something is due or another process wrote, until a signal ends it between two of them.
        def serve(args)
          raise UsageError, "unexpected argument \"#{args.first}\"" if args.any?

          reporting do
            @sender.stay
            signals = Signals.new
            late = Late.new(@err)
            until signals.came?
              left = begin
                @sender.turn([])
              rescue Store::Contended
                next
              end
              late.say(left)
              @sender.send_all(left.lines)
              rest(signals, left.next) unless left.more
            end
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
        end

        def refuse(message, code) = Cli.say(@err, "error: #{message}\n", code)

        # How long until the next thing is due, one second at most: then the clock and the file are looked at.
        def wait(due) = [due ? due - @clock.now : SECOND, SECOND].min

        private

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
            @sender.send_all(left.lines)
            break unless left.more || call.answer.nil?
          end
        end

        # Until the next thing is due, one second at most; then a look at the clock and the file again.
        def rest(signals, due)
          until signals.came? || @turns.changed?
            left = wait(due)
            break unless left.positive?

            signals.sleep(left)
          end
        end
      end

      # SIGINT and SIGTERM from here on, as something to wait for.
      class Signals
        def initialize
          @reader, @writer = IO.pipe
          %w[INT TERM].each do |name|
            Signal.trap(name) do
              @came = true
              @writer.write_nonblock("!", exception: false)
            end
          end
        end

        def came? = @came ? true : false

        # So many nanoseconds, none of the milliseconds cut off, or until one comes.
        def sleep(time) = @reader.wait_readable(time.ceildiv(Clock::MS) / 1000.0)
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
            tell("catching up: due since #{Clock.moment(left.since)}")
          end
          return if left.more

          tell("caught up: #{@fell} done") if @is_behind
          @fell = 0
          @is_behind = false
        end

        private

        def tell(line)
          @err.write("#{line}\n")
          @err.flush
        end
      end
    end
  end
end
