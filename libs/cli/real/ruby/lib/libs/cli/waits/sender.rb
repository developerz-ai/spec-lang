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
        attr_reader :out

        # `path` is where the store is, nil without one.
        def initialize(path, turns, out)
          @path = path
          @turns = turns
          @out = out
          @stays = false
        end

        # Takes the place, `<path>.out.lock`, for as long as the process lives.
        def stay
          @stays = true
          @place = @path && place(Store::Lock::TIMEOUT)
        rescue Store::Lock::Busy
          raise Store::Contended
        rescue Store::Lock::Unavailable
          raise Store::Unwritable, @path
        end

        # A turn of the app; it is the sender after it when there is something to send and nobody else is.
        def turn(calls)
          @turns.take(calls) do |left|
            next if @path.nil? || @place || left.lines.empty?

            @place = begin
              place(0)
            rescue Store::Lock::Busy, Store::Lock::Unavailable
              nil
            end
          end
        end

        # Sends what the last turn left, and what others left meanwhile, unless another process does.
        def send_all(lines)
          return if @path && @place.nil?

          until lines.empty?
            say(lines)
            lines = sent(lines.size)
          end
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
          # They were sent, so they have to go, however long others are at the store.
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
