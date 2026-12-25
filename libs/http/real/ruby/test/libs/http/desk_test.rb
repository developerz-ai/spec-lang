# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): tests of what a request can cost the others, on the app it
# was built into.
# The same in every app that uses `http`; change the library, not this file.

require "minitest/autorun"
require "tmpdir"
require "app"
require "libs/http/server"

module Libs
  module Http
    class DeskTest < Minitest::Test
      # Somebody who has others beside them.
      Asked = Struct.new(:raises, :made, :code) do
        # Before it raises it says a line.
        def make(held)
          held.instance_variable_get(:@out).perform(:line, ["lost"]) if raises
          self.made = raises ? nil.fetch(1) : true
        end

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
        left = nil
        _, said = capture_io { left = turns.take([raises, other]) }
        assert_empty left.lines
        assert_equal ["E-RUNTIME", nil], [raises.code, raises.made]
        assert_equal [nil, true], [other.code, other.made]
        # Its class and its place, and not its message, which can have a value in it.
        assert_match(/\Aerror: E-RUNTIME: NoMethodError at desk_test\.rb:\d+\n\z/, said)
      end

      # The maker of a call has died when its lock is free. Where nobody can look, it lives.
      def test_a_maker_that_nobody_can_look_at_lives
        Dir.mktmpdir do |dir|
          calls = Cli::Waits::Calls.new(File.join(dir, "store"), {}, nil)
          calls.go_back([[], [], [7]])
          assert_predicate calls, :ready?
          lock = File.join(dir, "store.call.7.lock")
          File.unlink(lock)
          Dir.mkdir(lock)
          refute_predicate calls, :ready?
        end
      end

      Shell = Struct.new(:turns, :sender, :err)

      def test_what_is_raised_on_a_connection_is_a_500_to_its_request
        listener = TCPServer.new("127.0.0.1", 0)
        client = TCPSocket.new("127.0.0.1", listener.local_address.ip_port)
        client.write("GET /a HTTP/1.1\r\nHost: a\r\n\r\nGET /b HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n")
        # It has no routes, so to look for one raises.
        server = Server.new(Shell.new(nil, nil, StringIO.new), nil, nil)
        capture_io { server.send(:connection, listener.accept) }
        assert_equal 2, client.read.scan("HTTP/1.1 500 ").size
        assert server.send(:idle?)
      ensure
        client&.close
        listener&.close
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
