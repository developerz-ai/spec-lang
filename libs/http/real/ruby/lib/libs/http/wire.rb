# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): HTTP/1.1 as it stands on the wire.
# The same in every app that uses `http`; change the library, not this file.

require "socket"
require "time"

module Libs
  module Http
    # Requests read and answers written. Strict, for whoever stands between a client and this server must not read one
    # request where it reads two: whatever could be read in two ways is refused, and the connection ends.
    class Wire
      # libs/http/README.md, Limits of a request.
      MOST_HEAD = 16 * 1024
      MOST_HEADERS = 100
      MOST_BODY = 1024 * 1024
      PATIENCE = 10
      # The most of a refused request that is read before the connection ends, so that its sender comes to the answer.
      MOST_LEFT = 4 * 1024 * 1024

      # A request that is none, by the status that says so.
      class Bad < StandardError
        attr_reader :status

        def initialize(status)
          @status = status
          super(status.to_s)
        end
      end

      # The connection is over, or what came took too long.
      class Gone < StandardError; end

      # A request without its body. `headers`: name in lower case and value, in the order in which they came. `length`: the
      # size of the body, or :chunked.
      Head = Data.define(:method, :target, :headers, :length, :goes_on) do
        # The header with this name; one that came several times is one, with commas, and cookies as they stand in one.
        def [](name)
          all = headers.filter_map { |given, value| value if given == name }
          all.join(name == "cookie" ? "; " : ", ") unless all.empty?
        end
      end

      METHODS = %w[GET HEAD POST PUT PATCH DELETE OPTIONS TRACE CONNECT].freeze
      TOKEN = /[A-Za-z0-9!#$%&'*+\-.^_`|~]+/n
      REQUEST = %r{\A(#{TOKEN}) ([!-~]+) (HTTP/[!-~]*)\z}n
      NAME = /\A#{TOKEN}\z/n
      CONTROL = /[\x00-\x08\x0A-\x1F\x7F]/n
      HOST = /\A[A-Za-z0-9\-._~%!$&'()*+,;=:\[\]]*\z/n
      ELSEWHERE = %r{\Ahttps?://[^/?#]*}n

      # The chunks of a body that have come.
      class Chunks
        # What may stand behind a size says nothing that anybody here would hear.
        SIZE = /\A(\h{1,8})\r\n/n
        PART_OF_SIZE = /\A(?:\h{1,8}\r?)?\z/n

        attr_reader :body

        def initialize
          @body = String.new(encoding: Encoding::BINARY)
          # So many bytes of a chunk are still to come, and then the end of its line; nil before a size.
          @left = nil
          @is_last = false
        end

        # Takes what `bytes` begin with, and says whether the last chunk is over.
        def take(bytes)
          loop do
            if @left
              return false unless ended?(bytes)
              return true if @is_last
            end
            size = bytes[SIZE, 1]&.to_i(16)
            return false if size.nil? && bytes.byteslice(0, 10).match?(PART_OF_SIZE)
            raise Bad, 400 if size.nil?
            raise Bad, 413 if size > MOST_BODY - @body.bytesize

            drop(bytes, bytes.byteindex("\n") + 1)
            @left = size
            @is_last = size.zero?
          end
        end

        private

        # Whether the chunk is there with the end of its line. One that goes on where it should end is none.
        def ended?(bytes)
          some = bytes.byteslice(0, @left)
          @body << some
          @left -= some.bytesize
          drop(bytes, some.bytesize)
          return false if @left.positive? || bytes.empty? || bytes == "\r"
          raise Bad, 400 unless bytes.start_with?("\r\n")

          drop(bytes, 2)
          @left = nil
          true
        end

        def drop(bytes, count) = bytes.replace(bytes.byteslice(count..))
      end

      REASONS = {
        200 => "OK", 204 => "No Content", 400 => "Bad Request", 401 => "Unauthorized", 402 => "Payment Required",
        403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed", 409 => "Conflict", 410 => "Gone",
        413 => "Content Too Large", 415 => "Unsupported Media Type", 422 => "Unprocessable Content",
        429 => "Too Many Requests", 431 => "Request Header Fields Too Large", 500 => "Internal Server Error",
        501 => "Not Implemented", 503 => "Service Unavailable", 505 => "HTTP Version Not Supported",
        507 => "Insufficient Storage"
      }.freeze

      def self.now = Process.clock_gettime(Process::CLOCK_MONOTONIC)

      # The head that `bytes` begin with and where it ends; nil when more has to come.
      def self.head(bytes)
        # An empty line before a request is what some clients leave behind the last one.
        start = bytes.start_with?("\r\n") ? 2 : 0
        ends = bytes.byteindex("\r\n\r\n", start)
        raise Bad, 431 if (ends || bytes.bytesize) - start >= MOST_HEAD
        return if ends.nil?

        first, *rest = bytes.byteslice(start, ends - start).split("\r\n", -1)
        raise Bad, 400 if first.nil? || [first, *rest].any?(CONTROL)

        method, target, minor = request_line(first)
        raise Bad, 431 if rest.size > MOST_HEADERS

        [Head.new(method:, target:, **told(rest.map { |line| header(line) }, minor)), ends + 4]
      end

      # `GET /orders?status=Open HTTP/1.1`: the method, the target and the number behind the point.
      def self.request_line(line)
        method, target, version = line.match(REQUEST)&.captures
        raise Bad, 400 if method.nil?

        minor = { "HTTP/1.1" => 1, "HTTP/1.0" => 0 }.fetch(version) { raise Bad, 505 }
        raise Bad, 501 unless METHODS.include?(method)

        # Whoever takes this server for a proxy says the whole address.
        own = target.sub(ELSEWHERE, "")
        own = "/#{own}" if own != target && !own.start_with?("/")
        raise Bad, 400 unless own.start_with?("/") || own == "*"

        [method, own, minor]
      end

      # Without a space before the colon, and none at the start of the line, where an old rule had it go on.
      def self.header(line)
        name, value = line.split(":", 2)
        raise Bad, 400 unless value && name.match?(NAME)

        [name.downcase, value.strip]
      end

      # One host, and one length or one way to tell the end, never both and never two.
      def self.told(headers, minor)
        of = headers.group_by(&:first).transform_values { |all| all.map(&:last) }
        hosts = of.fetch("host", [])
        raise Bad, 400 unless hosts.size == 1 ? hosts[0].match?(HOST) : hosts.empty? && minor.zero?

        closes = of.fetch("connection", []).join(",").downcase.split(",").any? { |word| word.strip == "close" }
        length = length(of.fetch("content-length", []), of.fetch("transfer-encoding", []), minor)
        { headers:, length:, goes_on: minor == 1 && !closes }
      end

      def self.length(sizes, codings, minor)
        return 0 if sizes.empty? && codings.empty?
        return :chunked if sizes.empty? && minor == 1 && codings.size == 1 && codings[0].casecmp?("chunked")
        raise Bad, 400 unless codings.empty? && sizes.size == 1 && sizes[0].match?(/\A[0-9]+\z/)

        size = sizes[0].to_i
        size <= MOST_BODY ? size : raise(Bad, 413)
      end
      private_class_method :request_line, :header, :told, :length

      def initialize(socket)
        @socket = socket
        @socket.setsockopt(Socket::IPPROTO_TCP, Socket::TCP_NODELAY, 1)
        @read = String.new(encoding: Encoding::BINARY)
      end

      # The next request without its body, which has to be there in time with it.
      def head(until_)
        loop do
          head, at = Wire.head(@read)
          if head
            @read = @read.byteslice(at..)
            return head
          end
          more(until_)
        end
      end

      def body(head, until_)
        write("HTTP/1.1 100 Continue\r\n\r\n") if @read.empty? && head["expect"]&.casecmp?("100-continue")
        return chunked(until_) if head.length == :chunked

        # It is held until its call is made, with those of everybody else: so it has the room that it needs, and once.
        body = String.new(capacity: head.length, encoding: Encoding::BINARY)
        loop do
          left = head.length - body.bytesize
          body << @read.byteslice(0, left)
          @read = @read.byteslice(left..) || "".b
          return body if body.bytesize == head.length

          more(until_)
        end
      end

      # Whoever takes nothing for so long is gone; a slow one is not.
      def write(bytes)
        ends = Wire.now + PATIENCE
        until bytes.empty?
          sent = @socket.write_nonblock(bytes, exception: false)
          if sent == :wait_writable
            left = ends - Wire.now
            raise Gone unless left.positive? && @socket.wait_writable(left)
          else
            bytes = bytes.byteslice(sent..)
            ends = Wire.now + PATIENCE
          end
        end
      rescue SystemCallError, IOError
        raise Gone
      end

      # The bytes of an answer; a value of the program is in its body alone. `is_head`: the length of the body, and not the
      # body.
      def self.bytes(answer, is_head:, is_last:)
        lines = ["HTTP/1.1 #{answer.status} #{REASONS.fetch(answer.status, "Refused")}", "Date: #{Time.now.httpdate}"]
        lines << "Content-Type: application/json" << "Content-Length: #{answer.body.bytesize}" if answer.body
        lines << "Content-Length: 0" unless answer.body || answer.status == 204
        lines << "Cache-Control: no-store" << "X-Content-Type-Options: nosniff"
        answer.headers.each { |name, value| lines << "#{name}: #{value}" }
        lines << "Connection: close" if is_last
        "#{lines.join("\r\n")}\r\n\r\n#{answer.body unless is_head}".b
      end

      def reply(answer, is_head:, is_last:) = write(Wire.bytes(answer, is_head:, is_last:))

      # Ends the connection. What was sent and not read is read first, or the answer could be lost with it.
      def end_it
        ends = Wire.now + 1
        left = MOST_LEFT
        @socket.close_write
        while left.positive?
          more(ends)
          left -= @read.bytesize
          @read.clear
        end
      rescue Gone, SystemCallError, IOError
        nil
      end

      private

      def chunked(until_)
        chunks = Chunks.new
        until chunks.take(@read)
          more(until_)
          # Whoever asks says how many there are, and others have their turn between.
          Thread.pass
        end
        chunks.body
      end

      # Reads what there is, at the latest when the time is up.
      def more(until_)
        left = until_ - Wire.now
        raise Gone unless left.positive? && @socket.wait_readable(left)

        some = @socket.read_nonblock(MOST_HEAD, exception: false)
        raise Gone if some.nil?

        @read << some unless some == :wait_readable
      rescue SystemCallError, IOError
        raise Gone
      end
    end
  end
end
