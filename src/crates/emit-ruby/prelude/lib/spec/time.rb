# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: `Time`, an Integer of nanoseconds, and `Date`, one of days.
# The same in every generated project; change the printer, not this file.

require_relative "scalar"

module Spec
  module Times
    UNITS = {
      "d" => 86_400_000_000_000, "h" => 3_600_000_000_000, "min" => 60_000_000_000, "s" => 1_000_000_000,
      "ms" => 1_000_000, "us" => 1_000, "ns" => 1
    }.freeze

    # In the largest unit that divides it: `90s`.
    def self.text(time)
      return "0s" if time.zero?

      unit, size = UNITS.find { |_, nanoseconds| (time % nanoseconds).zero? }
      "#{time / size}#{unit}"
    end
  end

  module Dates
    DAY = 86_400

    # The day so many days after 1970-01-01, in the calendar of today at any time.
    def self.text(days) = ::Time.at(days * DAY).utc.strftime('date"%Y-%m-%d"')
  end

  class Type
    TIME = Scalar.new(:time, "a Time", Integer) { |value| Times.text(value) }
    DATE = Scalar.new(:date, "a Date", Integer) { |value| Dates.text(value) }
  end
end
