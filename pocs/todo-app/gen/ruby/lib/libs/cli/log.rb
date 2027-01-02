# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the calls of an app, written down for `spec-lang retrace`.
# libs/cli/README.md says what a line holds, for every language.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "store/codec"

module Libs
  module Cli
    # A call that ended: `args` in the order of the parameters, one that was left out is Spec::ABSENT; `failed` is the
    # name of the error, or nil and `value` is what the rule gave. `read` are the bytes of the store that it read, `wrote`
    # those that took their place, each nil where there are none. `initial` gives the bytes of the world that a missing store
    # is, or nil when no store holds it.
    Ended = Data.define(:rule, :args, :value, :failed, :read, :wrote, :initial)

    # Where `<BIN>_LOG` says that the calls go.
    class CallLog
      # The log cannot be written. The message is the user's.
      class Unwritable < StandardError
        def initialize(path) = super("log #{path}: unwritable")
      end

      # nil where nobody asks for one.
      def self.of(app, env)
        path = Cli.told(app, "LOG", env)
        path && new(app, path)
      end

      # What an app says that writes none, when one is asked for.
      def self.none(app, env)
        Cli.told(app, "LOG", env) ? "no log: an app with a store writes one, but no server, and none that waits, reads the clock or draws\n" : ""
      end

      def initialize(app, path)
        @hidden = app.hidden
        @path = path
        @file = File.open(path, "ab", 0o600)
      rescue SystemCallError
        raise Unwritable, path
      end

      # Whoever calls it holds the store's lock.
      def add(call)
        @file.syswrite(lines(call, first: @file.size.zero?))
      rescue SystemCallError
        raise Unwritable, @path
      end

      private

      # The lines of a call; `first`: the log is empty.
      def lines(call, first:)
        hidden = []
        args = arguments(call, hidden)
        # Whoever makes the calls again cannot make this one, and goes on from what it left.
        unknown = hidden.any?
        gave = call.failed ? "\"fails\":#{quoted(call.failed)}" : member("ok", reply(call, hidden))
        members = ["\"rule\":#{quoted(call.rule.name)}", "\"args\":{#{args.join(",")}}", *gave]
        # Whoever knows the program could try short values of a state until the hash is right.
        members << "\"from\":\"#{hash_of(call.read || "")}\"" unless @hidden.world && call.read
        members << "\"hidden\":[#{hidden.map { |name| quoted(name) }.join(",")}]" if hidden.any?
        "#{world(call.read || call.initial.call) if first}{#{members.join(",")}}\n#{world(call.wrote) if unknown}"
      end

      def arguments(call, hidden)
        call.rule.params.zip(call.args).filter_map do |param, value|
          next if value.equal?(Spec::ABSENT) && !labelled(call.rule).include?(param.name)

          member(param.name, shown(call.rule, param.name, param.type, value, hidden))
        end
      end

      def reply(call, hidden) = shown(call.rule, "reply", call.rule.result || Spec::Type::UNIT, call.value, hidden)

      def member(name, json) = json && "#{quoted(name)}:#{json}"

      def labelled(rule) = @hidden.calls.fetch(rule.name, [])

      # The value as the store has it, or nil and its name is among the hidden.
      def shown(rule, name, type, value, hidden)
        return Store::Codec.encode(type, value, +"") unless labelled(rule).include?(name)

        hidden << name
        nil
      rescue Store::TooLarge
        hidden << name
        nil
      end

      # A store as a line. No text of JSON has a line feed in it as it is, so all of them are white space.
      def world(bytes) = bytes && "{\"world\":#{@hidden.world ? "null" : bytes.delete("\r\n")}}\n"

      def quoted(text) = Store::Codec.quote(text, +"")

      # FNV-1a, 64 bits.
      def hash_of(bytes)
        hash = bytes.each_byte.reduce(0xcbf29ce484222325) { |h, byte| ((h ^ byte) * 0x100000001b3) & 0xffffffffffffffff }
        format("%016x", hash)
      end
    end
  end
end
