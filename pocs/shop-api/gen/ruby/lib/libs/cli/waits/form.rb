# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the store of an app in which something waits.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "../store/journal"
require_relative "../store/schema"

module Libs
  module Cli
    module Waits
      # What a store holds: the world, the calls to the outside that are out, the lines that nobody has sent yet, and
      # whether there was no store.
      Kept = Data.define(:world, :calls, :lines, :begins)

      # The app's states as in any store, then the kernel's under one key, with the lines, and for each task of which a
      # run lives the hash of what a pass over it evaluates by itself, and the first such run. One that stays though
      # nothing waits in it has a store like any other.
      class Form
        # The states of the kernel that move with the time: how late it is, when each timer is due next, and the count.
        MOVING = %w[now due_next counters].freeze
        # How long the store may be behind when nothing but the time changed: that will be done again, the same.
        BEHIND = 60_000_000_000
        LINES = Spec::Type.list(Spec::Type::TEXT)
        BEGUN = Spec::Type.tuple(Spec::Type::TEXT, Spec::Type::INT)

        RUN = Spec::Type.tuple(Spec::Type::TEXT, Spec::Type::INT)
        MAKER = Spec::Type.option(Spec::Type::INT)

        # `tasks` is the hash of each task's body, by name; `asks` whether they ask somebody outside, `sites` and `errors`
        # what a journal is read by, `waits` whether something in the app does.
        def initialize(program, app, tasks, waits:, asks:, sites:, errors:)
          @program = program
          @asks = asks
          @schema = Store::Schema.new(program, app)
          @plan = program.schedule if waits
          @tasks = tasks
          Store::Codec.journal = Store::Journal.new(@plan.entry.call, sites, errors) if @plan && tasks.any?
          kept = program.states.select { |state| state.hidden? && !state.follows? }
          @kernel = Store::Layout.new(kept.to_h { |state| [state.name.split(".").last, state] })
          @resting = @kernel.without(MOVING)
        end

        def waits? = !@plan.nil?

        def initial = Kept.new(world: @schema.initial, calls: [], lines: [], begins: true)

        def encode(kept) = write(kept, @kernel)

        # Whether what became of it is to be kept: more than the time, or the time by much. The lines are, also where the
        # file has none.
        def news?(old, new)
          return true if old.begins || old.lines != new.lines || time(new.world) - time(old.world) >= BEHIND

          before = beside(old)
          before.nil? || before != beside(new)
        end

        def decode(text)
          Store::Schema.reading do
            next Kept.new(world: @schema.decode(text), calls: [], lines: [], begins: false) unless waits?

            json = Store::Schema.members(text)
            # The version that wrote it had nothing that waits: that begins now, as in a new store.
            next initial.with(world: @schema.decode(text)) unless json.key?("kernel")

            kernel = json["kernel"]
            Store::Codec.malformed("kernel") unless kernel.is_a?(Hash)
            # Before any state: the other version may have others.
            runs = begun(kernel.fetch("code", {}))
            said = kernel.fetch("lines") { Store::Codec.malformed("no lines") }
            own = json.except("kernel")
            calls = @asks ? decode_calls(kernel["calls"]) : []
            waiting = kernel.except("lines", *("code" if @tasks.any?), *("calls" if @asks))
            @schema.layout.same_states(own.keys)
            @kernel.same_states(waiting.keys)
            world = @schema.initial.with(**@schema.layout.decode(own), **@kernel.decode(waiting))
            Store::Codec.malformed("code") unless runs == living(world)
            Store::Codec.malformed("a call of no run") unless calls.all? { |call| lives?(world, call) }
            lines = Store::Codec.decode(LINES, said)
            Kept.new(world: again(@schema.lawful(world)), calls:, lines:, begins: false)
          end
        end

        private

        # `world` as it comes from a store, with what follows from its runs.
        def again(world)
          machine = Spec::AppWorld.new(@program)
          Spec.on(machine) { machine.take_up(world) }
          machine.world
        end

        # What a turn can change beside the time; nil for what the store cannot hold.
        def beside(kept)
          counters = @plan && kept.world.public_send(@plan.counters).with(commits: 0)
          [write(kept, @resting), counters]
        rescue Store::TooLarge
          nil
        end

        def time(world) = @plan ? world.public_send(@plan.now) : 0

        def write(kept, states)
          return @schema.encode(kept.world) unless waits?

          Store::Schema.document do |out|
            @schema.layout.encode(kept.world, out)
            out << ',"kernel":{'
            code(living(kept.world), out) if @tasks.any?
            calls(kept.calls, out) if @asks
            out << '"lines":'
            Store::Codec.encode(LINES, kept.lines, out)
            states.encode(kept.world, out)
            out << "}"
          end
        end

        def code(runs, out)
          out << '"code":{'
          runs.each_with_index do |(task, number), index|
            out << "," unless index.zero?
            Store::Codec.quote(task, out)
            out << ":"
            Store::Codec.encode(BEGUN, Spec::Tuple.new([@tasks.fetch(task), number]), out)
          end
          out << "},"
        end

        # `{"run":["parcels.bring",4],"step":[1],"call":"http.call","args":{"url":"/"},"by":null}`, one after the other.
        def calls(calls, out)
          out << '"calls":['
          calls.each_with_index do |call, index|
            out << (index.zero? ? '{"run":' : ',{"run":')
            Store::Codec.encode(RUN, Spec::Tuple.new([call.task, call.number]), out)
            Store::Codec.encode(Store::Journal::STEP, call.step, out << ',"step":')
            Store::Codec.quote(call.name, out << ',"call":')
            out << ',"args":{'
            params(call.name).zip(call.args).each_with_index do |(param, arg), place|
              out << "," unless place.zero?
              Store::Codec.quote(param.name, out)
              Store::Codec.encode(param.type, arg, out << ":")
            end
            Store::Codec.encode(MAKER, call.by.nil? ? Spec::NONE : Spec::Some.new(call.by), out << '},"by":')
            out << "}"
          end
          out << "],"
        end

        def decode_calls(json)
          Store::Codec.malformed("calls") unless json.is_a?(Array)
          json.map do |call|
            Store::Codec.malformed("a call") unless call.is_a?(Hash) && call.keys.sort == %w[args by call run step]
            task, number = Store::Codec.decode(RUN, call["run"]).to_a
            by = Store::Codec.decode(MAKER, call["by"])
            params = params(call["call"]) or Store::Codec.malformed("a call that no task makes")
            Spec::AppWorld::Outgoing.new(
              task:, number:, step: Store::Codec.decode(Store::Journal::STEP, call["step"]), name: call["call"],
              args: arguments(params, call["args"]), by: (by.value unless by.equal?(Spec::NONE))
            )
          end
        end

        def arguments(params, json)
          Store::Codec.malformed("arguments") unless json.is_a?(Hash) && json.size == params.size
          params.map do |param|
            Store::Codec.decode(param.type, json.fetch(param.name) { Store::Codec.malformed("arguments") })
          end
        end

        # The parameters of the operation `http.call`, nil when no task makes it.
        def params(name)
          @operations ||= @program.handlers.values.flat_map { |handler|
            tasks = handler.ops.select { |_, operation| operation.kind == :task }
            tasks.map { |own, operation| ["#{handler.key.split(".").last}.#{own}", operation.params] }
          }.to_h
          @operations[name]
        end

        def lives?(world, call)
          run = @plan.runs_of(call.task) or return false
          world.public_send(run.runs).to_a.any? { |_, record| record.number == call.number && ending(record) == "Live" }
        end

        # By task, in the order of the program, the first run that lives: only such a one needs the body it began with.
        def living(world)
          return {} if @plan.nil?

          @plan.runs.filter_map { |run|
            live = world.public_send(run.runs).to_a.map(&:last).select { |record| ending(record) == "Live" }
            [run.task, live.map(&:number).min] unless live.empty?
          }.to_h
        end

        # A field called `end` may have another name in Ruby.
        def ending(record)
          _, member, = record.class.fields.find { |name, _, _| name == "end" }
          record.public_send(member).variant_name
        end

        # `{"parcels.bring":["9f3c0a71d25be846",3]}`: the runs by task, each begun by this version of the program.
        def begun(code)
          Store::Codec.malformed("code") unless code.is_a?(Hash)
          runs = code.transform_values { |of| Store::Codec.decode(BEGUN, of).to_a }
          other, (_, number) = runs.find { |task, (body, _)| @tasks[task] != body }
          return runs.transform_values(&:last) if other.nil?

          raise Store::OtherBody,
                "run #{number} of \"#{other}\" was begun by another version of this program, which can finish it"
        end
      end
    end
  end
end
