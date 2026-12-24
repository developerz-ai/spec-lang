# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the time of an app in which something waits.
# The same in every app that uses `cli`; change the library, not this file.

module Libs
  module Cli
    module Waits
      # The nanoseconds since 1970-01-01 00:00 UTC, in whole milliseconds.
      class Clock
        MS = 1_000_000

        # Without a path it is the system's. With one, a clock that a test of the app sets: the file says the
        # milliseconds since 1970, and is read at each look.
        def initialize(path = nil) = @path = path

        def now
          return Process.clock_gettime(Process::CLOCK_REALTIME, :millisecond) * MS if @path.nil?

          text = File.read(@path).strip
          raise Spec::Stop.new("E-RUNTIME", "clock #{@path}: not a number of milliseconds") unless text.match?(/\A[0-9]{1,18}\z/)

          Integer(text, 10) * MS
        end

        # `2025-12-23T00:00:01.000Z`
        def self.moment(time) = Time.at(0, time, :nsec).utc.strftime("%Y-%m-%dT%H:%M:%S.%LZ")
      end
    end
  end
end
