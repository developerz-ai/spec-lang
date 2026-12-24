# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: the world of an app in which something waits.
# The same in every generated project; change the printer, not this file.

require_relative "schedule"
require_relative "testing/rng"
require_relative "testing/scheduler"

module Spec
  # The time is the system's, chance too, and of what may run next the first does.
  class AppWorld < Testing::Scheduler
    # The world begins: whatever is in it is where it is since `time`, and no timer was due before.
    def start(time)
      count(:seed) { Random.urandom(4).unpack1("L") }
      reach(time)
      @program.states.reject(&:hidden?).each { |state| placed(state) }
    end

    # It is `time`: nothing is due before.
    def reach(time) = rule(@plan.set).call([time])

    # When the next thing falls due, nil when nothing does.
    def falls_at = due.first&.at

    # Whether `move` would do something.
    def busy?(time) = ready.any? || (falls_at || (time + 1)) <= time

    # Does the first thing that is ready (:ran), else the first that is due at `time` or before (:fell), or nothing (nil).
    def move(time)
      turn = ready.first
      if turn
        perform(turn)
        return :ran
      end
      falls = due
      return if falls.empty? || falls.first.at > time

      first_due(falls)
      :fell
    end

    private

    def two_words = Random.urandom(16).unpack1("H*").to_i(16)
  end
end
