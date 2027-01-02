# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): one command against the store.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "log"
require_relative "output"
require_relative "store/file_store"

module Libs
  module Cli
    # An app without `@store`: each run begins at the first value of every state, and nothing is kept.
    Unkept = Data.define(:program) do
      def transact(_writes, **) = yield(program.initial_world)
    end

    # Runs one parsed command: load every state, one lock around the rule, an atomic replace after it, and
    # only then its lines.
    module Dispatch
      # A runtime or a printer is wrong, or a rule calls itself without an end.
      class Bug < StandardError; end

      def self.call(program, app, invocation, sentences:, env:, out:, err:)
        rule = invocation.command.rule
        store = store(program, app, env)
        log = store.is_a?(Unkept) ? unlogged(app, env, err) : CallLog.of(app, env)
        output = Output.new
        value = refused = nil
        last = lambda do |read, wrote|
          initial = -> { store.initial }
          log&.add(Ended.new(rule:, args: invocation.args, value:, failed: refused&.name, read:, wrote:, initial:))
        rescue CallLog::Unwritable => e
          # The call was made and the store has it: what is wrong is the log alone.
          err.write("#{e.message}\n")
        end
        store.transact(rule.writes.any?, last:) do |world|
          machine = Spec::Machine.new(program, world)
          machine.serve("cli.out", output)
          Spec.on(machine) do
            value = rule.call(invocation.args)
            machine.world
          rescue Spec::Failure => e
            refused = e
            nil
          rescue Spec::Stop, Spec::Blocked
            raise
          rescue StandardError, NoMemoryError, SystemStackError => e
            raise Bug, Cli.bug_of(e)
          end
        end
        return refuse(err, Cli.refusal(sentences, refused), REFUSED) if refused

        # After commit, and after the lock is released: a slow reader of our output holds nobody up.
        out.write(output.lines.map { |line| "#{line}\n" }.join)
        OK
      rescue Spec::Stop, Spec::Blocked, Bug => e
        refuse(err, e.message, REFUSED)
      rescue Store::Contended
        refuse(err, "Contended", REFUSED)
      rescue Store::Failure, CallLog::Unwritable => e
        refuse(err, e.message, STORE)
      end

      def self.unlogged(app, env, err)
        err.write(CallLog.none(app, env))
        nil
      end

      def self.store(program, app, env)
        path = Cli.store_path(app, env)
        path ? Store::FileStore.new(path, Store::Schema.new(program, app)) : Unkept.new(program)
      end

      def self.refuse(err, message, code)
        err.write("error: #{message}\n")
        code
      end
    end
  end
end
