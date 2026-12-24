# frozen_string_literal: true

# The Ruby runtime of the `cli` library (libs/cli/real/ruby): the store of an app in which something waits.
# The same in every app that uses `cli`; change the library, not this file.

require_relative "../store/schema"

module Libs
  module Cli
    module Waits
      # What a store holds: the world, the lines that nobody has sent yet, and whether there was no store.
      Kept = Data.define(:world, :lines, :begins)

      # The app's states as in any store, then the kernel's under one key, with the lines, and for each task of which a
      # run lives the hash of what a pass over it evaluates by itself, and the first such run.
      class Form
        # The states of the kernel that move with the time: how late it is, when each timer is due next, and the count.
        MOVING = %w[now due_next counters].freeze
        # How long the store may be behind when nothing but the time changed: that will be done again, the same.
        BEHIND = 60_000_000_000
        LINES = Spec::Type.list(Spec::Type::TEXT)
        BEGUN = Spec::Type.tuple(Spec::Type::TEXT, Spec::Type::INT)

        # `tasks` is the hash of each task's body, by name.
        def initialize(program, app, tasks)
          @schema = Store::Schema.new(program, app)
          @plan = program.schedule
          @tasks = tasks
          @kernel = Store::Layout.new(program.states.select(&:hidden?).to_h { |state| [state.name.split(".").last, state] })
          @resting = @kernel.without(MOVING)
        end

        def initial = Kept.new(world: @schema.initial, lines: [], begins: true)

        def encode(kept) = write(kept, @kernel)

        # Whether the file needs what became of what it had: more than the time, or the time by much.
        def news?(old, new)
          return true if old.begins || time(new.world) - time(old.world) >= BEHIND

          before = beside(old)
          before.nil? || before != beside(new)
        end

        def decode(text)
          Store::Schema.reading do
            json = Store::Schema.members(text)
            kernel = json.fetch("kernel") { raise Store::OtherStates, "no state \"kernel\"" }
            Store::Codec.malformed("kernel") unless kernel.is_a?(Hash)
            # Before any state: the other version may have others.
            runs = begun(kernel.fetch("code", {}))
            said = kernel.fetch("lines") { Store::Codec.malformed("no lines") }
            own = json.except("kernel")
            waiting = kernel.except("lines", *("code" if @tasks.any?))
            @schema.layout.same_states(own.keys)
            @kernel.same_states(waiting.keys)
            world = @schema.initial.with(**@schema.layout.decode(own), **@kernel.decode(waiting))
            Store::Codec.malformed("code") unless runs == living(world)
            Kept.new(world: @schema.lawful(world), lines: Store::Codec.decode(LINES, said), begins: false)
          end
        end

        private

        # What a turn can change beside the time; nil for what the store cannot hold.
        def beside(kept)
          counters = @plan && kept.world.public_send(@plan.counters).with(commits: 0)
          [write(kept, @resting), counters]
        rescue Store::TooLarge
          nil
        end

        def time(world) = @plan ? world.public_send(@plan.now) : 0

        def write(kept, states)
          Store::Schema.document do |out|
            @schema.layout.encode(kept.world, out)
            out << ',"kernel":{'
            code(living(kept.world), out) if @tasks.any?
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
