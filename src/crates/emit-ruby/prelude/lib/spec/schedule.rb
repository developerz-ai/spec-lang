# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: a program in which something waits, falls due or runs in steps.
# The same in every generated project; change the printer, not this file.

require_relative "time"

module Spec
  # Which of the program's states, rules and fns are its clock, its queue and its runs. A state is named by its member of
  # the world, a rule and a fn by its whole name. `entry` gives the type of what a journal keeps, `durations` are the
  # lengths of time that the program is written with.
  Schedule = Data.define(
    :now, :counters, :ready, :take, :due, :set, :forget, :crash, :waits, :falls, :timers, :runs, :since, :entry, :durations
  ) do
    # The runs of a task, nil of any other rule.
    def runs_of(name) = runs.find { |run| run.task == name }

    def start?(name) = runs.any? { |run| run.start == name }
  end

  class Schedule
    # Whom an item of the queue calls. `given` says of each parameter whether the item has its argument; `event`, that the
    # item is a delivery and not a call that a run left behind.
    Wait = Data.define(:rule, :given, :event)

    # What falls due: number `of` of the timers, the deadline with the rule `of`, number `of` of the runs that sleep.
    Fall = Data.define(:kind, :of)

    # `fired` says when `rule` is due next.
    Timer = Data.define(:rule, :fired)

    # The runs of a task and the rules from a start to an end. `within` is how long an attempt may take and what happens
    # past it (:stop, :refuse, :report), or nil; `access` asks who may call it, or is nil.
    Runs = Data.define(:task, :runs, :start, :began, :noted, :note, :wake, :well, :failed, :within, :access)

    # `stays` gives what the state `since` holds when `state` is written from outside every rule.
    Since = Data.define(:state, :since, :stays)
  end

  # Which way a call to the outside is lost: core's `Leg`.
  module Leg
    extend Sum

    spec "Leg"
    Reply = variant("reply")
    Request = variant("request")
  end

  # A run that ended in failure: core's `Dead`.
  Dead = Data.define(:task, :key, :attempt, :error, :at) do
    extend Record

    spec("Dead") { [Type::TEXT, Type::TEXT, Type::INT, Type::TEXT, Type::TIME] }
  end

  class Callable
    # The arguments, each that is absent at its default.
    def fill(args)
      return args if args.none? { |arg| arg.equal?(ABSENT) }

      params.zip(args).each_with_object([]) do |(param, arg), all|
        all << (arg.equal?(ABSENT) ? param.default.call(*all) : arg)
      end
    end
  end

  # What a body asks of the machine it runs on.
  class << self
    # A call of a rule or a task from outside every rule: from a test, or as a step of a task.
    def call(rule, *args) = machine.call(rule, args)

    # A step of a task: done once, whatever interrupts the run.
    def step(site, &) = machine.step(site, &)

    # What a task reads itself: the same each time its body is run again.
    def look(site, &) = machine.look(site, &)

    def all(site, *branches) = machine.all(site, branches)

    def race(site, *branches, timeout: nil) = machine.race(site, branches, timeout)

    # A task called by a task: its steps are of the same run.
    def inline(task, *args) = machine.inline(task, args)

    def fresh_id = machine.fresh_id

    def random_int(range) = machine.random_int(range)

    def random_token = machine.random_token
  end
end
