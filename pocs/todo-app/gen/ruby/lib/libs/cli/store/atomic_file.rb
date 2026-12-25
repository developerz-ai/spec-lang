# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): an atomic file replace.
# The same in every app that uses `cli`; change the library, not this file.

module Libs
  module Cli
    module Store
      # Replaces a file so that a reader sees the old bytes or the new, never a part.
      module AtomicFile
        # Write `<path>.<pid>.tmp` beside it in one write, for nobody to open but its owner, fsync, rename over `<path>`.
        # Raises SystemCallError.
        # On every way out, failure, bug or signal, the store is the old bytes or the new, whole, and the
        # tmp file is gone: an interrupt is deferred until the rename is done, and `ensure` removes the
        # tmp file unless it was renamed. Whoever calls has the lock of the store for itself.
        def self.replace(path, bytes)
          @swept ||= sweep(path)
          temporary = "#{path}.#{Process.pid}.tmp"
          renamed = false
          Thread.handle_interrupt(Object => :never) do
            # One that a killed process has left could be open to others: this is a new one.
            discard(temporary)
            File.open(temporary, File::WRONLY | File::CREAT | File::EXCL | File::BINARY, 0o600) do |file|
              file.syswrite(bytes) == bytes.bytesize or raise IOError, "short write to #{temporary}"
              file.fsync
            end
            File.rename(temporary, path)
            renamed = true
          ensure
            discard(temporary) unless renamed
          end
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

        private_class_method :gone?, :discard
      end
    end
  end
end
