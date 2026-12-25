# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): who sends the lines of what waits.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "../store/errors"
require_relative "../store/lock"

module Libs
  module Cli
    module Waits
      # The lines are in the store until they were sent, and one process sends at a time: none is lost, and one comes twice
      # only when its sender is killed between the two.
      class Sender
        # How many seconds it tries for the place before it looks whether it is told to end.
        TRY = 0.2

        attr_reader :out

        # `path` is where the store is, nil without one.
        def initialize(path, turns, out)
          @path = path
          @turns = turns
          @out = out
          @stays = false
          # So many of the kept lines, the first, were sent and are there still, for the store took no write.
          @said = 0
        end

        # Takes the place, `<path>.out.lock`, for as long as the process lives. Whoever is told to end, as the block says,
        # while it waits for the place goes without it.
        def stay
          @stays = true
          tries = (Store::Lock::TIMEOUT / TRY).ceil
          until @path.nil? || @place || yield
            begin
              @place = place(TRY)
            rescue Store::Lock::Busy
              raise Store::Contended if (tries -= 1).zero?
            end
          end
        rescue Store::Lock::Unavailable
          raise Store::Unwritable, @path
        end

        # A turn of the app, which takes out what was said and is there still; it is the sender after it when there is
        # something to send and nobody else is.
        def turn(calls)
          left = @turns.take(calls, @said) do |left|
            next if @path.nil? || @place || left.lines.empty?

            @place = begin
              place(0)
            rescue Store::Lock::Busy, Store::Lock::Unavailable
              nil
            end
          end
          @said = 0
          left
        end

        # Whoever stayed and was told to end takes out what was said and is there still. For that it waits as long as a
        # command does; after it, or where the store takes no write, the next one says it again.
        def finish
          return if @said.zero?

          @turns.wait_for(Store::Lock::TIMEOUT)
          @turns.sent(@said)
          @said = 0
        rescue Store::Contended, Store::Unwritable
          nil
        end

        # Sends what the last turn left, and what others left meanwhile, unless another process does. Whoever stays is given
        # what the store did not let go of, and comes with it again.
        def send_all(lines)
          return [] if @path && @place.nil?

          until lines.empty?
            say(lines.drop(@said))
            @said = lines.size
            lines = sent(@said)
            @said = 0
          end
          lines
        rescue Store::Unwritable, Store::Contended
          raise unless @stays

          lines
        end

        # In one write, and through before anything else happens.
        def say(lines)
          @out.write(lines.map { |line| "#{line}\n" }.join)
          @out.flush
        end

        private

        def place(timeout) = Store::Lock.take("#{@path}.out.lock", exclusive: true, timeout:)

        # Takes the lines out that were sent; those that are left.
        def sent(count)
          @turns.sent(count) { |left|
            # Under the store's lock: whoever leaves a line after this finds the place free.
            leave if left.lines.empty? && !@stays
          }.lines
        rescue Store::Contended
          # They were sent, so they have to go, however long others are at the store. Whoever stays has more to do meanwhile.
          raise if @stays

          retry
        end

        def leave
          @place&.close
          @place = nil
        end
      end
    end
  end
end
