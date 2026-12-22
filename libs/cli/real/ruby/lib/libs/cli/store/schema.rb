# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the store file, from the states' declared types.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "json_reader"
require_relative "codec"

module Libs
  module Cli
    module Store
      # The whole store: one line of JSON, `{"version":1,...}`, then every state the app stores: those that are not
      # collections first, then the collections, each in declared order.
      # A store is readable when it is that shape, every value is of its state's type, and every law of the
      # program that speaks of single states (`t.states.all(w => p)`) holds on it: a file the rules could not
      # have written is refused.
      class Schema
        VERSION = 1

        def initialize(program, app)
          @program = program
          states = program.states.select { |state| app.stored.key?(state.name) }
          collections, values = states.partition { |state| %i[map set list].include?(Codec.base(state.type).kind) }
          @fields = (values + collections).to_h { |state| [app.stored.fetch(state.name), state] }
          @laws = program.laws.select(&:binds_stored)
        end

        def initial = @program.initial_world

        # Store text (tagged UTF-8, not yet checked) to the world.
        def decode(text)
          json = JsonReader.parse(text)
          Codec.malformed("version") unless json.is_a?(Hash) && json["version"] == VERSION
          same_states(json.keys - ["version"])
          values = @fields.to_h { |key, state| [state.member, Codec.decode(state.type, json.fetch(key))] }
          lawful(initial.with(**values))
        rescue JsonReader::Invalid, Spec::Stop, Spec::Failure => e
          raise Malformed, e.message
        end

        # The world to its one canonical line.
        def encode(world)
          out = String.new(capacity: 256, encoding: Encoding::UTF_8)
          out << '{"version":' << VERSION.to_s
          @fields.each do |key, state|
            out << ","
            Codec.quote(key, out)
            out << ":"
            Codec.encode(state.type, world.public_send(state.member), out)
          end
          out << "}\n"
          raise TooLarge unless JsonReader.readable?(out)

          out
        end

        private

        # Another app of the program wrote it, or another version of this one, if the keys are not the app's own.
        def same_states(keys)
          unknown = (keys - @fields.keys).first
          raise OtherStates, "unknown state #{Codec.quote(unknown, +"")}" if unknown

          missing = (@fields.keys - keys).first
          raise OtherStates, "no state #{Codec.quote(missing, +"")}" if missing
        end

        def lawful(world)
          trace = Spec::Trace.new(steps: [], states: [world])
          held = Spec.on(Spec::Machine.new(@program, world)) { @laws.all? { |law| law.body.call(trace) == true } }
          Codec.malformed("law") unless held
          world
        end
      end
    end
  end
end
