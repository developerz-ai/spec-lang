# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): tests of whom a call reaches. They ask this machine alone.
# The same in every app that uses `http`; change the library, not this file.

require "minitest/autorun"
require "libs/http/calls/client"

module Libs
  module Http
    class ClientTest < Minitest::Test
      def test_only_what_everybody_reaches_is_public
        %w[8.8.8.8 172.15.0.1 172.32.0.1 100.128.0.1 2606:4700::1111].each do |address|
          assert Address.public?(address), address
        end
        %w[
          127.0.0.1 0.0.0.0 10.0.0.7 172.16.0.1 172.31.255.255 169.254.169.254 255.255.255.255 :: ::1 fe80::1%lo fd00::1
          ::ffff:127.0.0.1 ::ffff:8.8.8.8 64:ff9b::7f00:1 2002:7f00:1:: 2001:db8::1 2620:4f:8000::1
        ].each { |address| refute Address.public?(address), address }
      end

      # Why a call of a name that has these addresses is lost.
      def why(port, is_inside, &names)
        request = Client::Request.new(verb: "GET", is_secure: false, host: "a.example", port:, target: "/", headers: [],
                                      body: "", is_inside:)
        assert_raises(Lost) { Client.exchange(request, env: {}, resolve: ->(*) { names.call }) }.message
      end

      # Whoever owns a name says what its addresses are, and may say otherwise each time.
      def test_a_name_leads_nobody_inside
        # It answers nobody, so whoever comes here stays in its line.
        here = TCPServer.new("127.0.0.1", 0)
        port = here.addr[1]
        [%w[127.0.0.1], %w[::1], %w[::ffff:127.0.0.1], %w[8.8.8.8 127.0.0.1]].each do |names|
          assert_equal "inside", why(port, false) { names }, names.inspect
        end
        asked = 0
        # Looked up once, and it goes to what it was told.
        assert_equal "connect", why(port, true) { (asked += 1) == 1 ? %w[::1] : %w[127.0.0.1] }
        assert_equal 1, asked
        assert_equal "address", why(port, false) { [] }
        assert_equal :wait_readable, here.accept_nonblock(exception: false), "nobody came here"
      ensure
        here&.close
      end
    end
  end
end
