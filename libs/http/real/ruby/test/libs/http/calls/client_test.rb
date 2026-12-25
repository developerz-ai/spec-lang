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

      def test_a_reply_in_chunks_of_one_byte_leaves_others_their_turn
        most = Reply::MOST_BODY
        here = TCPServer.new("127.0.0.1", 0)
        port = here.addr[1]
        says = Thread.new do
          socket = here.accept
          # One that ends with something unread takes back what it said.
          socket.readpartial(1000)
          socket.write("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n", "1\r\na\r\n" * most, "0\r\n\r\n")
          socket.close
        end
        # Seconds of a processor between two turns of somebody else, for the time of a clock is also that of other programs.
        longest = 0
        others = Thread.new do
          loop do
            before = Process.clock_gettime(Process::CLOCK_PROCESS_CPUTIME_ID)
            Thread.pass
            longest = [longest, Process.clock_gettime(Process::CLOCK_PROCESS_CPUTIME_ID) - before].max
          end
        end
        request = Client::Request.new(verb: "GET", is_secure: false, host: "127.0.0.1", port:, target: "/", headers: [],
                                      body: "", is_inside: true)
        assert_equal most, Client.exchange(request, env: {}).last.bytesize
        # A thread that nobody asks has the processor for a tenth of a second.
        assert_operator longest, :<, 0.05
      ensure
        [says, others].compact.each(&:kill)
        here&.close
      end

      # A certificate for these names, which nobody has signed.
      def certificate(names)
        made = OpenSSL::X509::Certificate.new
        made.subject = OpenSSL::X509::Name.new([%w[CN a.example]])
        made.extensions = [OpenSSL::X509::ExtensionFactory.new.create_extension("subjectAltName", names)] if names
        made
      end

      def test_the_time_is_over_also_where_every_byte_is_there
        mine, other = UNIXSocket.pair
        chunks = "1\r\na\r\n" * (2 * Reply::CHUNKS_AT_ONCE)
        other.write("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n#{chunks}0\r\n\r\n")
        lost = assert_raises(Lost) { Reply.new(mine, Client.now, is_secure: false).reply }
        assert_equal "time", lost.message
      ensure
        [mine, other].each { |socket| socket&.close }
      end

      def test_a_certificate_is_of_the_names_in_it_and_of_no_other
        {
          "DNS:a.example" => %w[a.example A.Example], "DNS:*.b.example" => %w[a.b.example], "IP:127.0.0.1" => %w[127.0.0.1],
          "IP:::1" => %w[::1], "DNS:x.example,DNS:a.example" => %w[a.example]
        }.each { |names, hosts| hosts.each { |host| assert Client.send(:of?, certificate(names), host), "#{names} #{host}" } }
        {
          nil => %w[a.example 127.0.0.1], "DNS:127.0.0.1" => %w[127.0.0.1], "DNS:*.example" => %w[a.example b.a.example],
          "DNS:a*.b.example" => %w[ab.b.example], "DNS:*.b.example" => %w[b.example a.a.b.example .b.example],
          "IP:127.0.0.1" => %w[127.0.0.2 a.example], "DNS:*" => %w[localhost], "DNS:*.localhost" => %w[a.localhost]
        }.each { |names, hosts| hosts.each { |host| refute Client.send(:of?, certificate(names), host), "#{names} #{host}" } }
      end
    end
  end
end
