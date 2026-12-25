# frozen_string_literal: true

# The Ruby runtime of the `slow` library (src/libs/slow/real/ruby): somebody who takes their time.
# The same in every app that uses `slow`; change the library, not this file.

module Libs
  # Each call says how long it takes, and below zero that it is lost.
  module Slow
    def self.serves?(name) = name.start_with?("slow.")

    # The answer to a call, a value of the type `gives`, or nil when it is lost.
    def self.call(name, key, args, gives)
      asked, time = args
      log("ask #{name} #{key.run} #{time} #{Array(asked).join(" ")}\n")
      sleep(time.abs / 1000.0)
      log("end #{name} #{key.run}\n")
      return if time.negative?

      Spec::Ok.new(name == "slow.say" ? "#{asked}!" : gives.new(asked.size, asked.sum(&:size)))
    end

    # A line of its own, whoever else writes at the time.
    def self.log(line)
      path = ENV.fetch("SLOW_LOG", nil)
      File.write(path, line, mode: "a") if path
    end

    private_class_method :log
  end
end
