# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): flock with a bounded wait.
# The same in every app that uses `cli`; change the library, not this file.

module Libs
  module Cli
    module Store
      # flock(2) on the lock file: exclusive for a rule that writes, shared for one that only reads.
      module Lock
        # The lock file cannot be created, opened or locked.
        class Unavailable < StandardError; end

        # Still held by another process when the time was up.
        class Busy < StandardError; end

        # How many seconds a command waits for the others that use the store.
        TIMEOUT = 30.0
        # The pause before the second try. Each after it is twice as long, up to LONGEST.
        FIRST = 0.001
        LONGEST = 0.05

        # Holds the lock while the block runs.
        def self.hold(path, exclusive:, timeout: TIMEOUT)
          file = take(path, exclusive:, timeout:)
          yield
        ensure
          file&.close
        end

        # The file with the lock, which its `close` lets go of. It is created if missing and never deleted.
        def self.take(path, exclusive:, timeout: TIMEOUT)
          file = open_file(path)
          acquire(file, exclusive ? File::LOCK_EX : File::LOCK_SH, timeout)
          file
        rescue Busy, Unavailable
          file&.close
          raise
        end

        def self.open_file(path)
          File.open(path, File::RDONLY | File::CREAT, 0o600)
        rescue SystemCallError => e
          raise Unavailable, e.message
        end

        # Of each pause a random part is slept, from half to all, so that those who wait do not all try at once.
        def self.acquire(file, mode, timeout)
          deadline = now + timeout
          pause = FIRST
          until file.flock(mode | File::LOCK_NB)
            left = deadline - now
            raise Busy if left <= 0

            sleep([pause * rand(0.5..1.0), left].min)
            pause = [2 * pause, LONGEST].min
          end
        rescue SystemCallError => e
          raise Unavailable, e.message
        end

        def self.now = Process.clock_gettime(Process::CLOCK_MONOTONIC)

        private_class_method :open_file, :acquire, :now
      end
    end
  end
end
