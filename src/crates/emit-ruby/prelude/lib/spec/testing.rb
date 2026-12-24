# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: the program's own checks, run as `spec-lang test` runs them.
# The same in every generated project; change the printer, not this file.

require_relative "../spec"
require_relative "testing/digest"
require_relative "testing/rng"
require_relative "testing/seen"
require_relative "testing/generate"
require_relative "testing/patterns"
require_relative "testing/numbers"
require_relative "testing/suite"
require_relative "testing/close"
require_relative "testing/law"
require_relative "testing/pair"
require_relative "testing/owned"
require_relative "testing/devices"
require_relative "testing/claim"
require_relative "testing/scheduler"
require_relative "testing/choices"
require_relative "testing/ahead"
require_relative "testing/faults"
require_relative "testing/runner"

module Spec
  # Cases, scenarios with their `@given` worlds, properties and laws, with the engine's seeds and generator, so a
  # property draws the arguments and a law the traces `spec-lang test` draws.
  module Testing
    # Counts and the base seed, as `spec-lang test` takes them.
    Config = Struct.new(:seed, :runs, :traces, :steps, :prefix) do
      def self.default = new(0, 100, 200, 40, 10)
    end

    class << self
      # What the running test's steps give is added to this Digest.
      attr_accessor :digest
    end

    # `subject -> value;`: the step's value must equal the expected one, evaluated after it.
    # `type` is the value's, where the value does not say it.
    def self.gives(subject, type: nil)
      got = outcome(subject, type)
      wanted = yield
      return if !got.is_a?(Failure) && same?(got, wanted)

      raise CheckFailed, Spec.said("the step gave #{Spec.show(got, type)}, expected #{Spec.show(wanted, type)}")
    end

    # `subject -> fail Name;`: the step must be refused by that name, and with that data when data is given.
    def self.fails(name, subject, type: nil)
      got = outcome(subject, type)
      data = block_given? ? yield : []
      return if refused?(got, name, data)

      raise CheckFailed, Spec.said("the step gave #{Spec.show(got, type)}, expected #{Spec.show(Failure.new(name, data))}")
    end

    # The one NaN is one object, which Ruby's `==` does not find equal to itself.
    def self.same?(got, wanted) = got.equal?(wanted) || got == wanted

    def self.refused?(got, name, data)
      got.is_a?(Failure) && got.name == name && (data.empty? || got.data == data)
    end

    # A step's value, or the Failure that refused it.
    def self.outcome(subject, type)
      got = attempt(&subject)
      digest.reply(got, type)
      got
    end

    def self.attempt
      yield
    rescue Failure => e
      e
    end
  end
end
