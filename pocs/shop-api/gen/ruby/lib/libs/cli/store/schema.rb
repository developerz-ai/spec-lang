# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the store file, from the states' declared types.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "json_reader"
require_relative "codec"

module Libs
  module Cli
    module Store
      # Some states as members of an object, each by its key: those that are not collections first, then the
      # collections, each in declared order.
      class Layout
        def initialize(states)
          collections, values = states.partition { |_, state| %i[map set list].include?(Types.base(state.type).kind) }
          @fields = (values + collections).to_h
        end

        def without(keys) = Layout.new(@fields.except(*keys))

        # Another app of the program wrote it, or another version of this one, if the keys are not the app's own.
        def same_states(keys)
          unknown = (keys - @fields.keys).first
          raise OtherStates, "unknown state #{Codec.quote(unknown, +"")}" if unknown

          missing = (@fields.keys - keys).first
          raise OtherStates, "no state #{Codec.quote(missing, +"")}" if missing
        end

        # The value of each state, by its member of the world.
        def decode(json) = @fields.to_h { |key, state| [state.member, Codec.decode(state.type, json.fetch(key))] }

        # Each state after a comma.
        def encode(world, out)
          @fields.each do |key, state|
            out << ","
            Codec.quote(key, out)
            out << ":"
            Codec.encode(state.type, world.public_send(state.member), out)
          end
        end
      end

      # The whole store: one line of JSON, `{"version":1,...}`, then every state the app stores.
      # A store is readable when it is that shape, every value is of its state's type, and every law of the
      # program that speaks of single states (`t.states.all(w => p)`) holds on it: a file the rules could not
      # have written is refused.
      class Schema
        # The number of the format.
        VERSION = 1

        attr_reader :layout

        def initialize(program, app)
          @program = program
          states = program.states.select { |state| app.stored.key?(state.name) }
          @layout = Layout.new(states.to_h { |state| [app.stored.fetch(state.name), state] })
          @laws = program.laws.select(&:binds_stored)
        end

        def initial = @program.initial_world

        # Store text (tagged UTF-8, not yet checked) to the world.
        def decode(text)
          Schema.reading do
            json = Schema.members(text)
            @layout.same_states(json.keys)
            lawful(initial.with(**@layout.decode(json)))
          end
        end

        # The world to its one canonical line.
        def encode(world) = Schema.document { |out| @layout.encode(world, out) }

        # The world, when every law that a stored one must meet holds on it.
        def lawful(world)
          trace = Spec::Trace.new(steps: [], states: [world])
          held = Spec.on(Spec::Machine.new(@program, world)) { @laws.all? { |law| law.body.call(trace) == true } }
          Codec.malformed("law") unless held
          world
        end

        # What the text holds beside its version. A later format is refused with what to do.
        def self.members(text)
          json = JsonReader.parse(text)
          version = json["version"] if json.is_a?(Hash)
          Codec.malformed("version") unless version.is_a?(Integer) && version.between?(VERSION, Codec::MAX_INT)
          return json.except("version") if version == VERSION

          raise OtherFormat, "format #{version}, and this program knows #{VERSION}: build it with a later spec-lang"
        end

        # Whatever stops the block, the text is no world of the program.
        def self.reading
          yield
        rescue JsonReader::Invalid, Spec::Stop, Spec::Failure => e
          raise Malformed, e.message
        end

        # One line with what the block writes, each member after a comma.
        def self.document
          out = String.new(capacity: 256, encoding: Encoding::UTF_8)
          out << '{"version":' << VERSION.to_s
          yield out
          out << "}\n"
          raise TooLarge unless JsonReader.readable?(out)

          out
        end
      end
    end
  end
end
