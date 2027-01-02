# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: faults of tasks that nobody has to list.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # It is written down which call to the outside goes wrong: number `from` of the trace, and with `on` every later one.
    # `how` is nil when none does.
    class Plan
      # Of each call so far whether it can be lost.
      attr_reader :made

      def initialize(from, how, on)
        @from = from
        @how = how
        @on = on
        @made = []
      end

      def answer(_machine, fails, asked)
        number = @made.size
        @made << !fails.nil?
        return asked if asked

        hit = @on ? number >= @from : number == @from
        @how if hit && (fails || @how == :crash)
      end
    end

    # What makes a ScheduledRun ask its law of more than drawn traces, where a task of the law calls the outside: one call
    # that leads there is followed to its end, and again with one thing going wrong.
    module Planned
      # The calls that are tried, each from a start of its own. The first starts from the initial world.
      SCENES = 4
      # The calls to the outside of one scene that are made to go wrong.
      CALLS = 8
      # How much may happen after the call.
      FOLLOWED = 200

      # One trace: its scene, what goes wrong (Plan), and whether what started the run comes twice.
      Point = Data.define(:scene, :from, :how, :on, :twice) do
        def self.calm(scene) = new(scene:, from: 0, how: nil, on: false, twice: false)
      end

      private

      def count = super + points.size

      def judge(index)
        point = points[index - @config.traces] if index >= @config.traces
        return super if point.nil?

        walk, call = follow(point)
        # Not from the numbers of the scene, which drew the arguments of the call: these would be the same again.
        rng = Rng.new(Rng.seed_for(@config.seed, "#{@law.name}#asked", index))
        sets = Array.new(sets_of(@law)) { other_params(@law, walk, rng) }
        hand_on(call, sets.first) if call
        ask_with(LawRun::Runs.one(walk), sets)
      end

      def points = @points ||= Array.new(SCENES) { |scene| points_of(scene) }.flatten

      def points_of(scene)
        calm = Point.calm(scene)
        made = calls_of(calm)
        points = made.first(CALLS).each_with_index.flat_map do |can_fail, from|
          wrong = can_fail ? [[:replies, false], [:requests, false], [:replies, true]] : []
          wrong += [[:crash, false]] if @law.crash
          wrong.map { |how, on| calm.with(from:, how:, on:) }
        end
        made.empty? ? points : [*points, calm.with(twice: true)]
      end

      # Of each call to the outside of a scene whether it can be lost. A scene that cannot begin has none; the drawn traces
      # show why.
      def calls_of(point)
        follow(point).last
      rescue StandardError
        []
      end

      # The call of a scene and all that comes of it: the trace, the call, nil where only time starts a run, and `made` of
      # the plan.
      def follow(point)
        seed = Rng.seed_for(@config.seed, "#{@law.name}#fault", point.scene)
        @rng = Rng.new(seed)
        plan = Plan.new(point.from, point.how, point.on)
        machine = machine_at(seed, plan) { |at| reach_a_start(at) if point.scene.positive? }
        rules = callable(machine, @law.traced & @law.calls_out)
        call = Spec.on(machine) { random_event(machine, rules) } if rules.any?
        walk = followed(machine) { in_order(machine, @rng) { scene(machine, call, point.twice) } }
        [walk, call, plan.made]
      end

      def scene(machine, call, twice)
        call ? made(machine, call) : machine.next_due
        runs_end(machine)
        return unless twice

        if call && @program.schedule.runs_of(call.rule.name) then made(machine, call)
        else
          last = machine.trail.again.pop
          return if last.nil?

          machine.deliver(last)
        end
        runs_end(machine)
      end

      # What waits runs and what sleeps goes on at its time, until no run is left.
      def runs_end(machine)
        FOLLOWED.times do
          first = machine.ready.first
          if first then machine.perform(first)
          elsif machine.asleep? then machine.next_due
          else break
          end
        end
      end

      # The set takes what the call was given, each argument for the first parameter that is left and that it is a value of.
      def hand_on(call, set)
        left = call.rule.params.map(&:type).zip(call.args)
        Spec.on(@suite.machine) do
          params_besides_trace(@law).each_with_index do |param, at|
            fits = left.index { |type, value| Testing.fits?(value, type, param.type) }
            set[at] = left.delete_at(fits).last if fits
          end
        end
      end
    end

    # Whether a value that stands at the type `from` is one of the type `to`. A number does not say itself what it is.
    def self.fits?(value, from, to) = alike?(value, bare(from), bare(to)) && to.conforms?(value)

    # The type without its names, claims and bounds.
    def self.bare(type)
      case type.kind
      when :alias, :between, :sized then bare(type.of)
      when :where then bare(type.base)
      when :range then Type::INT
      when :record, :sum then type.plain
      else type
      end
    end

    def self.alike?(value, from, to)
      return false unless from.kind == to.kind

      each = ->(items, one, other) { items.all? { |item| alike?(item, bare(one), bare(other)) } }
      case to.kind
      when :option then value.equal?(NONE) || alike?(value.value, bare(from.of), bare(to.of))
      when :list, :set then each.call(value, from.of, to.of)
      when :map then each.call(value.keys, from.key, to.key) && each.call(value.values, from.of, to.of)
      when :tuple
        from.items.size == to.items.size &&
          value.each_with_index.all? { |item, at| alike?(item, bare(from.items[at]), bare(to.items[at])) }
      when :measured then from.unit == to.unit && alike?(value, bare(from.of), bare(to.of))
      when :record, :sum, :word, :decimal then from.equal?(to)
      else true
      end
    end
  end
end
