# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: what a call owes, and what it promises.
# The same in every generated project; change the printer, not this file.

module Spec
  # `@pre`: each condition of a call of `of`, by how it is written. One that does not hold stops the call, and no `else`
  # handles that.
  def self.pre(of, conditions)
    broken = machine&.owes?(of) ? Unowed : Stop
    unkept(conditions) { |what| raise broken.new("E-CLAIM-PRE", "a `@pre` of `#{of}` #{what}") }
  end

  # `@post`: the same of what the call gives.
  def self.post(of, conditions)
    unkept(conditions) { |what| stop!("E-CLAIM-POST", "a `@post` of `#{of}` #{what}") }
  end

  # `old(..)`: read before every call, also where no condition comes to it.
  def self.old(of)
    yield
  rescue Failure => e
    stop!("E-CLAIM-POST", "an `old(..)` of `#{of}` fails #{e.name} before the body")
  end

  # Gives the block the first that is false, or fails while it is asked.
  def self.unkept(conditions)
    conditions.each do |text, condition|
      yield "is false: #{text}" unless condition.call
    rescue Failure => e
      yield "fails #{e.name}: #{text}"
    end
  end
  private_class_method :unkept
end
