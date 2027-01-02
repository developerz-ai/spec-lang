# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): load, lock, atomic replace.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "errors"
require_relative "lock"
require_relative "schema"

module Libs
  module Cli
    module Store
      # Where the states the app stores live between runs: load before the rule, one lock around it, an atomic
      # replace after it. The schema says what a world is in the file: `initial`, `decode` and `encode`.
      class FileStore
        attr_reader :path
        attr_writer :lock_timeout

        def initialize(path, schema, lock_timeout: Lock::TIMEOUT)
          @path = path
          @schema = schema
          @lock_timeout = lock_timeout
        end

        # Runs the block on the world that was read, under the lock; the block gives the world to keep, or nil to
        # leave the file as it is. A writer holds the lock exclusively and commits that world; a reader shares it and
        # never writes. `last` runs before the lock is let go, with the bytes that were read and those that took their
        # place, each nil where there are none. The world is read again when the file is another one.
        def transact(writes, last: nil)
          # The file is replaced whole, so whoever only reads needs nobody to wait while it is the same.
          return yield(@known) if !writes && @known && mark == @mark

          Lock.hold("#{@path}.lock", exclusive: writes, timeout: @lock_timeout) do
            load unless @known && mark == @mark
            before = @bytes
            world = yield @known
            wrote = commit(world) if writes && world
            last&.call(before, wrote)
          end
        rescue Lock::Unavailable
          raise Unwritable, @path
        rescue Lock::Busy
          raise Contended
        end

        # The bytes of the world that a missing store is, or nil: one that does not fit is never written.
        def initial
          @schema.encode(@schema.initial)
        rescue TooLarge
          nil
        end

        # Which file it is, and when it was written: a replaced store is another one. Nil where there is none.
        def mark
          file = File.stat(@path)
          [file.ino, file.mtime.to_r, file.size]
        rescue SystemCallError
          nil
        end

        private

        def load
          @known = nil
          @mark = mark
          @bytes = read
          @known = decode(@bytes)
        end

        # The store's bytes, tagged UTF-8 and not yet checked, or nil when there is no store yet.
        def read
          File.binread(@path).force_encoding(Encoding::UTF_8)
        rescue Errno::ENOENT
          nil
        rescue SystemCallError
          raise Unreadable, @path
        end

        # A missing store is the initial world.
        def decode(bytes)
          bytes.nil? ? @schema.initial : @schema.decode(bytes)
        rescue OtherStates => e
          raise Unreadable.new(@path, e.message)
        rescue OtherBody, OtherFormat => e
          raise OtherVersion.new(@path, e.message)
        rescue Malformed
          raise Unreadable, @path
        end

        # The writer is loaded here, so a rule that only reads never loads it.
        def commit(world)
          require_relative "atomic_file"
          bytes = @schema.encode(world)
          # Bytes equal to those read are not written again: the replace would change nothing a reader can see.
          is_new = bytes != @bytes
          AtomicFile.replace(@path, bytes) if is_new
          @known, @bytes, @mark = world, bytes, mark
          bytes if is_new
        rescue TooLarge
          raise Full, @path
        rescue SystemCallError, IOError
          raise Unwritable, @path
        end
      end
    end
  end
end
