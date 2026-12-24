# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: the primitives Ruby's own methods do not give exactly.
# The same in every generated project; change the printer, not this file.
#
# Int is Ruby's Integer, exact at any size, held to the engine's 128 bits: a result outside them stops where it is
# computed, so that nothing after it is reached.

module Spec
  # Nearly every Int is in a machine word, which two comparisons show.
  WORD = (1 << 62) - 1
  LEAST_WORD = -WORD

  # A result of arithmetic, stopped when it leaves -2^127 ..= 2^127 - 1.
  def self.int(result)
    return result if result <= WORD && result >= LEAST_WORD

    Ints.fits?(result) ? result : Ints.beyond!
  end

  # Int operations whose domain is narrower than Integer's.
  module Ints
    BITS = 128
    LEAST = -(1 << (BITS - 1))
    MOST_EXPONENT = (1 << 32) - 1

    module_function

    def fits?(number) = number.bit_length < BITS

    def beyond! = Spec.stop!("E-RUNTIME", "an Int beyond 128 bits")

    # Floored: the result has the sign of the divisor, as Integer#% does. A zero divisor fails DivByZero.
    def mod(a, b)
      Spec.fail!("DivByZero") if b.zero?
      beyond! if b == -1 && a == LEAST
      a % b
    end

    # A power that cannot fit is not computed: it could take all the memory there is.
    def pow(a, b)
      Spec.stop!("E-CLAIM", "`^` with a negative exponent") if b.negative?
      beyond! if b > MOST_EXPONENT || (b >= BITS && a.abs > 1)
      Spec.int(a**b)
    end

    def abs(a) = a == LEAST ? Spec.stop!("E-RUNTIME", "no `abs` of the least Int") : a.abs

    # `/` on Int is an open choice: the program must say how to round.
    def div(_a, _b) = Spec.stop!("E-OPEN", "`/` on Int is an open choice: say how to round")

    def band(a, b) = natural(a, b) && (a & b)

    def bor(a, b) = natural(a, b) && (a | b)

    def bxor(a, b) = natural(a, b) && (a ^ b)

    def shl(a, b)
      natural(a, b)
      beyond! if b >= BITS
      Spec.int(a << b)
    end

    def shr(a, b) = natural(a, b) && (a >> b)

    def natural(a, b)
      Spec.stop!("E-CLAIM", "a bit operation on a negative Int") if a.negative? || b.negative?
      true
    end
  end

  # Text is a UTF-8 String; sizes and positions count code points.
  module Texts
    # Unicode White_Space, exactly these 25 code points: not U+FEFF, U+180E or U+200B.
    WHITE_SPACE = "\\u0009-\\u000D\\u0020\\u0085\\u00A0\\u1680\\u2000-\\u200A\\u2028\\u2029\\u202F\\u205F\\u3000"
    ENDS = /\A[#{WHITE_SPACE}]+|[#{WHITE_SPACE}]+\z/

    module_function

    def trim(text) = text.gsub(ENDS, "")

    # The full Unicode lower-case mapping, no locale. String#downcase gives it but for the one rule that reads
    # its neighbours: a capital sigma that ends a word is a final sigma.
    def lower(text)
      return text.downcase unless text.include?("Σ")

      chars = text.chars
      chars.each_with_index.map { |c, i| c == "Σ" ? sigma(chars, i) : c.downcase }.join
    end

    def sigma(chars, at) = cased_next?(chars[0...at].reverse) && !cased_next?(chars[(at + 1)..]) ? "ς" : "σ"

    # Whether the first character that is not case-ignorable is cased.
    def cased_next?(chars)
      found = chars.find { |c| !c.match?(/\p{Case_Ignorable}/) }
      !found.nil? && found.match?(/\p{Cased}/)
    end

    # Pieces between separators, empty ones kept. (String#split drops them and reads " " as any white space.)
    def split(text, separator)
      Spec.stop!("E-CLAIM", "`split` takes one non-empty Text") if separator.empty?
      pieces = []
      from = 0
      while (at = text.index(separator, from))
        pieces << text[from...at]
        from = at + separator.size
      end
      pieces << text[from..]
    end

    # Every non-overlapping match, left to right; the new text is taken as it is.
    def replace(text, old, new)
      Spec.stop!("E-CLAIM", "`replace` takes two Text, the first not empty") if old.empty?
      text.gsub(old) { new }
    end

    # A count is an Int, which can be wider than String takes: past the end is the end, below 0 is 0.
    def take(text, count) = text[0, count.clamp(0, text.size)]

    def drop(text, count) = text[count.clamp(0, text.size)..]
  end

  # List is an Array, never changed in place.
  module Lists
    module_function

    def first(list) = list.empty? ? Spec.missing! : list.first

    def last(list) = list.empty? ? Spec.missing! : list.last

    def get(list, index) = index >= 0 && index < list.size ? Some.new(list[index]) : NONE

    # `xs[i]`.
    def at(list, index) = index >= 0 && index < list.size ? list[index] : Spec.missing!

    def take(list, count) = list.take(within(list, count))

    def drop(list, count) = list.drop(within(list, count))

    # A count of items as Array takes it, which is no wider than a machine word.
    def within(list, count)
      Spec.stop!("E-CLAIM", "`take` and `drop` take one Int, at least 0") if count.negative?
      [count, list.size].min
    end

    def find(list)
      list.each { |item| return Some.new(item) if yield(item) }
      NONE
    end

    def position(list)
      list.each_with_index { |item, index| return Some.new(index) if yield(item) }
      NONE
    end

    # Every total on the way fits: when each item is in a machine word, no list is long enough for one that does not.
    def sum(list)
      return 0 if list.empty?

      least, most = list.minmax
      least >= LEAST_WORD && most <= WORD ? list.sum : sum_by(list) { |item| item }
    end

    def sum_by(list)
      list.reduce(0) { |total, item| Spec.int(total + yield(item)) }
    end

    # The least item, the earliest of ties.
    def min(list) = min_by(list) { |item| item }

    def max(list) = max_by(list) { |item| item }

    def min_by(list, &) = best(list, -1, &)

    def max_by(list, &) = best(list, 1, &)

    def best(list, sign)
      Spec.missing! if list.empty?
      found = list.first
      found_key = nil
      list.each_with_index do |item, index|
        key = yield(item)
        found, found_key = item, key if index.zero? || Spec.compare(key, found_key) == sign
      end
      found
    end

    def sort(list, desc: false) = Spec.sort_by(list, desc:) { |item| item }

    def sort_by(list, desc: false, &) = Spec.sort_by(list, desc:, &)

    def zip(left, right)
      Spec.fail!("Uneven") unless left.size == right.size
      left.each_with_index.map { |item, index| Tuple[item, right[index]] }
    end

    # Items by key, order kept inside a group; the Map's keys ascend.
    def group_by(list, &) = Maps.of(list.group_by(&).to_a)

    # `x` put before `index`, which is 0..=size.
    def insert(list, index, item)
      Spec.missing! unless index >= 0 && index <= list.size
      list.dup.insert(index, item)
    end

    def remove(list, index)
      Spec.missing! unless index >= 0 && index < list.size
      list[0, index] + list[(index + 1)..]
    end
  end

  # What a Set and a Map have in common: a table to look up in, frozen, and beside it its keys in ascending order when they
  # did not come in that order. With a new key in the middle both are copied whole, which is a copy of memory; a table
  # that has the key in its place would have to be built again, entry by entry.
  class Ordered
    include Enumerable

    # `order` is nil when the table has its keys in ascending order.
    def initialize(table, order = nil)
      @table = table.freeze
      @order = order&.freeze
      freeze
    end

    def size = @table.size

    def empty? = @table.empty?

    def ==(other) = other.instance_of?(self.class) && table == other.table

    def eql?(other) = other.instance_of?(self.class) && table.eql?(other.table)

    def hash = @table.hash

    protected

    attr_reader :table

    private

    def ascending = @order || (@table.is_a?(::Set) ? @table.to_a : @table.keys)

    # This with another table, that has the new `key`.
    def with(table, key)
      keys = ascending
      at = Spec.place(keys, key)
      self.class.new(table, @order || at < keys.size ? keys.dup.insert(at, key) : nil)
    end

    # This with another table, that has no key but those the block keeps.
    def only(table, &) = self.class.new(table, @order&.select(&))
  end

  # A Set over a ::Set.
  class Set < Ordered
    def include?(item) = @table.include?(item)

    def each(&)
      return to_enum(:each) { size } unless block_given?

      (@order || @table).each(&)
      self
    end

    def to_a = ascending.dup

    def add(item) = include?(item) ? self : with(@table | [item], item)

    # Without the items of another Set or of a List.
    def -(other)
      table = @table - other
      table.size == size ? self : only(table) { |item| table.include?(item) }
    end

    def subset?(other) = @table.subset?(other.table)
  end

  module Sets
    EMPTY = Set.new(::Set[])

    module_function

    def of(items) = items.empty? ? EMPTY : Set.new(::Set.new(Spec.sort(items.uniq)))

    def add(set, item) = set.add(item)

    def union(left, right) = right.subset?(left) ? left : of(left.to_a + right.to_a)
  end

  # A Map over a Hash.
  class Map < Ordered
    def key?(key) = @table.key?(key)

    def fetch(...) = @table.fetch(...)

    def keys = ascending

    def values = @order ? @table.values_at(*@order) : @table.values

    def each
      return to_enum(:each) { size } unless block_given?

      ascending.each { |key| yield [key, @table.fetch(key)] }
      self
    end

    # The Map in which `key` has this value.
    def put(key, value)
      table = @table.merge(key => value)
      key?(key) ? Map.new(table, @order) : with(table, key)
    end

    # The Map without `key`.
    def except(key) = key?(key) ? only(@table.except(key)) { |other| !other.eql?(key) } : self
  end

  module Maps
    EMPTY = Map.new({})

    module_function

    # Pairs left to right; a later equal key replaces an earlier one.
    def of(pairs)
      return EMPTY if pairs.empty?

      Map.new(Spec.sort_by(pairs.to_h.to_a) { |pair| pair[0] }.to_h)
    end

    def get(map, key) = map.key?(key) ? Some.new(map.fetch(key)) : NONE

    # `m[k]`.
    def at(map, key) = map.fetch(key) { Spec.missing! }

    # `m[k] = v`.
    def put(map, key, value) = map.put(key, value)
  end

  # A range value is a Range of Integers: `lo..hi` or `lo...hi`.
  module Ranges
    # The farthest the last number may be from the first.
    LIMIT = 10_000_000

    module_function

    def size(range) = Spec.int(range.size)

    def list(range)
      Spec.stop!("E-RUNTIME", "a range of more than ten million numbers") if range.size - 1 > LIMIT
      range.to_a
    end
  end
end
