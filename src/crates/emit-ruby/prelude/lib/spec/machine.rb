# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: one world, and the rules that move it.
# The same in every generated project; change the printer, not this file.

module Spec
  # The world of one run: every state's value, each handler's pretend state, and the real handlers and foreign
  # calls a library's runtime serves. Values are never changed in place, so a snapshot is a reference.
  class Machine
    attr_accessor :world
    attr_reader :program

    # `turns` is how many a program may take before it counts as one that does not end; an app has no such count.
    # Without a world it is the initial one, which is computed here: what that takes is not of the run.
    def initialize(program, world = nil, turns: nil)
      @program = program
      @turns = turns
      @taken = 0
      @served = {}
      @externs = {}
      Spec.on(self) do
        @answers, @handlers = program.initial_pretends
        @world = world || program.initial_world
      end
      @taken = 0
    end

    # Another that stands in the same world, with every turn still to take.
    def initialize_copy(source)
      super
      @taken = 0
    end

    # The world as the program sees it: without what is hidden.
    def seen
      @unseen ||= @program.states.select(&:hidden?).to_h { |state| [state.member, nil] }
      @unseen.empty? ? @world : @world.with(**@unseen)
    end

    # The time. Without a schedule nothing moves it.
    def now = 0

    # One turn of a `while`, or one call of a function that can call itself: only there can a program run for ever.
    def turn
      @taken += 1
      Spec.stop!("E-RUNTIME", "the evaluation budget ran out (a loop that does not end?)") if @taken == @turns
    end

    # A rule call is one atomic step: on any way out but a value, the world and the handlers go back to what
    # they were before the call, for a rule called inside a rule as well.
    def atomic
      world = @world
      handlers = @handlers
      marks = @served.transform_values(&:mark)
      yield
    rescue Exception # rubocop:disable Lint/RescueException -- restores, then raises it again
      @world = world
      @handlers = handlers
      marks&.each { |key, mark| @served.fetch(key).rewind(mark) }
      raise
    end

    # Makes a call of the rule that nobody wrote, a trace drew it. One that a `@pre` of the rule itself rules out is not
    # made: nil.
    def drawn(rule)
      @owing = rule.name
      yield
    rescue Unowed
      nil
    ensure
      @owing = nil
    end

    # Whether this is that call. It is asked once: a call that its body makes of the same rule is the body's.
    def owes?(name)
      return false unless @owing == name

      @owing = nil
      true
    end

    # A library's runtime does the real thing for a handler: `perform(op, args)`, `mark`, `rewind(mark)`.
    def serve(key, real) = @served[key] = real

    # A library's runtime implements foreign symbols: `"raylib#DrawCube" => callable`.
    def bind(externs) = @externs.merge!(externs)

    def effect(key, name, args)
      real = @served[key]
      return real.perform(name, args) if real

      handler = @program.handlers.fetch(key)
      pretend, told = @answers.fetch(handler.index)
      arm = pretend&.arms&.fetch(name, nil)
      unanswered(handler, name, pretend) if arm.nil?
      admit(handler.ops.fetch(name), name, args)
      reply, state = arm.call(*told, *@handlers.fetch(handler.index), *args)
      @handlers = put(@handlers, handler.index, state.freeze)
      reply
    end

    # Every argument of an operation, held against the claims of its parameter.
    def admit(operation, name, args)
      operation.params.zip(args) do |param, arg|
        param.type.check(arg, "argument `#{param.name}` of `#{name}`") if param.type.strict?
      end
    end

    # From here on this Pretend answers for its handler, told these arguments, at its starting state.
    def install(pretend, args)
      index = @program.handlers.fetch(pretend.handler).index
      told, state = pretend.start(args)
      @answers = put(@answers, index, [pretend, told, state])
      @handlers = put(@handlers, index, state)
    end

    # The handlers are as they were at the end of another run, `ended`, but for those of the numbers `own`, whose pretend a
    # `@given` names. False where something was told here too and says otherwise. `began`: a machine at its beginning.
    def take_over(ended, began, own)
      @program.handlers.each_value.all? do |handler|
        index = handler.index
        next true if own.include?(index)

        stands, left, first = [self, ended, began].map { |machine| machine.told_to(index) }
        next true if left == first || left == stands
        next false unless stands == first

        @answers = put(@answers, index, left.first)
        @handlers = put(@handlers, index, left.last)
      end
    end

    # The pretend that answers for the handler of this number, with what it was told and what it began with, and what it
    # holds. A record is as it began.
    def told_to(index)
      answers = @answers[index]
      pretend, _told, begins = answers
      holds = @handlers[index]
      [answers, pretend ? holds.each_index.map { |i| (pretend.records.include?(i) ? begins : holds)[i] }.freeze : holds]
    end

    def extern(symbol, decl, args)
      real = @externs[symbol]
      raise Blocked.new("B-FOREIGN", "reached #{decl}, which is foreign \"#{symbol}\": only a library's runtime runs it") if real.nil?

      real.call(*args)
    end

    private

    def put(all, index, item) = all.dup.tap { |copy| copy[index] = item }.freeze

    def unanswered(handler, name, pretend)
      Spec.stop!("E-UNSUPPORTED", "`#{handler.key}.#{name}`: #{pretend.name} has no arm for it") if pretend
      named = @program.pretends.values.select { |one| one.handler == handler.key }.map(&:name)
      Spec.stop!("E-UNSUPPORTED", "`#{handler.key}` has no pretend") if named.empty?
      Spec.stop!("E-NAME-AMBIG", "`#{handler.key}`: a test has to say who answers: #{named.join(", ")}")
    end
  end

  class << self
    # The machine every printed rule, state and effect uses. A runner installs one before calling the program.
    attr_accessor :machine

    def world = machine.world

    def world=(world)
      machine.world = world
    end

    def rule(&) = machine.atomic(&)

    # A library asks claims and defaults of values that it reads before there is a world: nobody counts those.
    def turn = machine&.turn

    def effect(key, name, *args) = machine.effect(key, name, args)

    def extern(symbol, decl, *args) = machine.extern(symbol, decl, args)

    # Runs the block on another machine, then comes back.
    def on(other)
      saved = machine
      self.machine = other
      yield
    ensure
      self.machine = saved
    end
  end

  # A guard: false, or a failure while evaluating it, refuses with the guard's error and its data.
  def self.guard(error, data = nil, types: [])
    held = begin
      yield
    rescue Failure
      false
    end
    fail!(error, *data&.call, types:) unless held
  end
end
