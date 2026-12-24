# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: runs of tasks.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # A pass runs the body of a task from its beginning. A step that is in the journal of the run is not done again: it
    # gives what it gave. So a run goes on from wherever a pass stopped.
    module Passes
      # Where a pass is: in one branch of a body. `path` is the way there, the number of a step and of a branch for each
      # block around it; `left`, how many new steps the branch may still make, nil for any.
      Strand = Struct.new(:run, :key, :path, :left, :steps, :looks) do
        def self.at(run, key, path, left) = new(run, key, path, left, 0, 0)

        # The branch of the block with this number.
        def into(number, branch, left) = Strand.at(run, key, [*path, number, branch], left)

        # The number of the step that the body has reached.
        def reach = (self.steps += 1) - 1
      end

      # Where every open branch of a pass waits: for which runs, and until when at most, or nil.
      Held = Data.define(:on, :until) do
        def self.of(all, limit) = new(on: all.flat_map(&:on), until: [*all.map(&:until), limit].compact.min)
      end

      # The run whose end a test waits for: that of its own call, `direct`, or one that was under way.
      Awaited = Struct.new(:run, :key, :direct, :end) do
        def of?(run, key) = self.run == run && self.key == key
      end

      # ---- what a body asks ----

      def step(site)
        path = [*@strand.path, @strand.reach]
        kept(path) do
          may_step
          @strand.left &&= 0
          note(path, site, answer { yield })
        end
      end

      # What that run came to. Until it has ended, the pass ends here.
      def await(site, task)
        path = [*@strand.path, @strand.reach]
        entry = noted(path)
        if entry.nil?
          may_step
          @strand.left &&= 0
          entry = entry_of(site, task, answer { yield })
          rule(@strand.run.note).call([@strand.key, path, entry])
        end
        throw :paused, Held.new(on: [entry.spec_fields.last], until: nil) unless entry.spec_tag == site
        unwrap(entry.spec_fields.first)
      end

      def run_facts = fn(@strand.run.facts).call([@strand.key])

      # Who may call a task is asked before there is a run.
      def look(site)
        return yield if @strand.nil?

        path = [*@strand.path, -(@strand.looks += 1)]
        kept(path) { note(path, site, answer { yield }) }
      end

      # The tuple of what the branches give, or the failure of the first of them that failed.
      def all(site, branches)
        block(site, branches, nil) do |ends|
          failed = ends.find { |one| one.is_a?(Err) }
          failed || (Ok.new(Tuple.new(ends.map(&:value))) if ends.all?)
        end
      end

      # What the first branch gives that ends well; past the timeout nobody waits any more.
      def race(site, branches, timeout)
        block(site, branches, timeout) do |ends, late|
          ends.find { |one| one.is_a?(Ok) } || (ends.first if ends.all?) ||
            (Err.new(Failure.new("Timeout")) if late)
        end
      end

      def inline(name, args)
        outer = @strand
        on(outer.into(outer.reach, 0, outer.left)) do
          rule(name).call(args)
        ensure
          outer.left = @strand.left
        end
      end

      # ---- runs ----

      # Goes on with a run: to the end of its attempt in a test, to its next new step in a trace.
      def advance_run(run, key)
        args, given = pass(run, key, @trail && 1)
        return if given.nil?
        # The attempt that a test called, and that had to wait. Nothing follows it, and nobody but the test hears of it.
        return over(run, key, given, true) if @awaited&.direct && @awaited.of?(run, key)
        return unless over(run, key, given, false)

        committed
        happened(rule(run.task), args, given)
      end

      # A test calls a task: one attempt, to its end, or what the run of its key comes to when that is under way.
      def direct(run, args)
        args = rule(run.task).fill(args)
        run.access&.call(*args)
        started = rule(run.start).call(args)
        of = started.spec_fields.first
        return of if started.variant_name == "Known"

        began = started.variant_name == "Began"
        given = pass(run, of, nil)&.last if began
        return await_end(Awaited.new(run, of, began)) if given.nil?

        over(run, of, given, true)
        unwrap(given)
      end

      private

      def on(strand)
        outer = @strand
        @strand = strand
        yield
      ensure
        @strand = outer
      end

      # All that waits runs, and when nothing does the first thing that is due happens, until the run has ended.
      def await_end(awaited)
        @awaited = awaited
        loop do
          settle
          break unwrap(awaited.end) if awaited.end

          Spec.stop!("E-RUNTIME", "a run that nothing ends") if due.empty?
          next_due
        end
      ensure
        @awaited = nil
      end

      # The arguments of the run and how its attempt ended; nil when it wants another step, or waits.
      def pass(run, key, left)
        record = @world.public_send(run.runs).fetch(key, nil)
        return if record.nil?

        rule(run.began).call([key]) if record.began.equal?(NONE)
        args = args_of(run, record)
        held = catch(:paused) do
          given = on(Strand.at(run, key, [], left)) { catch(:over) { answer { rule(run.task).call(args) } } }
          return [args, given]
        end
        hold(run, key, held) if held
        nil
      end

      # The run waits for others, unless nothing is left that could end one of them.
      def hold(run, key, held)
        return unless rule(run.hold).call([key, held.on, held.until ? Some.new(held.until) : NONE])

        what = "a run of `#{rule(run.task).short}` waits for one that waits for it, and nothing is left to end either"
        raise Blocked.new("F-BLOCKED", what)
      end

      # A run keeps the arguments of its task as one value.
      def args_of(run, record)
        case rule(run.task).params.size
        when 0 then []
        when 1 then [record.args]
        else record.args.to_a
        end
      end

      # Whether the run ended with this end of an attempt.
      def over(run, key, given, direct)
        return false unless ended?(run, key, given, direct)

        rule(run.ended).call([key, given]) if run.ended
        @awaited.end = given if @awaited&.of?(run, key)
        true
      end

      def ended?(run, key, given, direct)
        if given.is_a?(Ok)
          rule(run.well).call([key, given.value])
          return true
        end

        shown = Spec.show(given.error).delete_prefix("fail ")
        rule(run.failed).call([key, given.error.name, shown, direct])
      end

      # ---- the journal ----

      # What the journal has at the path, else what the block does.
      def kept(path)
        entry = noted(path)
        unwrap(entry ? entry.spec_fields.first : yield)
      end

      def noted(path)
        found = fn(@strand.run.noted).call([@strand.key, path])
        found.value unless found.equal?(NONE)
      end

      # Notes what a site gave, and gives it.
      def note(path, site, given)
        rule(@strand.run.note).call([@strand.key, path, @plan.entry.call.variants.fetch(site).new(given)])
        given
      end

      # What the journal has at a call of the task: what its run gave, or that this one waits for it.
      def entry_of(site, task, given)
        if given.is_a?(Ok)
          started = given.value
          of = started.spec_fields.first
          return fn(@plan.runs_of(task).waits).call([site, of]) unless started.variant_name == "Known"

          given = Ok.new(of)
        end
        @plan.entry.call.variants.fetch(site).new(given)
      end

      # Ends the pass where it may make no new step here.
      def may_step
        throw :paused if @strand.left&.zero?
        limit, past = @strand.run.within
        return if limit.nil? || past == :report

        began = @world.public_send(@strand.run.runs).fetch(@strand.key).began
        return if now - began.value <= limit

        throw :over, past == :stop ? Ok.new(nil) : Err.new(Failure.new("Overrun"))
      end

      # Every branch as far as it gets, then one new step, and again, until the ends of the branches decide. The Ruby
      # block gives what the block came to, or nil; it takes the ends, nil for a branch that has none, and whether the
      # timeout is over. Where every open branch waits for a run, so does the block.
      def block(site, branches, timeout)
        number = @strand.reach
        path = [*@strand.path, number]
        kept(path) do
          began = since(path)
          limit = began + timeout if timeout
          loop do
            reached = branches.each_with_index.map { |body, index| branch(number, index, body, 0) }
            decided = yield reached.map { |one| one unless one.is_a?(Held) }, limit && now >= limit
            break note(path, site, decided) if decided

            open = reached.each_index.select { |index| reached[index].nil? }
            throw :paused, Held.of(reached.grep(Held), limit) if open.empty?
            may_step
            index = open[pick(open.size)]
            branch(number, index, branches[index], 1)
            @strand.left &&= 0
          end
        end
      end

      # One branch as far as it gets with `left` new steps: how it ended, for whom it waits (Held), or nil.
      def branch(number, index, body, left)
        catch(:paused) do
          return on(@strand.into(number, index, left)) { answer(&body) }
        end
      end

      # When the block at the path began: now, the first time.
      def since(path)
        path = [*path, -1]
        found = noted(path)
        return found.spec_fields.first if found

        rule(@strand.run.note).call([@strand.key, path, @plan.entry.call.variants.last.new(now)])
        now
      end
    end
  end
end
