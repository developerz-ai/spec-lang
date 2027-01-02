# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): the server.
# The same in every app that uses `http`; change the library, not this file.

require_relative "desk"
require_relative "log"
require_relative "wire"

module Libs
  module Http
    # `<bin> serve`: a thread for each connection, and one, the process's own, for the world.
    class Server
      USAGE = "serve [--host <address>] [--port <number>]  answers requests, at 127.0.0.1:8080 if it is not told where"
      HOST = "127.0.0.1"
      PORT = "8080"
      # libs/http/README.md, Limits of a request.
      MOST_AT_ONCE = 1024
      # While the last answers go out it looks so often whether they have.
      CLOSING = 0.01

      def initialize(shell, routes, errors)
        @shell = shell
        @routes = routes
        @errors = errors
        @desk = Desk.new(shell.turns, shell.sender)
        @lock = Mutex.new
        # The thread of each connection, which the one that lets them in looks after.
        @connections = []
        # The requests that have no answer yet.
        @open = 0
        # When it was told to end, nil until then.
        @closing = nil
      end

      def run(args)
        host, port = where(args)
        @shell.reporting do
          # Listens first: whoever sees that it has its place may ask it to stop.
          %w[INT TERM].each { |name| Signal.trap(name) { (@closing ||= Wire.now) && @desk.wake } }
          @shell.bell.also { @desk.wake }
          @shell.sender.stay { @closing }
          # What is due comes first, and a store that nobody can read is told before anybody asks.
          left = @desk.first { @closing }
          return Cli::OK if left.nil?

          listener = begin
            TCPServer.new(host, port)
          rescue SystemCallError, SocketError => e
            return @shell.refuse("cannot listen on #{host}:#{port}: #{code(e)}", Cli::REFUSED)
          end
          say("listening on http://#{host.include?(":") ? "[#{host}]" : host}:#{listener.local_address.ip_port}")
          accepting = Thread.new { accept(listener) }
          turns(left, listener, accepting)
          Cli::OK
        end
      end

      private

      # What the arguments say of where it listens.
      def where(args)
        said = {}
        args.each_slice(2) do |flag, value|
          raise Cli::UsageError, "unexpected argument \"#{flag}\"" unless ["--host", "--port"].include?(flag)
          raise Cli::UsageError, "#{flag} needs a value" if value.nil?
          raise Cli::UsageError, "#{flag} given twice" if said.key?(flag)

          said[flag] = value
        end
        port = said.fetch("--port", PORT)
        raise Cli::UsageError, "--port: not a port" unless port.match?(/\A[0-9]{1,5}\z/) && port.to_i <= 65_535

        [said.fetch("--host", HOST), port.to_i]
      end

      def code(error) = Errno.constants.find { |name| Errno.const_get(name) == error.class } || error.class

      def turns(left, listener, accepting)
        late = Cli::Waits::Late.new(@shell.err)
        calls = @shell.turns.calls
        loop do
          late.say(left)
          calls.go_out
          left = left.with(lines: @shell.sender.send_all(left.lines))
          if @closing
            calls.close
            listener.close unless listener.closed?
            # The calls to the outside that are out have a while.
            break if idle? && (!calls.out? || Wire.now >= @closing + (Cli::Waits::LAST / Cli::Waits::SECOND))

            sleep(CLOSING)
          elsif !left.more && @desk.empty? && !@shell.turns.changed? && !calls.ready?
            pause = @shell.wait(left.next)
            @desk.wait(pause / Float(Cli::Waits::SECOND)) if pause.positive?
          end
          left = @desk.turn
        end
        accepting.kill
        @shell.sender.finish
      end

      def idle? = @lock.synchronize { @open.zero? }

      def accept(listener)
        until @closing
          begin
            socket = listener.accept
            has_room? ? let_in(socket) : turn_away(socket)
          rescue IOError, SystemCallError, ThreadError
            # No more files may be open, or whoever came has gone; some connection ends soon.
            sleep(CLOSING)
          end
        end
      end

      # Whoever has gone is counted no more.
      def has_room?
        @connections.select!(&:alive?) if @connections.size >= MOST_AT_ONCE
        @connections.size < MOST_AT_ONCE
      end

      def let_in(socket)
        @connections << Thread.new { connection(socket) }
      rescue ThreadError
        socket.close
        raise
      end

      # Says that there is no room, when that can be said at once.
      def turn_away(socket)
        answer = Answers.wrong(503, "Busy", {}, Answers::AGAIN)
        socket.write_nonblock(Wire.bytes(answer, is_head: false, is_last: true), exception: false)
        say(Asked.new("-").line(answer, Time.now, 0))
      ensure
        socket.close
      end

      def connection(socket)
        wire = Wire.new(socket)
        loop do
          ends = Wire.now + Wire::PATIENCE
          head = wire.head(ends)
          @lock.synchronize { @open += 1 }
          begin
            break unless exchange(wire, head, ends)
          ensure
            @lock.synchronize { @open -= 1 }
          end
        end
        wire.end_it
      rescue Wire::Bad => e
        refused(wire, e.status)
      rescue Wire::Gone
        nil
      ensure
        socket.close
      end

      # A request that is none has no name and no answer but its status.
      def refused(wire, status)
        answer = Answer.new(status:)
        wire.reply(answer, is_head: false, is_last: true)
        say(Asked.new("-").line(answer, Time.now, 0))
        wire.end_it
      rescue Wire::Gone
        nil
      end

      # Whether the connection goes on after it.
      def exchange(wire, head, ends)
        at, began, asked = Time.now, Wire.now, Asked.new(head.method)
        body = wire.body(head, ends)
        answer = begin
          answered(head, body, asked)
        rescue StandardError, NoMemoryError, SystemStackError => e
          asked.stop = Cli::Waits.stop_of(e)
          Asking::STOPPED
        end
        is_last = !head.goes_on || @closing
        wire.reply(answer, is_head: head.method == "HEAD", is_last:)
        say(asked.line(answer, at, Wire.now - began))
        !is_last
      end

      def answered(head, body, asked)
        path, query = Request.target(head.target)
        found = @routes.find(path)
        return Answers.bad("the path is not UTF-8, percent-encoded") if found.nil?
        return Answers.wrong(404, "NotFound") if found.empty?

        allowed = { "Allow" => allow(found.map { |f| f.route.method }) }
        return Answer.new(status: 204, headers: allowed) if head.method == "OPTIONS"

        method = head.method == "HEAD" ? "GET" : head.method
        one = found.find { |f| f.route.method == method }
        return Answers.wrong(405, "MethodNotAllowed", {}, allowed) if one.nil?

        asked.route = one.route
        return Answers.wrong(403, "CrossSite") if method != "GET" && Request.of_another_site?(head)
        if method == "GET" && !(body.empty? && head["transfer-encoding"].nil?)
          return Answers.bad("a GET has no body")
        end
        unless body.empty? || head["content-type"].to_s.match?(Request::JSON_TYPE)
          why = Answers.quote("a body is Content-Type: application/json")
          return Answers.wrong(415, "UnsupportedMediaType", { "why" => why })
        end

        @desk.ask(Asking.new(@routes, @errors, @shell.sentences, one, asked, head, query, body))
      end

      def allow(methods) = ["OPTIONS", *methods, *("HEAD" if methods.include?("GET"))].uniq.sort.join(", ")

      def say(line) = Cli::Waits.log(line, @shell.err)
    end
  end
end
