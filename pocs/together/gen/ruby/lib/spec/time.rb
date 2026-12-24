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

    # The time of `90s`.
    def self.read(text)
      _, count, unit = */\A(-?\d+)([a-z]+)\z/.match(text)
      time = Integer(count, 10) * UNITS[unit] if UNITS.key?(unit)
      time if time && Ints.fits?(time)
    end
  end

  module Dates
    DAY = 86_400

    # The days a literal can write: `0001-01-01` to `9999-12-31`.
    ALL = (-719_162..2_932_896)

    # The day so many days after 1970-01-01, in the calendar of today at any time.
    def self.at(days) = ::Time.at(days * DAY).utc

    # `2026-12-23`.
    def self.text(days) = at(days).strftime("%Y-%m-%d")

    # The day of `2026-12-23`, when the calendar has it.
    def self.read(text)
      return unless text.match?(/\A\d{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12]\d|3[01])\z/)

      days = ::Time.utc(*text.split("-").map { |n| Integer(n, 10) }).to_i / DAY
      days if ALL.cover?(days) && self.text(days) == text
    end

    def self.year(days) = at(days).year
    def self.month(days) = at(days).month
    def self.day(days) = at(days).day

    # 1 for Monday to 7 for Sunday.
    def self.weekday(days) = ((at(days).wday - 1) % 7) + 1
  end

  class Type
    TIME = Scalar.new(:time, "a Time", Integer, words: Times) { |value| Times.text(value) }

    # A day that the calendar has.
    class Day < Scalar
      def reject(value) = super || (Dates::ALL.cover?(value) ? nil : "the calendar has no such day")
    end

    DATE = Day.new(:date, "a Date", Integer, words: Dates) { |value| "date\"#{Dates.text(value)}\"" }
  end
end
