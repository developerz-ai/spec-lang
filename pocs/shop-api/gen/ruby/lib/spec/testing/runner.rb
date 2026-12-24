# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: `bin/test`.
# The same in every generated project; change the printer, not this file.

require "etc"

module Spec
  module Testing
    # Runs every check and prints one JSON line per check, in declared order: `{"check": <name>, "status": "pass" |
    # "fail" | "blocked"}`, with a `"digest"` of what it saw when it passed, and `"why"` when it did not.
    # Checks run in child processes, `--jobs` at a time; the output does not depend on it. `--shard i/n` runs the
    # checks whose index k has k % n == i, in this process alone.
    module Runner
      USAGE = "usage: bin/test [--seed N] [--runs N] [--traces N] [--steps N] [--prefix N] [--jobs N | --shard I/N]"

      module_function

      def run(argv, out: $stdout, err: $stderr)
        # A run is long enough to pay for compiling.
        RubyVM::YJIT.enable if defined?(RubyVM::YJIT.enable)
        suite = Testing.suite
        config, jobs, shard = options(argv)
        suite.configure(config)
        checks = shard ? suite.checks.select.with_index { |_, k| k % shard[1] == shard[0] } : suite.checks
        outcomes = results(checks, jobs)
        checks.zip(outcomes) { |check, outcome| out.puts(line(check, outcome)) }
        out.flush
        outcomes.any? { |outcome| outcome.status == "fail" } ? 1 : 0
      rescue ArgumentError => e
        err.puts("error: #{e.message}", USAGE)
        2
      end

      # The counts, how many processes, and `[i, n]` of a shard.
      def options(argv)
        config = Config.default
        jobs = Etc.nprocessors
        shard = nil
        argv.each_slice(2) do |flag, value|
          key = flag.delete_prefix("--").to_sym
          if flag == "--shard"
            shard = shard_of(value.to_s)
            jobs = 1
          elsif flag == "--jobs" then jobs = Integer(value.to_s, 10)
          elsif flag.start_with?("--") && config.members.include?(key) then config[key] = Integer(value.to_s, 10)
          else raise ArgumentError, "unexpected argument #{flag.inspect}"
          end
        end
        [config, jobs, shard]
      end

      def shard_of(text)
        index, count = text.match(%r{\A(\d+)/(\d+)\z})&.captures&.map(&:to_i)
        raise ArgumentError, "--shard #{text}: I/N with 0 <= I < N" unless index && index < count

        [index, count]
      end

      def one(check)
        check.run.call
      rescue StandardError, SystemStackError => e
        Outcome.of(e)
      end

      def results(checks, jobs)
        return checks.map { |check| one(check) } if jobs <= 1 || !Process.respond_to?(:fork)

        forked(checks, jobs)
      end

      # Worker `w` of `jobs` runs checks w, w + jobs, ...; each writes its outcomes down its own pipe.
      def forked(checks, jobs)
        workers = Array.new([jobs, checks.size].min) do |worker|
          reader, writer = IO.pipe
          pid = fork do
            reader.close
            worker.step(checks.size - 1, jobs) { |i| Marshal.dump([i, one(checks[i]).to_h], writer) }
            writer.close
            exit!(0)
          end
          writer.close
          [pid, reader]
        end
        collect(workers, checks.size)
      end

      def collect(workers, count)
        outcomes = Array.new(count)
        workers.each do |pid, reader|
          until reader.eof?
            index, outcome = Marshal.load(reader) # rubocop:disable Security/MarshalLoad -- our own child
            outcomes[index] = Outcome.new(**outcome)
          end
          reader.close
          Process.wait(pid)
        end
        outcomes.map { |outcome| outcome || Outcome.new("fail", "E-RUNTIME", "the check's process ended early") }
      end

      def line(check, outcome)
        fields = { check: check.name, kind: check.kind, status: outcome.status, digest: outcome.digest, why: outcome.message }
        "{#{fields.compact.map { |name, value| "\"#{name}\": #{json(value)}" }.join(", ")}}"
      end

      def json(text)
        escaped = text.to_s.scrub("?").gsub(/["\\\u0000-\u001F]/) do |c|
          case c
          when '"' then '\\"'
          when "\\" then "\\\\"
          else format("\\u%04x", c.ord)
          end
        end
        "\"#{escaped}\""
      end
    end
  end
end
