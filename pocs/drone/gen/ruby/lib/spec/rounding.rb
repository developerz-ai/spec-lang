# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: the six ways back to a whole number.
# The same in every generated project; change the printer, not this file.

module Spec
  # How a quotient is rounded: core's `Rounding`.
  module Rounding
    extend Sum

    spec "Rounding"
    Floor = variant("floor")
    Ceil = variant("ceil")
    Trunc = variant("trunc")
    Away = variant("away")
    HalfEven = variant("half_even")
    HalfAway = variant("half_away")

    # The exact number, a Rational, as an Int.
    def self.round(number, mode)
      whole = case mode
              when Floor then number.floor
              when Ceil then number.ceil
              when Trunc then number.truncate
              when Away then number.negative? ? number.floor : number.ceil
              when HalfEven then number.round(half: :even)
              when HalfAway then number.round(half: :up) # up in size, so away from 0
              end
      Spec.int(whole)
    end

    # The exact quotient, rounded; 0 fails DivByZero.
    def self.div(a, b, mode)
      Spec.fail!("DivByZero") if b.zero?
      round(Rational(a, b), mode)
    end
  end
end
