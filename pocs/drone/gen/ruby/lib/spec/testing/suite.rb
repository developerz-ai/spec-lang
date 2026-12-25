# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: tests, cases and properties.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # How one check ended: "pass", "fail" or "blocked"; what it saw when it passed, and why when it did not.
    Outcome = Data.define(:status, :code, :message, :digest) do
      def self.pass(digest) = new("pass", nil, nil, digest.to_s)

      # A check is blocked, not failed, when it reached a hole or a foreign body.
      def self.of(error)
        code = Testing.code_of(error)
        new(Testing.weight(code) == FAILED ? "fail" : "blocked", code, error.message)
      end

      def initialize(status:, code:, message:, digest: nil) = super

      # Passed, or blocked by a foreign body, which only the app runs.
      def green? = status == "pass" || code == "B-FOREIGN"
    end

    def self.code_of(error)
      case error
      when Stop, Blocked, Ended then error.code
      when Failure, CheckFailed then "F-TEST"
      else "E-RUNTIME"
      end
    end

    # How much a run that did not pass says of its check: anything that is wrong more than a hole, a hole more than a
    # foreign body.
    FAILED = 2
    WEIGHTS = { "B-FOREIGN" => 0, "F-BLOCKED" => 1 }.freeze

    def self.weight(code) = WEIGHTS.fetch(code, FAILED)

    # Of the errors the block gives for the numbers below `count` the heaviest, then the lowest; nil when each passed.
    # Nothing outweighs a failure, so the first is the last.
    def self.heaviest(count)
      found = nil
      count.times do |number|
        error = yield number
        next if error.nil? || (found && weight(code_of(error)) <= weight(code_of(found)))

        found = error
        break if weight(code_of(error)) == FAILED
      end
      found
    end

    # What the block raised, or nil.
    def self.stopped
      yield
      nil
    rescue StandardError, SystemStackError => e
      e
    end

    # A test that did not reach its end, with the code that says why.
    class Ended < StandardError
      attr_reader :code

      def initialize(code, message)
        @code = code
        super(message)
      end
    end

    # A parameter of a test. `default` takes the arguments before it; it is nil when an argument is required. `labels`: who
    # may see it (values.rb).
    Argument = Data.define(:name, :type_of, :default, :labels) do
      def type = type_of.call

      # The argument as a call binds it: the default when it is absent, and in the declared type.
      def bind(given, earlier)
        value = given.equal?(ABSENT) ? default.call(*earlier) : given
        type.check(value, "argument `#{name}`")
      end
    end

    # One `test`: its parameters, its `@given` items, its steps.
    Test = Data.define(:name, :body, :params, :given)

    # A `@given` item: a state set to a value; a write to a place inside one; the end world of another test. Behind
    # another item `over` puts that end over the world that stands there, and refuses where the two say different things.
    SetState = Data.define(:state, :value)
    Put = Data.define(:state, :write)
    After = Data.define(:test, :over)

    # A `@given` item that says which pretend answers for its handler, and what it is told.
    Answers = Data.define(:pretend, :args)

    # A `@given` item that is a call: of a rule, or of what sets the clock or the seed.
    Does = Data.define(:call)

    # What a `@cases` row expects: a value, or a refusal by name and, when there is any, by data.
    Gives = Data.define(:value) do
      def meets?(got) = !got.is_a?(Failure) && Testing.same?(got, value.call)
    end
    Refuses = Data.define(:name, :data) do
      def meets?(got) = Testing.refused?(got, name, data.call)
    end

    # A run of a test: the machine at its end, and what its body gave (a value, or the Failure that refused it).
    Run = Data.define(:machine, :reply)

    # One check: its name as `spec-lang test` prints it, and how to run it.
    Check = Data.define(:name, :kind, :run)

    # Every test and check of a program, in the order the printed files declare them.
    class Suite
      NO_DATA = -> { [] }
      # Turns one machine may take. The engine allows as many evaluation steps, and a turn is more than one of those,
      # so nothing it finishes stops here.
      TURNS = 20_000_000

      attr_reader :program, :checks, :config

      def initialize(program)
        @program = program
        @tests = {}
        @checks = []
        @ends = {}
        @running = []
        @config = Config.default
      end

      def configure(config) = @config = config

      def set(state, &value) = SetState.new(state:, value:)

      def put(state, &write) = Put.new(state:, write:)

      def after(test) = After.new(test:, over: nil)

      def join(test, &over) = After.new(test:, over:)

      def with(pretend, &args) = Answers.new(pretend:, args: args || NO_DATA)

      def does(&call) = Does.new(call:)

      def argument(name, type, default: nil, labels: 0) = Argument.new(name:, type_of: type, default:, labels:)

      def gives(&value) = Gives.new(value:)

      def refuses(name, &data) = Refuses.new(name:, data: data || NO_DATA)

      def test(name, body, params: [], given: [])
        @tests[name] = Test.new(name:, body:, params:, given:)
      end

      # A test without parameters is one check: its `@given` world, then its steps.
      def scenario(name) = add(name, :test) { outcome { end_of(name).last } }

      # What a property or a law is written with; the block gives [type, value] for each constant.
      def mentions(ints, texts, times: [], dates: [], urls: [], decimals: [], &consts)
        Mentions.new(ints:, texts:, times:, dates:, urls:, decimals:, consts: consts || NO_DATA)
      end

      # A test with parameters: `runs` runs with generated arguments.
      def property(name, mentions) = add(name, :property) { outcome { property_digest(@tests.fetch(name), mentions) } }

      # A `@cases` row on a fn: one call on a fresh machine.
      # `type` is the type of what it gives, where a value does not say it.
      def case(name, call, expected, type: nil)
        row(name) do |digest|
          Spec.on(machine) do
            got = Testing.attempt(&call)
            digest.reply(got, type)
            expect(got, expected, type)
          end
        end
      end

      # A `@cases` row on a test: one run of it with the row's arguments, read in its `@given` world.
      def case_of(name, test, args, expected, type: nil)
        row(name) do |digest|
          run = run_test(@tests.fetch(test), digest, &args)
          digest.reply(run.reply, type)
          Spec.on(run.machine) { expect(run.reply, expected, type) }
        end
      end

      def law(name, mentions, given: [])
        add(name, :law) { law_run(@program.laws.find { |law| law.name == name }, mentions, given).outcome }
      end

      # What run number `run` of a property or of a law over values draws for its parameters.
      def arguments(of, mentions, run)
        generator = Generator.new(Rng.new(Rng.seed_for(@config.seed, of.name, run)), mentions)
        Spec.on(machine) { of.params.map { |param| generator.draw(param.type, param.labels) } }
      end

      # A machine in the world that these items of a `@given` make, those of the test `of` or of a law.
      def begin_at(items, of = nil)
        at = machine
        install(at, items, [of])
        items.each do |item|
          case item
          when Answers then next
          when SetState then set_state(at, item)
          when Put then put_inside(at, item)
          when Does then Spec.on(at, &item.call)
          else start_from(at, item, parent_world(of, item.test))
          end
        end
        at
      rescue Ended
        raise
      rescue StandardError, SystemStackError => e
        raise Ended.new(Testing.code_of(e), e.message)
      end

      def machine = (@program.schedule ? Scheduler : Machine).new(@program, turns: TURNS)

      private

      def law_run(law, mentions, given)
        return ClaimRun.new(self, law, mentions) unless law.trace

        run = (@program.schedule ? ScheduledRun : LawRun).new(self, law, mentions, given)
        run.extend(Paired) if law.beside
        run.extend(Planned) if law.calls_out.any?
        run.extend(Owned) if @program.states.any?(&:ledger?)
        run.extend(Played) if @program.states.any?(&:device)
        run
      end

      def add(name, kind, &run) = @checks << Check.new(name:, kind:, run:)

      def row(name)
        add(name, :case) { outcome { Digest.new.tap { |digest| yield digest } } }
      end

      def expect(got, expected, type)
        raise CheckFailed, Spec.said("the case gave #{Spec.show(got, type)}") unless expected.meets?(got)
      end

      # The block gives the Digest of what a passing check saw.
      def outcome
        Outcome.pass(yield)
      rescue StandardError, SystemStackError => e
        Outcome.of(e)
      end

      # One run of a test, from its `@given` world, in which the block gives its arguments. Raises Ended when it reached
      # no end; a refusal is an end.
      def run_test(test, digest)
        at = begin_at(test.given, test.name)
        Spec.on(at) do
          values = guarded do
            args = yield
            draw_from(at, test, args) if @program.schedule
            bind(test, args)
          end
          digest.values(test.params, values)
          Testing.digest = digest
          reply = guarded { Testing.attempt { test.body.call(*values) } }
          digest.world(@program, at.world)
          Run.new(machine: at, reply:)
        end
      ensure
        Testing.digest = nil
      end

      # The chance of this run, and the order in which things come that wait together.
      def draw_from(at, test, args)
        shown = test.params.zip(args).map { |param, arg| arg.equal?(ABSENT) ? "_" : Spec.show(arg, param.type) }
        run = "#{test.name}(#{shown.join(", ")})"
        at.seed(Rng.seed_for(@config.seed, "#{run}#world", 0))
        at.order = Rng.new(Rng.seed_for(@config.seed, "#{run}#order", 0))
      end

      def bind(test, args)
        test.params.zip(args).each_with_object([]) { |(param, given), values| values << param.bind(given, values) }
      end

      def guarded
        yield
      rescue StandardError, SystemStackError => e
        raise Ended.new(Testing.code_of(e), e.message)
      end

      # A run no `@cases` row judges: nothing expected the refusal that ended its body.
      def run_through(test, args, digest)
        run = run_test(test, digest) { args }
        return run.machine.world unless run.reply.is_a?(Failure)

        raise Ended.new("F-TEST", Spec.said("this step was refused: #{Spec.show(run.reply)}"))
      end

      # The end world of a test without parameters and the digest of its run; run once and remembered, also when it
      # did not pass.
      def end_of(name)
        @ends[name] ||= begin
          digest = Digest.new
          [run_through(@tests.fetch(name), [], digest), digest]
        rescue Ended => e
          e
        end
        ended = @ends[name]
        raise ended if ended.is_a?(Ended)

        ended
      end

      # The pretends of a `@given`: those of the tests that it names, then its own in their place, each at its start.
      def install(at, items, met)
        items.grep(After) do |item|
          next if met.include?(item.test)

          met << item.test
          install(at, @tests.fetch(item.test).given, met)
        end
        items.grep(Answers) do |item|
          Spec.on(at) { at.install(@program.pretends.fetch(item.pretend), item.args.call) }
        end
      end

      def state_of(item) = @program.states.find { |state| state.name == item.state }

      def set_state(at, item)
        state = state_of(item)
        value = Spec.on(at) { item.value.call }
        state.type.check(value, "this `@given` value")
        at.world = at.world.with(state.member => value)
        at.placed(state) if @program.schedule
      end

      def put_inside(at, item)
        Spec.on(at, &item.write)
        at.placed(state_of(item)) if @program.schedule
      end

      def start_from(at, item, ended)
        if item.over then Spec.on(at) { item.over.call(ended) }
        elsif @program.schedule then at.go_on(ended)
        else at.world = ended
        end
      rescue Failure
        raise Ended.new("E-WORLD", "`#{item.test}` and an item of the `@given` before it leave different worlds")
      end

      def parent_world(name, parent)
        if @running.include?(parent) || parent == name
          raise Ended.new("E-TYPE-MISMATCH", "`@given` tests form a cycle")
        end
        unless @tests.fetch(parent).params.empty?
          raise Ended.new("E-TYPE-MISMATCH", "`@given` names a test with parameters; it has no one end world")
        end

        @running.push(name)
        begin
          end_of(parent).first
        rescue Ended => e
          raise Ended.new(e.code == "B-FOREIGN" ? "B-FOREIGN" : "F-BLOCKED", "blocked by #{parent}")
        ensure
          @running.pop
        end
      end

      def property_digest(test, mentions)
        digest = Digest.new
        stopped = Testing.heaviest(@config.runs) do |run|
          Testing.stopped { run_through(test, arguments(test, mentions, run), digest) }
        end
        raise stopped if stopped

        digest
      end
    end

    # The suite the printed check files add to.
    def self.suite(program = nil)
      @suite ||= Suite.new(program)
    end
  end
end
