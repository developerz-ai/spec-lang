# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): tests of what reads the wire.
# The same in every app that uses `http`; change the library, not this file.

require "minitest/autorun"
require "libs/http/request"
require "libs/http/wire"

module Libs
  module Http
    class WireTest < Minitest::Test
      def read(text) = Wire.head(text.b)

      def whole(text)
        head, at = read(text)
        assert_equal text.bytesize, at
        head
      end

      def refused(status, text)
        assert_equal(status, assert_raises(Wire::Bad, text.inspect) { yield text }.status, text.inspect)
      end

      def test_a_request_is_read_as_it_is_written
        head = whole("GET /a?b=c HTTP/1.1\r\nHost: a.example:80\r\nX-Key:  k 1 \r\nX-KEY: k2\r\n\r\n")
        assert_equal ["GET", "/a?b=c", 0, true], [head.method, head.target, head.length, head.goes_on]
        assert_equal "k 1, k2", head["x-key"]
        assert_nil head["x"]
        refute whole("GET / HTTP/1.0\r\n\r\n").goes_on
        refute whole("GET / HTTP/1.1\r\nHost: a\r\nConnection: x, Close\r\n\r\n").goes_on
        assert_equal "/?x=1", whole("GET http://a.example?x=1 HTTP/1.1\r\nHost: a\r\n\r\n").target
        assert_equal :chunked, whole("\r\nPOST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: Chunked\r\n\r\n").length
      end

      def test_a_request_that_could_be_two_is_none
        with = ->(rest) { "POST / HTTP/1.1\r\nHost: a\r\n#{rest}\r\n\r\n" }
        [
          "Content-Length: 1\r\nTransfer-Encoding: chunked", "Content-Length: 1\r\nContent-Length: 2",
          "Content-Length: 1\r\nContent-Length: 1", "Content-Length: 1, 1", "Content-Length: +1", "Content-Length: 0x1",
          "Content-Length:", "Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked", "Transfer-Encoding: gzip, chunked",
          "Transfer-Encoding: chunked, identity", "Transfer-Encoding : chunked", "X: a\r\n b", "X: a\nY: b", "X: a\rY: b",
          "X: a\0b", ": a", "no colon", "Host: b"
        ].each { |rest| refused(400, with.call(rest)) { |text| read(text) } }
        ["GET / HTTP/1.1\r\n\r\n", "GET  / HTTP/1.1\r\nHost: a\r\n\r\n", "GET a HTTP/1.1\r\nHost: a\r\n\r\n"].each do |bad|
          refused(400, bad) { |text| read(text) }
        end
        refused(413, with.call("Content-Length: 99999999999999999999999999")) { |text| read(text) }
        refused(505, "GET / HTTP/2.0\r\nHost: a\r\n\r\n") { |text| read(text) }
        refused(501, "BREW / HTTP/1.1\r\nHost: a\r\n\r\n") { |text| read(text) }
        refused(431, "GET /#{"a" * 20_000} HTTP/1.1\r\n") { |text| read(text) }
        refused(431, with.call((["A: b"] * 100).join("\r\n"))) { |text| read(text) }
      end

      def test_chunks_are_put_together_wherever_they_are_cut
        bytes = "3\r\nabc\r\n00A\r\n0123456789\r\n0\r\n\r\nGET".b
        bytes.bytesize.times do |cut|
          chunks = Wire::Chunks.new
          left = bytes.byteslice(0, cut)
          is_last = chunks.take(left)
          is_last ||= chunks.take(left << bytes.byteslice(cut..))
          assert is_last && chunks.body == "abc0123456789", "cut at #{cut}"
        end
        { "3;a=b\r\nabc\r\n" => 400, "3\nabc" => 400, "3\r\nabcd\r\n" => 400, "\r\n" => 400, "-1\r\n" => 400,
          "000000000000003\r\n" => 400, "0\r\nX: y\r\n\r\n" => 400, "FFFFFFFF\r\n" => 413 }.each do |bad, status|
          refused(status, bad) { |text| Wire::Chunks.new.take(text.b) }
        end
      end

      SEEDS = [
        "POST /orders?x=%41 HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\n\r\nhello",
        "GET / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\nCookie: s=1\r\n\r\n5\r\nhello\r\n0\r\n\r\n"
      ].map(&:b).freeze
      PARTS = ["\r\n", "\n", "\r", " ", ":", "\0", "\xff", "0", "Content-Length: 5\r\n", "chunked", "\t", "HTTP/1.1"].map(&:b).freeze

      # Whatever comes, the reader ends, reads no further than there is, and says the same of a request however it is cut.
      def test_no_bytes_confuse_the_reader
        random = Random.new(1)
        20_000.times do |round|
          bytes = SEEDS[round % 2].dup
          random.rand(1..3).times { bytes.bytesplice(random.rand(bytes.bytesize), random.rand(8), PARTS.sample(random:)) }
          head, at = begin
            Wire.head(bytes)
          rescue Wire::Bad
            next
          end
          next if head.nil?

          assert_equal [head, at], Wire.head(bytes.byteslice(0, at)), bytes.inspect
          assert_nil Wire.head(bytes.byteslice(0, at - 1)), bytes.inspect
          assert_operator head.headers.count { |name, _| %w[content-length transfer-encoding].include?(name) }, :<=, 1
          begin
            (chunks = Wire::Chunks.new).take(bytes.byteslice(at..))
            assert_operator chunks.body.bytesize, :<=, bytes.bytesize - at
          rescue Wire::Bad
            next
          end
        end
      end

      def test_a_path_leads_nowhere_above_its_root
        { "/a/../b" => "/b", "/a/%2e%2E/b" => "/b", "/../../x" => "/x", "/a/." => "/a/", "/a/.." => "/", "/" => "/",
          "/a//b" => "/a//b", "/a\\..\\b" => "/b", "/..%2fx" => "/..%2fx" }.each do |path, own|
          assert_equal [own, "q=/../a"], Request.target("#{path}?q=/../a")
        end
      end
    end
  end
end
