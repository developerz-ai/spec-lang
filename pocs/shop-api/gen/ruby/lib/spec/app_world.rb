# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: the world of an app in which something waits.
# The same in every generated project; change the printer, not this file.

require_relative "schedule"
require_relative "testing/rng"
require_relative "testing/scheduler"

module Spec
  # The time is the system's, chance too, and of what may run next the first does.
  class AppWorld < Testing::Scheduler
    # Which call to the outside it is, the same whenever this step of this run is asked again. `run` is the task, the run's own
    # key and the step, `parcels.bring/7/1.0.2`; `store` the number of the store: two may have a run of the same key.
    Key = Data.define(:run, :store)

    # A call to the outside that is out, or that nobody makes yet. `task` and `number` say which run; `step` is where in it;
    # `name` the operation, `http.call`; `by` the number of the process that makes it, or nil. `came` is the reply until the
    # run has taken it: `Ok` with the value, `:lost`, or nil.
    Outgoing = Data.define(:task, :number, :step, :name, :args, :by, :came) do
      def initialize(by: nil, came: nil, **) = super

      def of?(task, number) = self.task == task && self.number == number
    end

    # The calls to the outside, in the order in which the runs came to them.
    attr_accessor :calls

    def initialize(program, **)
      super
      @calls = []
    end

    # The world begins: whatever is in it is where it is since `time`, and no timer was due before.
    def start(time)
      # As many bits as a number of any JSON has.
      count(:seed) { Random.urandom(8).unpack1("Q") >> 11 }
      reach(time)
      @program.states.reject(&:hidden?).each { |state| placed(state) }
    end

    # `world` is from a store, which does not have what follows from the runs.
    def take_up(world)
      @world = world
      rule(@plan.index).call([]) if @plan.index
    end

    # The number that was drawn when this world began.
    def store = @world.public_send(@plan.counters).seed

    # It is `time`: nothing is due before.
    def reach(time) = rule(@plan.set).call([time])

    # When the next thing falls due, nil when nothing does.
    def falls_at = due.first&.at

    # Whether `move` would do something.
    def busy?(time) = runnable.any? || (falls_at || (time + 1)) <= time

    # Does the first thing that is ready (:ran), else the first that is due at `time` or before (:fell), or nothing (nil).
    def move(time)
      turn = runnable.first
      if turn
        perform(turn)
        return :ran
      end
      falls = due
      return if falls.empty? || falls.first.at > time

      first_due(falls)
      time_is_over(falls.first)
      :fell
    end

    # ---- calls to the outside ----

    # A pass over a run leaves of its calls those that it still waits for.
    def perform(turn)
      run = @plan.runs[turn.spec_tag - 1] unless turn.spec_tag.zero?
      return super if run&.said.nil?

      number, key = turn.spec_fields
      @asking = [run.task, number]
      @before = @calls
      @awaited = NOTHING
      super
      @calls = @calls.select { |call| !call.of?(*@asking) || awaited.calls.any? { |one| one.equal?(call) } }
      limit = awaited.until
      rule(run.sleep).call([key, Some.new(limit)]) if limit && run.sleep && holds?(run.task, number)
    end

    # The first time the call is written down, and the pass ends where it stands. With its reply that is what the step gave.
    def ask(site, &)
      path = [*@strand.path, @strand.reach]
      kept(path) do
        call = @calls.find { |one| one.of?(*@asking) && one.step == path }
        next note(path, site, call.came == :lost ? lost(*catch(:asked, &)) : call.came) if call&.came

        if call.nil?
          may_step
          name, args, = catch(:asked, &)
          task, number = @asking
          @calls += [call = Outgoing.new(task:, number:, step: path, name:, args:)]
        end
        @awaited = awaited.with(calls: [*awaited.calls, call])
        throw :paused, (@before.include?(call) ? :away : :asked)
      end
    end

    def effect(key, name, args)
      operation = @program.handlers.fetch(key).ops[name]
      return super unless operation&.kind == :task

      admit(operation, name, args)
      throw :asked, ["#{key.split(".").last}.#{name}", args, operation.fails]
    end

    # The key of the call's run, as `tasks.dead` has it.
    def said(call)
      run, record = run_of(call)
      fn(run.said).call([record.key])
    end

    # The reply to a call: its run sleeps no more.
    def arrive(call, came)
      @calls = @calls.map { |one| one.equal?(call) ? call.with(came:) : one }
      run, record = run_of(call)
      rule(run.sleep).call([record.key, NONE]) if run.sleep
    end

    private

    def lost(name, _, fails)
      Spec.stop!("E-CLAIM", "`#{name}` gave no value, and says no error for that") if fails.nil?
      Err.new(Failure.new(fails))
    end

    # What may run now: a run whose calls are out, and none has a reply, would come to nothing new.
    def runnable
      return ready if @calls.empty?

      ready.reject { |turn| !turn.spec_tag.zero? && holds?(@plan.runs.fetch(turn.spec_tag - 1).task, turn.spec_fields.first) }
    end

    def holds?(task, number)
      own = @calls.select { |call| call.of?(task, number) }
      own.any? && own.none?(&:came)
    end

    # A run slept until its `race` was over: it is looked at though its calls are still out.
    def time_is_over(due)
      return unless due.fall.kind == :wake && @calls.any?

      task = @plan.runs.fetch(due.fall.of).task
      # Both have the number of the run and then its key, which is the number again only where the task has none.
      number = due.fields.first
      woken = ready.find { |turn| turn.spec_tag == due.fall.of + 1 && turn.spec_fields.first == number }
      perform(woken) if woken && holds?(task, number)
    end

    def run_of(call)
      run = @plan.runs_of(call.task)
      [run, @world.public_send(run.runs).to_a.map(&:last).find { |record| record.number == call.number }]
    end

    def two_words = Random.urandom(16).unpack1("H*").to_i(16)
  end
end
