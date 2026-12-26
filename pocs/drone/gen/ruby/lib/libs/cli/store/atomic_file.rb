# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): an atomic file replace.
# The same in every app that uses `cli`; change the library, not this file.

module Libs
  module Cli
    module Store
      # Replaces a file so that a reader sees the old bytes or the new, never a part.
      module AtomicFile
        # From <fcntl.h> of macOS.
        FULL_FSYNC = 51
        MAC = RUBY_PLATFORM.include?("darwin")

        # Write `<path>.<pid>.tmp` beside it in one write, for nobody to open but its owner, flush it, rename it over
        # `<path>`, and flush the folder, so that the new name outlives a power cut too.
        # Raises SystemCallError.
        # On every way out, failure, bug or signal, the store is the old bytes or the new, whole, and the
        # tmp file is gone: an interrupt is deferred until the rename is done, and `ensure` removes the
        # tmp file unless it was renamed. Whoever calls has the lock of the store for itself.
        def self.replace(path, bytes)
          @swept ||= sweep(path)
          temporary = "#{path}.#{Process.pid}.tmp"
          renamed = false
          folder = opened(File.dirname(path))
          Thread.handle_interrupt(Object => :never) do
            # One that a killed process has left could be open to others: this is a new one.
            discard(temporary)
            File.open(temporary, File::WRONLY | File::CREAT | File::EXCL | File::BINARY, 0o600) do |file|
              file.syswrite(bytes) == bytes.bytesize or raise IOError, "short write to #{temporary}"
              flush(file)
            end
            File.rename(temporary, path)
            renamed = true
            settle(folder) if folder
          ensure
            discard(temporary) unless renamed
            folder&.close
          end
        end

        # Until the bytes are on the disk. On macOS `fsync(2)` leaves them in a memory of the disk, and only `F_FULLFSYNC`
        # asks for more; a file system that does not know that, as a network share, has `fsync` alone.
        def self.flush(file)
          MAC ? file.fcntl(FULL_FSYNC) : file.fsync
        rescue Errno::ENOTSUP
          file.fsync
        end

        # Before anything is changed. One that its owner may write and not list cannot be flushed, and takes the store all
        # the same; whatever else keeps it shut, as when no more files may be open, keeps the store as it is.
        def self.opened(folder)
          File.open(folder)
        rescue Errno::EACCES
          nil
        end

        # The store is the new one for everybody by now, so a folder that cannot be flushed is no write that failed.
        def self.settle(folder)
          flush(folder)
        rescue SystemCallError
          nil
        end

        # Removes what processes that were killed while they wrote this store have left beside it: all of the store, for
        # ever. Nobody who lives is writing one while the lock is held, and one whose process lives stays all the same.
        def self.sweep(path)
          own = "#{File.basename(path)}."
          Dir.each_child(File.dirname(path)) do |name|
            pid = name.start_with?(own) ? name.delete_prefix(own)[/\A([1-9][0-9]{0,8})\.tmp\z/, 1] : nil
            discard(File.join(File.dirname(path), name)) if pid && gone?(pid.to_i)
          end
          true
        rescue SystemCallError
          # A folder that nobody may list keeps them, and takes the store all the same.
          true
        end

        def self.gone?(pid)
          Process.kill(0, pid)
          false
        rescue Errno::ESRCH
          true
        rescue SystemCallError
          false
        end

        # Best effort: the failure that brought us here is the one to report.
        def self.discard(path)
          File.unlink(path)
        rescue SystemCallError
          nil
        end

        private_class_method :flush, :opened, :settle, :gone?, :discard
      end
    end
  end
end
