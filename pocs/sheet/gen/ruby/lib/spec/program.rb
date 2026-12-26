# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: the program as data.
# The same in every generated project; change the printer, not this file.

module Spec
  # The argument a caller leaves out: the declaration's own default applies.
  ABSENT = Object.new.freeze

  # Keyword arguments without the absent ones.
  def self.given(**args) = args.reject { |_, value| value.equal?(ABSENT) }

  # A parameter of a rule, a fn, a law, a test or a handler operation. `type` is its declared type; an optional
  # one has a default in the declaration.
  class Param
    # `default` takes the arguments before it. Only where a machine calls without one it is here.
    # `labels`: who may see it (values.rb).
    # `owned`: the state with the values that it can be given, of a parameter `own T`.
    attr_reader :name, :default, :labels, :owned

    def initialize(name, type, optional: false, default: nil, labels: 0, owned: nil)
      @name = name
      @owned = owned
      @labels = labels
      @type_of = type
      @optional = optional
      @default = default
    end

    def type = @type ||= @type_of.call

    def optional? = @optional

    # The arguments, each that is absent at its default. `before` are those that stand before the first of them.
    def self.fill(params, args, before = [])
      params.each_with_index.with_object(before.dup) { |(param, at), all|
        arg = args.fetch(at, ABSENT)
        all << (arg.equal?(ABSENT) ? param.default.call(*all) : arg)
      }.drop(before.size)
    end
  end

  # A rule or a fn as a library's runtime and the trace generator see it. `call` takes every argument, in order.
  class Callable
    # `writes` names every state a call can write, itself or through a rule it calls. `on_behalf` names the rule that this
    # one calls for whoever its first parameter is: a trace shows a call of that, by the other arguments.
    attr_reader :id, :name, :params, :triggers, :why, :writes, :extern, :on_behalf

    def initialize(
      id, name, params, body, short: nil, result: nil, triggers: [], why: nil, writes: [], extern: nil, on_behalf: nil
    )
      @id = id
      @name = name
      @short = short
      @params = params
      @body = body
      @result = result
      @triggers = triggers
      @why = why
      @writes = writes
      @extern = extern
      @on_behalf = on_behalf
    end

    def call(args) = @body.call(args)

    # The declared result type, or nil for `()`.
    def result = @result&.call

    def param_names = @param_names ||= params.map(&:name)

    def param_types = @param_types ||= params.map(&:type)

    # `board.add`: the last part of its module, then its name, as a trace shows a call. Of a member, `board.Board.put`,
    # the program says it.
    def short = @short ||= name.split(".").last(2).join(".")

    def trigger(name) = triggers.find { |note| note.name == name }
  end

  class Rule < Callable; end
  class Fn < Callable; end

  # A law: a Bool over a trace and its other parameters; `trace` says which one that is, `nil` when it is over values
  # alone. The compiler says what its form decides: `whole_decides` when a
  # trace it holds of is one it holds of every prefix of; `starts_under`, the laws whose `false` keeps a trace of it from
  # starting in a drawn world, itself among them when it is assumed there; `binds_stored` when a stored world must meet
  # it.
  #
  # Of a program with a Schedule also: `fires`, the timers that fire in its trace; `timed`, whether time passes there;
  # `prompt`, whether only while nothing waits; `crash`, whether it names a crash; `caused`, what a step of it can be of; `calls_out`, the rules it names that lead to
  # a call to the outside.
  #
  # `things`: what its rules are about, by the types of their parameters that key a state (Thing).
  #
  # `ahead`: it asks what comes after the last step of its trace, no further than `horizon` when that is there.
  Law = Data.define(
    :name, :params, :trace, :traced, :start, :whole_decides, :starts_under, :binds_stored, :body, :beside, :fires, :timed,
    :prompt, :crash, :caused, :calls_out, :ahead, :horizon, :things
  ) do
    def initialize(
      beside: nil, fires: [], timed: false, prompt: false, crash: false, caused: [], calls_out: [], ahead: false,
      horizon: nil, things: [], **
    ) = super
  end

  # Things of one type: the states they key, and where a rule is given one, each its name and the number of the parameter.
  Thing = Data.define(:states, :params)

  # One state: its place in the world, declared type and initial value. The program itself does not see a hidden one.
  # `device` names the registers of a device that can be read. One that `follows` from others is in no store.
  class State
    attr_reader :name, :member, :labels, :device

    def initialize(name, member, type, init, hidden: false, follows: false, ledger: false, device: nil, labels: 0)
      @name = name
      @ledger = ledger
      @device = device
      @labels = labels
      @member = member
      @type_of = type
      @init = init
      @hidden = hidden
      @follows = follows
    end

    def hidden? = @hidden

    def follows? = @follows

    # It holds the values of a type that somebody owns. A law asks for them, and the program says nothing of them.
    def ledger? = @ledger

    # The program has written it down. Only such a one is drawn, or shown by a check.
    def declared? = !(@hidden || @ledger || @device)

    def type = @type ||= @type_of.call

    def initial = @init.call
  end

  # A handler of a library or a module: a group of operations (`out.line`). `pretend` names what answers in a test that
  # names none (nil: nothing does).
  Handler = Data.define(:key, :index, :pretend, :ops)

  # One operation: who may use it (:rule, :fn, :test or :task), its parameters, and what a call fails with whose answer
  # was lost (nil: none is).
  Operation = Data.define(:kind, :params, :fails)

  # What answers for a handler in tests. `config` is what it is told, `state` what it keeps, both Params with their
  # defaults; an arm takes the one, the other and an operation's arguments, and gives [reply, state].
  # `records`: the numbers of the states that only the test reads; they begin anew where a test starts from another.
  Pretend = Data.define(:name, :handler, :config, :state, :records, :arms) do
    # What it was told, and its starting state.
    def start(args)
      told = bound(config, args, [])
      [told, bound(state, [], told)]
    end

    private

    def bound(params, args, before)
      values = Param.fill(params, args, before)
      params.zip(values) { |param, value| param.type.check(value, "argument `#{param.name}`") if param.type.strict? }
      values.freeze
    end
  end

  # A library's note or trigger with its arguments by parameter name: `bin("todo")`, `tick(60Hz)`.
  Note = Data.define(:library, :name, :args) do
    def [](param) = args.fetch(param)
  end

  # `60Hz` and `file(".todo.json")` as note arguments.
  Quantity = Data.define(:value, :unit)
  Choice = Data.define(:name, :args)

  # What has a label, itself or in a part of it: a library writes it into the store and nowhere else. `world` says whether
  # a state that the app stores has one, `calls` of a rule by its name the parameters, and `reply` for what it gives.
  Hidden = Data.define(:world, :calls)

  # One `app`: what a library's runtime reads. `stored` names the states it stores between its runs, each with its key
  # in a store. Of the one that `lib/app.rb` runs, `executable` is the file that somebody starts, "book-shelf", and
  # `variables` what the names of its environment variables begin with, "BOOK_SHELF". `wanted` has of a rule that somebody
  # calls by words, by its name, what is said of a wrong one for a parameter: "Price, such as 2.50EUR".
  App = Data.define(:name, :qualified, :target, :shape, :notes, :params, :rules, :stored, :hidden,
                    :executable, :variables, :wanted) do
    def initialize(hidden: Hidden.new(world: false, calls: {}), executable: nil, variables: nil, wanted: {}, **) = super

    def note(name) = notes.find { |note| note.name == name }
  end

  # Every declaration a runtime may need by name. Built once by the printed `lib/program.rb`.
  class Program
    attr_reader :states, :rules, :fns, :laws, :handlers, :pretends, :apps

    # What waits and falls due (Spec::Schedule), nil in a program where nothing does.
    attr_accessor :schedule

    def initialize
      @states = []
      @rules = {}
      @fns = {}
      @laws = []
      @handlers = {}
      @pretends = {}
      @apps = {}
      yield self
    end

    def state(name, member, type, init, **) = @states << State.new(name, member, type, init, **)

    def rule(name, params, body, **) = @rules[name] = Rule.new(@rules.size, name, params, body, **)

    def fn(name, params, body, **) = @fns[name] = Fn.new(@fns.size, name, params, body, **)

    def law(name, params, body, **) = @laws << Law.new(name:, params:, body:, **)

    # `ops` is name => Operation.
    def handler(key, pretend: nil, ops: {})
      @handlers[key] = Handler.new(key:, index: @handlers.size, pretend:, ops:)
    end

    # `handler` is the key of what it answers for, `arms` is name => lambda.
    def pretend(name, handler, config: [], state: [], records: [], arms: {})
      @pretends[name] = Pretend.new(name:, handler:, config:, state:, records:, arms:)
    end

    def app(name, **) = @apps[name] = App.new(name:, **)

    def hidden(calls, world:) = Hidden.new(world:, calls:)

    def param(name, type, **) = Param.new(name, type, **)

    def note(library, name, **args) = Note.new(library:, name:, args: args.transform_keys(&:to_s))

    def operation(kind, params = [], fails: nil) = Operation.new(kind:, params:, fails:)

    # The world's class: one member per state, in declaration order.
    def world_class
      @world_class ||= begin
        all = states
        Data.define(*states.map(&:member)) { define_singleton_method(:states) { all } }
      end
    end

    # The world as a trace has it: with the time at which it came to be, and its number there. Two that hold the same are
    # equal whenever they came.
    def moment(world, at, index) = moment_class.new(spec_at: at, spec_index: index, **world.to_h)

    # Every state at its initial value, each checked against its type. Remembered: values never change in place.
    def initial_world
      @initial_world ||= begin
        world = world_class.new(*states.map(&:initial))
        states.each { |s| s.type.check(world.public_send(s.member), "the initial value of #{s.name}") if s.type.strict? }
        world
      end
    end

    # For each handler what answers when a test names nothing, as [Pretend, what it was told]; and the state of each.
    def initial_pretends
      @initial_pretends ||= begin
        own = handlers.values.map { |handler| pretends[handler.pretend] }
        told, states = own.map { |pretend| pretend ? pretend.start([]) : [[], []] }.transpose
        [own.zip(told || [], states || []).freeze, (states || []).freeze]
      end
    end

    private

    def moment_class
      @moment_class ||= Class.new(world_class) do
        attr_reader :spec_at, :spec_index

        def initialize(spec_at:, spec_index:, **)
          @spec_at = spec_at
          @spec_index = spec_index
          super(**)
        end
      end
    end
  end
end
