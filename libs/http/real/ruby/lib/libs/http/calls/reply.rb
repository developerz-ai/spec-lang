# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): the reply of another machine as it stands on the wire.
# The same in every app that uses `http`; change the library, not this file.

module Libs
  module Http
    # Bytes sent and read on a connection, by a time. What a reply may be, libs/http/README.md says for every language.
    class Reply
      MOST_HEAD = 16 * 1024
      # The size of a chunk, eight digits, and the end of its line.
      MOST_SIZE = 10
      # So many are read before others have their turn: a stranger says how many there are.
      CHUNKS_AT_ONCE = 100
      MOST_HEADERS = 100
      MOST_BODY = 1024 * 1024

      STATUS = %r{\AHTTP/1\.[01] ([1-5][0-9]{2})(?: [^\0\r\n]*)?\z}n
      HEADER = /\A([A-Za-z0-9!#$%&'*+\-.^_`|~]+):([^\0\r\n]*)\z/n
      CHUNK = /\A([0-9A-Fa-f]{1,8})(?:[ \t]*;[^\0\r\n]*)?\z/n

      def initialize(socket, until_, is_secure:)
        @socket = socket
        @until = until_
        @is_secure = is_secure
        @read = String.new(encoding: Encoding::BINARY)
      end

      # Whether nothing came that nobody has read.
      def read? = @read.empty?

      def write(bytes)
        until bytes.empty?
          sent = @socket.write_nonblock(bytes, exception: false)
          sent.is_a?(Integer) ? bytes = bytes.byteslice(sent..) : wait(sent)
        end
      rescue SystemCallError, IOError, OpenSSL::SSL::SSLError
        # Who takes no more may have said why.
        nil
      end

      # The status and the body: nothing of it is there before all of it is.
      def reply(has_body: true)
        left = MOST_HEAD
        loop do
          status, headers, size = head(left)
          left -= size
          # `100 Continue` and `103 Early Hints` say that the reply is still to come; nobody asked for 101.
          raise Lost, "broken" if status == 101
          next if status < 200

          body = has_body && status != 204 && status != 304 ? body(headers) : ""
          return [status, text(body, headers)]
        end
      end

      private

      def head(most)
        text = upto("\r\n\r\n", most)
        first, *lines = text.split("\r\n", -1)
        status = first.to_s[STATUS, 1] or raise Lost, "broken"
        raise Lost, "size" if lines.size > MOST_HEADERS

        headers = lines.map do |line|
          name, value = line.match(HEADER)&.captures
          raise Lost, "broken" if name.nil?

          [name.downcase, value.gsub(/\A[ \t]+|[ \t]+\z/, "")]
        end
        [status.to_i, headers, text.bytesize + 4]
      end

      # Where it ends. What says so in two ways could be read in two ways, and is broken.
      def body(headers)
        sizes, codings = %w[content-length transfer-encoding].map do |name|
          headers.filter_map { |given, value| value if given == name }
        end
        return until_the_end if sizes.empty? && codings.empty?
        return chunks if sizes.empty? && codings.size == 1 && codings[0].casecmp?("chunked")
        raise Lost, "broken" unless codings.empty? && sizes.size == 1 && sizes[0].match?(/\A[0-9]{1,15}\z/)
        raise Lost, "size" if sizes[0].to_i > MOST_BODY

        exactly(sizes[0].to_i)
      end

      def until_the_end
        # Whoever stands between the two can end the connection, and not every language's TLS tells that from its own end.
        raise Lost, "broken" if @is_secure

        nil while @read.bytesize <= MOST_BODY && more
        raise Lost, "size" if @read.bytesize > MOST_BODY

        @read
      end

      def chunks
        body = String.new(encoding: Encoding::BINARY)
        # What stands behind a size and behind the last chunk is told to nobody, and has as much room as a head, all
        # together.
        left = MOST_HEAD
        1.step do |number|
          give_way if (number % CHUNKS_AT_ONCE).zero?
          line = upto("\r\n", left + MOST_SIZE)
          digits = line[CHUNK, 1] or raise Lost, "broken"
          left -= line.bytesize - digits.bytesize
          size = digits.to_i(16)
          raise Lost, "size" if left.negative? || body.bytesize + size > MOST_BODY
          break if size.zero?

          body << exactly(size)
          raise Lost, "broken" unless exactly(2) == "\r\n"
        end
        until (line = upto("\r\n", left)).empty?
          left -= line.bytesize + 2
        end
        body
      end

      # Others have their turn, and take what they like of the time: it is over also where the next bytes are there already.
      def give_way
        Thread.pass
        raise Lost, "time" if Client.now >= @until
      end

      def text(body, headers)
        return "" if body.empty?

        plain = headers.all? { |name, value| name != "content-encoding" || value.casecmp?("identity") }
        text = body.dup.force_encoding(Encoding::UTF_8)
        raise Lost, "text" unless plain && text.valid_encoding?

        text
      end

      # What stands before these bytes, which are read with it: `most` of them all together.
      def upto(ends, most)
        from = 0
        until (at = @read.byteindex(ends, from))
          raise Lost, "size" if @read.bytesize >= most

          from = [@read.bytesize - ends.bytesize + 1, 0].max
          more or raise Lost, "broken"
        end
        raise Lost, "size" if at + ends.bytesize > most

        taken = @read.byteslice(0, at)
        @read = @read.byteslice((at + ends.bytesize)..)
        taken
      end

      def exactly(size)
        more or raise Lost, "broken" while @read.bytesize < size
        taken = @read.byteslice(0, size)
        @read = @read.byteslice(size..)
        taken
      end

      # Waits until more bytes are there; false when none will come.
      def more
        loop do
          some = @socket.read_nonblock(MOST_HEAD, exception: false)
          return false if some.nil?
          return @read << some if some.is_a?(String)

          wait(some)
        end
      rescue SystemCallError, IOError, OpenSSL::SSL::SSLError
        false
      end

      def wait(what)
        left = @until - Client.now
        io = @socket.to_io
        ready = left.positive? && (what == :wait_readable ? io.wait_readable(left) : io.wait_writable(left))
        raise Lost, "time" unless ready
      end
    end
  end
end
