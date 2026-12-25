# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: laws of a program with a device.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What makes a LawRun play the devices, which no check reaches: before each call, any register that can be read may have
    # come to hold something else.
    module Played
      private

      def random_event(machine, rules, close = nil) = super.tap { play(machine) }

      def play(machine)
        generator = Generator.new(@rng, @mentions, in_reach(machine.world))
        @program.states.select(&:device).each do |state|
          registers = machine.world.public_send(state.member)
          readable = registers.class.fields.select { |_, member, _| state.device.include?(member) }
          changed = readable.each_with_object({}) do |(_, member, type), all|
            all[member] = generator.draw(type) if generator.keeps?
          end
          machine.world = machine.world.with(state.member => registers.with(**changed))
        end
      end
    end
  end
end
