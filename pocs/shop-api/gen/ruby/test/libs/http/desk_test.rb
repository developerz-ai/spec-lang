# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): tests of what a request can cost the others, on the app it
# was built into.
# The same in every app that uses `http`; change the library, not this file.

require "minitest/autorun"
require "app"
require "libs/http/desk"

module Libs
  module Http
    class DeskTest < Minitest::Test
      # Somebody who has others beside them.
      Asked = Struct.new(:raises, :made, :code) do
        def make(_held) = self.made = raises ? nil.fetch(1) : true

        def stopped(code) = self.code = code
      end

      def turns
        form = Cli::Waits::Form.new(PROGRAM, App::MANIFEST, App::WAITS[:tasks],
                                    **App::WAITS.slice(:waits, :sites, :errors), asks: App::WAITS[:asks].any?)
        calls = Cli::Waits::Calls.new(nil, App::WAITS[:asks], nil)
        Cli::Waits::Turns.new(PROGRAM, form, Cli::Waits::Memory.new(form), Cli::Waits::Clock.new(nil), calls)
      end

      def test_what_is_raised_costs_the_request_that_it_came_of
        raises, other = Asked.new(true), Asked.new(false)
        _, said = capture_io { turns.take([raises, other]) }
        assert_equal ["E-RUNTIME", nil], [raises.code, raises.made]
        assert_equal [nil, true], [other.code, other.made]
        # Its class and its place, and not its message, which can have a value in it.
        assert_match(/\Aerror: E-RUNTIME: NoMethodError at desk_test\.rb:\d+\n\z/, said)
      end

      def test_a_bug_of_a_runtime_is_said_without_its_message
        # What Ruby itself says of this one has the text in it.
        error = assert_raises(ArgumentError) { Integer("SECRET-1-", 10) }
        assert_includes error.message, "SECRET-1-"
        assert_match(/\AE-RUNTIME: ArgumentError at \S+:\d+\z/, Cli::Waits.bug_of(error))
      end

      # Far more than a head has room for, so that a second look at all before it for each of them takes minutes.
      def test_a_name_of_a_query_costs_the_same_behind_many
        names = Array.new(50_000) { |i| "n#{i}" }
        began = Process.clock_gettime(Process::CLOCK_MONOTONIC)
        assert_equal names.size, Request.query(names.join("&")).size
        assert_equal names.size, Request.query("n&" * names.size).fetch("n").size
        assert_operator Process.clock_gettime(Process::CLOCK_MONOTONIC) - began, :<, 10
      end
    end
  end
end
