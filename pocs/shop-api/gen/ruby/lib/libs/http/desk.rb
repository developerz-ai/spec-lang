# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): between the requests and the world.
# The same in every app that uses `http`; change the library, not this file.

require_relative "../cli/waits/main"
require_relative "request"

module Libs
  module Http
    # A request on its way to be a call: who asks is looked up in the world that the call meets. Its connection waits in
    # `wait` until the one thread that has the world gives it one.
    class Asking
      # What a stop is answered with: nothing of it was done, and nobody is told more than that.
      STOPPED = Answers.wrong(500, "Stopped")

      attr_accessor :answer
      attr_reader :since

      def initialize(routes, errors, sentences, found, asked, head, query, body)
        @routes = routes
        @errors = errors
        @sentences = sentences
        @route = found.route
        @words = found.words
        @asked = asked
        @key = Request.key(routes.callers, head)
        @query = query
        @body = body
        @since = Wire.now
        @done = Thread::Queue.new
      end

      def reads? = @route.reads?

      def make(held)
        @answer = made(held)
      rescue Refused => e
        @answer = e.answer
      rescue Spec::Failure => e
        @answer = Answers.refused(e, @errors, Cli.sentence(@sentences, e))
      end

      def stopped(code)
        @asked.stop = code
        @answer = STOPPED
      end

      # Its connection hears it.
      def tell(answer = @answer) = @done << answer

      def wait = @done.pop

      private

      def made(held)
        # Who asks comes first: nobody else is told what is wrong with their request.
        by = @route.by && [caller(@route.by)]
        values = Request.arguments(@route, @words, Request.query(@query), Request.body(@body))
        args = by.to_a + values.sort.map(&:last)
        asks = @route.asks
        Answers.gave(@route.result, asks.is_a?(Spec::Rule) ? held.call(asks, args) : asks.call(args))
      end

      def caller(by)
        maybe = Cli::Types.base(by.type).kind == :option
        if @key.nil?
          return Spec::NONE if maybe

          raise Refused, unknown
        end
        caller, key = @key
        found = whose(caller, key)
        raise Refused, unknown if found.equal?(Spec::NONE)

        type = maybe ? Cli::Types.base(by.type).of : by.type
        # An id says nothing of whoever has it, where no label says otherwise; any other value may be one that nobody writes
        # down.
        is_shown = Cli::Types.base(type).kind == :id && !@route.hides_caller
        @asked.by = Answers.json(type, found.value) if is_shown
        maybe ? found : found.value
      end

      def whose(caller, key)
        caller.fn.call([key])
      rescue Spec::Failure
        Spec::NONE
      end

      def unknown
        names = @routes.callers.map { |caller| caller.kind == :bearer ? "Bearer" : "Key in=\"#{caller.kind}\"" }
        Answers.wrong(401, "Unauthorized", {}, { "WWW-Authenticate" => names.join(", ") })
      end
    end

    # A question is answered at once, a call waits for the next turn, and every call of a turn has its answer after the one
    # write. One thread does all of it.
    class Desk
      # How long a call waits for a store that another process has.
      PATIENCE = 10
      # So many calls are written at once.
      TOGETHER = 256
      # The longest pause between two tries of a lock.
      LONGEST = 0.05

      def initialize(turns, sender)
        @turns = turns
        @sender = sender
        @come = Thread::Queue.new
        @waiting = []
      end

      def ask(asking)
        @come << asking
        asking.wait
      end

      # From another thread or a signal: whoever waits for a call looks up.
      def wake = @come << nil

      def empty? = @waiting.empty? && @come.empty?

      # Until a call is there or the time is over.
      def wait(seconds)
        come = @come.pop(timeout: seconds) if empty?
        @waiting << come if come
      end

      # The first turn, before anybody asks: for it the server waits however long another process has the store. nil: the
      # block says that it was told to end meanwhile.
      def first
        until yield
          begin
            return @sender.turn([])
          rescue Cli::Store::Contended
            sleep(rand * LONGEST)
          rescue Cli::Store::Unwritable
            # It is tried again when it listens: whoever asks for no write has an answer.
            return nothing
          end
        end
      end

      # One turn with the calls that wait; what is left.
      def turn
        @waiting << @come.pop until @come.empty?
        asked = @waiting.compact.reject { |asking| looked?(asking) }
        @waiting = []
        together(asked)
      end

      private

      # Something is due first, or another process has the store: then it waits like any other.
      def looked?(asking)
        return false unless asking.reads?

        is_made = @turns.look(asking, stays: true)
        # What it came to in a turn that is not made here.
        asking.answer = nil unless is_made
        asking.tell if is_made
        is_made
      rescue Cli::Store::Contended, Cli::Store::Failure
        false
      end

      def together(asked)
        now, later = asked.partition.with_index { |_, index| index < TOGETHER }
        @waiting = later
        left = @sender.turn(now)
        now.each { |asking| settle(asking) }
        left
      rescue Cli::Store::Contended
        again(now)
      rescue Cli::Store::Full, Cli::Store::Unwritable => e
        raise if now.empty? && e.is_a?(Cli::Store::Full)
        return one_by_one(now) if e.is_a?(Cli::Store::Full) && now.size > 1

        # Nobody asks: it tries again a little later, or when somebody does.
        wait(Cli::Waits::PAUSE) if now.empty?
        now.each { |asking| asking.tell(Answers.unstored(e)) }
        nothing
      end

      # The turn had no room for a call that has no answer: it is among the first of the next.
      def settle(asking) = asking.answer ? asking.tell : @waiting.unshift(asking)

      # Nothing was done. Whoever has waited too long is told.
      def again(asked)
        late, early = asked.partition { |asking| asking.since <= Wire.now - PATIENCE }
        late.each { |asking| asking.tell(Answers.wrong(503, "Contended", {}, Answers::AGAIN)) }
        early.each { |asking| asking.answer = nil }
        @waiting = early + @waiting
        sleep(rand * LONGEST)
        nothing
      end

      # One of them does not fit into the store, and the others do.
      def one_by_one(asked)
        asked.each do |asking|
          # What it came to in the turn that was not written.
          asking.answer = nil
          @sender.turn([asking])
          settle(asking)
        rescue Cli::Store::Contended
          @waiting << asking
        rescue Cli::Store::Full, Cli::Store::Unwritable => e
          asking.tell(Answers.unstored(e))
        end
        nothing
      end

      def nothing = Cli::Waits::Left.new(more: true, next: nil, lines: [], fell: 0, since: nil)
    end
  end
end
