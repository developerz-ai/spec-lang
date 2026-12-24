# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: declared types as values.
# The same in every generated project; change the printer, not this file.

module Spec
  # A declared type: what a value is checked against (`check`), what a generator draws from and what a library's
  # runtime reads to parse an argument or keep a store. Record classes and sum modules answer the same questions
  # (spec/values.rb). Types are made once and compared by identity.
  class Type
    attr_reader :kind

    def initialize(kind) = @kind = kind

    # Whether a value of the right shape can still be outside the type: a range or a claim somewhere inside.
    def strict? = false

    # Whether a value of the type can hold one of a type that holds itself, so a generator must know when to stop.
    def holds_recursive? = false

    # nil when the value is of the type, else why it is not.
    def reject(_value) = nil

    # The type that says how a value of this one is shown; nil where the value says it all itself, as an `Int` and a
    # `Text` do, and whatever has fields, which knows their types.
    def shown
      return @shown if defined?(@shown)

      @shown = nil # what holds itself adds nothing on the way round
      @shown = parts.any?(&:shown) ? self : nil
    end

    # The types of what is inside a value that does not know them itself.
    def parts = []

    # A number or a text of the type as source.
    def write(value) = Spec.write(value)

    # The value, or E-CLAIM: a value outside its type reached a place of that type.
    def check(value, what = "a value")
      reason = reject(value)
      Spec.stop!("E-CLAIM", "#{what}: #{Spec.said(reason)}") if reason
      value
    end

    def conforms?(value) = reject(value).nil?

    # `Bool`, `Int`, `Text`, `()`.
    class Base < Type
      def initialize(kind, name, ruby)
        super(kind)
        @name = name
        @ruby = ruby
      end

      # `Int`, without the article of a message.
      def name = @name.sub(/\Aan? /, "")

      def reject(value) = @ruby.any? { |c| c === value } ? nil : "#{Spec.show(value)} is not #{@name}"
    end

    UNIT = Base.new(:unit, "()", [nil])
    BOOL = Base.new(:bool, "a Bool", [true, false])
    INT = Base.new(:int, "an Int", [->(value) { Integer === value && Ints.fits?(value) }])
    TEXT = Base.new(:text, "Text", [String])

    # `lo..=hi` or `lo..<hi` as a type.
    class Range < Type
      attr_reader :lo, :hi, :inclusive

      def initialize(lo, hi, inclusive)
        super(:range)
        @lo = lo
        @hi = hi
        @inclusive = inclusive
      end

      def strict? = true

      # The greatest member.
      def last = inclusive ? hi : hi - 1

      def reject(value)
        return nil if value.is_a?(Integer) && value >= lo && value <= last

        "#{Spec.show(value)} is not in #{lo}#{inclusive ? "..=" : "..<"}#{hi}"
      end
    end

    # `Option[T]`, `List[T]`, `Set[T]`, and an `Array[T, n]` with its size.
    class Of < Type
      attr_reader :of, :size

      def initialize(kind, of, size = nil)
        super(kind)
        @of = of
        @size = size
      end

      def parts = [of]

      def strict? = of.strict?

      def holds_recursive? = of.holds_recursive?

      def reject(value)
        return nil unless strict?

        case kind
        when :option then value.is_a?(Some) ? of.reject(value.value) : nil
        else first_reason(value, of)
        end
      end

      def first_reason(items, type)
        items.each do |item|
          reason = type.reject(item)
          return reason if reason
        end
        nil
      end
    end

    # `Map[K, V]`: the keys are checked first, then the values.
    class Map < Of
      attr_reader :key

      def initialize(key, of)
        super(:map, of)
        @key = key
      end

      def parts = [key, of]

      def strict? = key.strict? || of.strict?

      def holds_recursive? = key.holds_recursive? || of.holds_recursive?

      def reject(value)
        return nil unless strict?

        first_reason(value.keys, key) || first_reason(value.values, of)
      end
    end

    # `(A, B)`.
    class TupleOf < Type
      attr_reader :items

      def initialize(items)
        super(:tuple)
        @items = items
      end

      def parts = items

      def strict? = items.any?(&:strict?)

      def holds_recursive? = items.any?(&:holds_recursive?)

      def reject(value)
        items.each_with_index do |type, index|
          reason = type.reject(value[index])
          return reason if reason
        end
        nil
      end
    end

    # `T where claim`: the base first, then the claim. True holds; false or a failure does not.
    class Where < Type
      attr_reader :id, :text

      def initialize(id, base, text, claim)
        super(:where)
        @id = id
        @base = base
        @text = text
        @claim = claim
      end

      def base = @resolved ||= @base.call

      def shown = base.shown

      def strict? = true

      def holds_recursive? = base.holds_recursive?

      def reject(value) = base.reject(value) || refused(value)

      # The claim alone, of a value that is of the base type.
      def holds?(value) = refused(value).nil?

      # Why the claim does not hold, or nil.
      def refused(value) = Type.refused(value, text, @claim)
    end

    # `type Title = Text where ...`: a name for another type. A value of it is a value of `of` that conforms.
    class Alias < Type
      attr_reader :name

      def initialize(name, of)
        super(:alias)
        @name = name
        @body = of
      end

      def of = @of ||= @body.call

      def shown
        return @shown if defined?(@shown)

        @shown = nil # an alias that names itself: nothing found on the way round
        @shown = of.shown
      end

      def strict?
        return @strict unless @strict.nil?

        @strict = false # a type that holds itself: no claim found on the way round
        @strict = of.strict?
      end

      def holds_recursive?
        return @holds_recursive unless @holds_recursive.nil?

        @holds_recursive = false # an alias that names itself: none found on the way round
        @holds_recursive = of.holds_recursive?
      end

      def reject(value) = of.reject(value)
    end

    # `type Change = a | b;`: the calls of these rules. What is of its shape is of the type: nothing to check.
    class Rules < Type
      attr_reader :name, :rules

      def initialize(name, rules)
        super(:rules)
        @name = name
        @rules = rules
      end
    end

    # Of what the machine itself hands on, a key of a place to its deadline: nobody checks or draws it, but a trace shows
    # it as a value of the type.
    class Shown < Type
      def initialize(of)
        super(:plain)
        @of = of
      end

      def shown = @of.shown
    end

    TRACE = new(:trace)

    # Of a part whose value says itself how it is shown, beside one that does not.
    PLAIN = new(:plain)

    @made = {}

    class << self
      def range(lo, hi, exclusive: false) = made([:range, lo, hi, exclusive]) { Range.new(lo, hi, !exclusive) }

      def shown_as(of) = made([:shown_as, of]) { Shown.new(of) }

      def option(of) = made([:option, of]) { Of.new(:option, of) }

      def list(of) = made([:list, of]) { Of.new(:list, of) }

      def array(of, size) = made([:array, of, size]) { Of.new(:array, of, size) }

      def set(of) = made([:set, of]) { Of.new(:set, of) }

      def map(key, of) = made([:map, key, of]) { Map.new(key, of) }

      def tuple(*items) = made([:tuple, *items]) { TupleOf.new(items) }

      # `id` is the claim's number in the program: one claim, one type, wherever it is named.
      def where(id, text, base, &claim) = made([:where, id]) { Where.new(id, base, text, claim) }

      def alias(name, &of) = Alias.new(name, of)

      def rules(name, *rules) = Rules.new(name, rules)

      # Why a claim does not hold of a value, or nil: true holds; false or a failure does not.
      def refused(value, text, claim)
        claim.call(value) == true ? nil : "`#{text}` is false for #{Spec.show(value)}"
      rescue Failure => e
        "the claim failed with #{e.name}"
      end

      private

      def made(key) = @made[key] ||= yield
    end
  end
end
