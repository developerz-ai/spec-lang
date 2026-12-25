# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the calls to the outside that this process makes.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "../store/errors"
require_relative "../store/lock"

module Libs
  module Cli
    module Waits
      # Each is made on a thread of its own, when the turn that wrote it has let go, and is answered in a later one.
      # libs/cli/real/README.md says it for every language.
      class Calls
        # How many calls of one process are out at a time.
        MOST = 32

        # A call that is out, and its reply when it is there.
        Flight = Struct.new(:task, :number, :step, :reply) do
          def of?(call) = call.of?(task, number) && call.step == step

          def here? = !reply.nil?
        end

        # `path` is where the store is, `asks` the type of what each operation gives, by its name; `make` makes one, given
        # its name, the key, the arguments and that type: `Ok` with the value, or nil when it was lost. The block is told of
        # each reply, on the thread that made the call.
        def initialize(path, asks, make, &told)
          @path = path
          @asks = asks
          @make = make
          @told = told
          @out = []
          @taken = []
          @others = []
          @is_closed = false
        end

        # Whether a call of this process has no reply yet, or one that no turn has seen.
        def out? = @out.any? || @taken.any?

        # Whether a turn has something to do: a reply is there, or the maker of a call has died. Where nobody can look, it
        # lives.
        def ready?
          @out.any?(&:here?) || (room? && @others.any? { |number| !lives?(number) })
        rescue Store::Unwritable
          false
        end

        # Makes no new call from here on.
        def close = @is_closed = true

        def closed? = @is_closed

        # What a turn may change of them, and back to it when that is not written: what it took and heard is there for the next.
        def before = [@out, @taken, @others]

        def go_back(before) = (@out, @taken, @others = before)

        # Gives the replies that are there to the runs that wait for them.
        def arrive(live)
          @out.select(&:here?).each do |flight|
            # It is gone when another process has done what the run needed no reply for.
            call = live.calls.find { |one| one.by == @own && flight.of?(one) } or next
            live.arrive(call, checked(call, flight.reply))
          end
        end

        # Whether a call is out that nobody makes.
        def idle?(calls) = calls.any? { |call| call.by.nil? || (call.by != @own && !lives?(call.by)) }

        # Takes what nobody makes, as far as there is room: this process makes it when the turn is written.
        def take(live)
          # A run that has taken a reply waits for it no more. One that the turn had no room for hears it in the next.
          @out = @out.select { |flight| live.calls.any? { |call| call.by == @own && flight.of?(call) } }
          living = Hash.new { |known, number| known[number] = lives?(number) }
          # A process that had this one's number before it is dead.
          free = live.calls.select do |call|
            @own && call.by == @own ? @out.none? { |flight| flight.of?(call) } : !living[call.by]
          end
          @others = living.filter_map { |number, lives| number if lives }
          return if @is_closed || free.empty?

          @own ||= new_number
          mine = free.first([MOST - @out.size, 0].max).to_h { |call| [call, call.with(by: @own)] }.compare_by_identity
          live.calls = live.calls.map { |call| mine.fetch(call, call) }
          @taken = mine.values.map { |call| [call, Spec::AppWorld::Key.new("#{call.task}/#{live.said(call)}/#{call.step.join(".")}", live.store)] }
        end

        # Makes what the last turn took. Whoever calls this has let go of the lock.
        def go_out
          @out += @taken.map do |call, key|
            flight = Flight.new(call.task, call.number, call.step)
            Thread.new do
              flight.reply = made(call, key) || :lost
              @told.call
            end
            flight
          end
          @taken = []
        end

        private

        def room? = !@is_closed && @out.size < MOST

        # One that raises says why, and gave no reply.
        def made(call, key)
          @make.call(call.name, key, call.args, @asks.fetch(call.name))
        rescue StandardError, NoMemoryError, SystemStackError => e
          Waits.log("error: #{call.name}: #{Waits.bug_of(e)}")
        end

        def checked(call, reply)
          return reply if reply == :lost || @asks.fetch(call.name).conforms?(reply.value)

          Spec.stop!("E-CLAIM", "`#{call.name}` gave a value that is not of its type")
        end

        # Whether the process with this number lives.
        def lives?(number)
          return false if number.nil?

          lock(number).close
          false
        rescue Store::Lock::Busy
          true
        end

        # The lowest number that nobody has, for as long as the process lives.
        def new_number
          number = 1
          begin
            @lock = lock(number)
          rescue Store::Lock::Busy
            number += 1
            retry
          end
          number
        end

        def lock(number)
          Store::Lock.take("#{@path}.call.#{number}.lock", exclusive: true, timeout: 0)
        rescue Store::Lock::Unavailable
          raise Store::Unwritable, @path
        end
      end
    end
  end
end
