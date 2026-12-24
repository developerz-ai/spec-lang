# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: laws over rules that take values which somebody owns.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What makes a LawRun hand to a parameter `own T` a value that somebody owns, one of the state it names, and never one
    # that was made up. A rule that wants more of them than there are is not called.
    module Owned
      private

      def callable(machine, rules)
        rules.select do |name|
          wanted = @program.rules.fetch(name).params.filter_map(&:owned)
          wanted.tally.all? { |ledger, count| machine.world.public_send(ledger).size >= count }
        end
      end

      # The owned ones first, no value twice, then the others.
      def random_args(machine, rule, close)
        left = ledgers(machine, rule)
        taken = rule.params.map do |param|
          all = left[param.owned]
          all.delete_at(@rng.below(all.size)) if all
        end
        close&.looks(machine.world, @rng)
        generator = Generator.new(@rng, @mentions, in_reach(machine.world))
        rule.params.each_with_index.map { |param, i| param.owned ? taken[i] : random_arg(generator, rule, i, close) }
      end

      # Nothing is made of a call of another run that hands on what nobody owns in this one.
      def made(machine, event)
        left = ledgers(machine, event.rule)
        owned = event.rule.params.zip(event.args).all? do |param, value|
          at = left[param.owned]&.index(value)
          param.owned.nil? || (at && left[param.owned].delete_at(at))
        end
        super if owned
      end

      # What the ledgers of its parameters hold.
      def ledgers(machine, rule)
        rule.params.filter_map(&:owned).uniq.to_h { |ledger| [ledger, machine.world.public_send(ledger).dup] }
      end
    end
  end
end
