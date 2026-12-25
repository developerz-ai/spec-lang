# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: the engine's value generator.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What draws the types that claim a pattern, by the number of the claim (testing/patterns.rb).
    def self.walks = @walks ||= {}

    # Draws the values of one call, one start world, one run or one set of a law's parameters exactly as the engine does,
    # so a seed reproduces its run here. `there` are the values in reach (spec/testing/seen.rb).
    class Generator
      TRIES = 400
      # How many values of recursive types may be nested in one another before a draw takes the shortest way out.
      DEPTH = 5
      # The most items a collection has, by how many collections and values of recursive types it is in; further in it
      # is as the last.
      MOST = [40, 8, 3, 2].freeze
      # The most characters of a text drawn for its length.
      LONGEST = 1000
      # A length of time is some of one of these: from a nanosecond to a day.
      UNITS = [
        1, 1_000, 1_000_000, 1_000_000_000, 60_000_000_000, 3_600_000_000_000, 86_400_000_000_000
      ].freeze
      # Where a machine word or a double breaks.
      EDGES = [7, 8, 15, 16, 31, 32, 53, 63, 64].map { |bits| 1 << bits }.freeze
      WORD = "abcdefghijklmnopqrstuvwxyz0123456789-ABZ".chars.freeze
      # Unicode space, controls, astral characters, letters that change size or shape in another case, marks that join
      # the letter before them, and what a shell or a string literal reads as its own.
      MIX = [
        "a", "Z", " ", "\t", "\n", "\r", "\0", "é", "e", "\u0301", "ß", "İ", "Σ", "ς", "ǅ", "中", "😀", "👩", "\u200D",
        "\u3000", "\u0085", "\u00A0", "\u200B", "\u2028", "\uFEFF", "\u007F", "\u0001", '"', "'", "\\", "{", "}", "#",
        "-", "/", "%", "٣"
      ].freeze
      SEPARATORS = [" ", ",", "\n", "-", ".", "/", ":", ", "].freeze

      # Scheme, user, host, port, path, query and fragment of an address: how rarely each is there, and what it is one of.
      URL_PARTS = [
        [1, %w[https:// https:// https:// http:// wss:// postgres://]],
        [8, %w[ada@ ada:pw@]],
        [1, %w[a.example b.example www.a.example localhost 127.0.0.1 10.0.0.1 [::1] [2001:db8::1]]],
        [4, %w[:1 :8080 :8443 :65535]],
        [1, %w[/ / /a /a/b /a/ /a%20b //a /a@b:1]],
        [4, %w[?a=1 ?a=1&b=%26 ? ?a=/?@:]],
        [8, ["#a", "#", "#a?b/c", "#a#b"]]
      ].freeze

      def initialize(rng, mentions, there = Sights.new)
        @rng = rng
        @mentions = mentions
        @there = there
        @drawn = Sights.new
        @labels = 0
        @left = DEPTH
        @inside = 0
      end

      # Whether a state of a start world stays as it is in the initial one.
      def keeps? = @rng.chance(1, 2)

      # A value of the type, for a place with these labels beside those around it.
      def draw(type, labels = 0) = under(labels) { value(type) }

      private

      # What the block draws for a place with these labels beside those around it.
      def under(labels)
        around = @labels
        @labels |= labels
        made = yield
        @labels = around
        made
      end

      # No value: nil is one, `()`.
      NOTHING = Object.new.freeze

      # One that is there already or a fresh one, kept when it conforms. The parts of a fresh one are drawn to conform,
      # so of those only a claim can refuse one.
      def value(type)
        repeats = Testing.repeats?(type)
        TRIES.times do
          taken = repeats && may_take?(type) ? again(type) : NOTHING
          value = taken.equal?(NOTHING) ? fresh(type) : other_field(type, taken)
          next unless taken.equal?(NOTHING) && type.kind != :where || type.conforms?(value)

          @drawn.add(@labels, type, value) if repeats
          return value
        end
        Spec.stop!("E-GEN", "no value of the type found in #{TRIES} tries")
      end

      # Inside a value of a recursive type one that can hold another is always fresh: each would nest what the last one
      # nests, and no count would end it.
      def may_take?(type) = @left == DEPTH || !type.holds_recursive?

      # A value of the type that is there already: in the world, drawn a moment ago, or a constant.
      def again(type)
        way = @rng.below(8)
        return NOTHING if way > 4
        return one_of(Seen.all(@mentions.consts.call, @labels).of(type)) if way == 4

        there = @there.from(@labels).of(type)
        return one_of(there) if way < 3 && !there.empty?

        drawn = @drawn.from(@labels).of(type)
        return NOTHING if way < 2 || drawn.empty?

        @rng.chance(1, 2) ? drawn.last : one_of(drawn)
      end

      def one_of(values) = values.empty? ? NOTHING : @rng.pick(values)

      # A record that is there already, half of the time with one field drawn anew; any other value as it is. So is one
      # of a layout whose parts say how large others are: one of them alone cannot change.
      def other_field(type, value)
        return value if type.kind != :record || type.field_types.empty? || type.layout || @rng.chance(1, 2)

        index = @rng.below(type.field_types.size)
        parts = value.deconstruct.dup
        parts[index] = inside(type) { draw(type.field_types[index], type.field_labels[index]) }
        type.new(*parts)
      end

      def fresh(type)
        case type.kind
        when :record then type.layout ? laid_out(type) : inside(type) { type.new(*fields(type)) }
        when :range then in_range(type.lo, type.last) { near(:ints) }
        when :int then int
        when :time then time
        when :date then date
        when :between then type.of.kind == :time ? in_range(type.lo, type.last) { near(:times) } : number(type)
        when :word, :decimal, :exact, :float, :measured then number(type)
        when :bool then @rng.chance(1, 2)
        when :id then @rng.between(1, 9)
        when :text, :token then text
        when :url then url
        when :regex then @rng.pick(Patterns.all)
        when :alias then draw(type.of)
        when :where then Testing.walks.key?(type.id) ? fitting(Testing.walks[type.id]) : draw(type.base)
        when :bytes then bytes
        when :sized then sized(type.of, draw(type.of), type.lo, type.hi)
        when :sum then variant(type)
        when :option then ends?(type) || @rng.chance(1, 3) ? NONE : Some.new(draw(type.of))
        when :list then items(type) { draw(type.of) }
        when :array then Array.new(type.size) { draw(type.of) }
        when :set then Sets.of(items(type) { draw(type.of) })
        when :map then Maps.of(items(type) { [draw(type.key), draw(type.of)] })
        when :tuple then Tuple.new(type.items.map { |item| draw(item) })
        when :unit then nil
        else Spec.stop!("E-GEN", "no value of a #{type.kind} can be drawn")
        end
      end

      def fields(of) = of.field_types.zip(of.field_labels).map { |type, labels| draw(type, labels) }

      # A record of a layout some of whose parts say how large others are; all of it again where one of these is not of
      # its type.
      def laid_out(type)
        TRIES.times do
          parts = shared(type)
          return type.new(*parts) if parts
        end
        Spec.stop!("E-GEN", "no value of the type found in #{TRIES} tries")
      end

      # Field by field: how many there are as a collection has items, as far as there is room; then so many, and what is
      # left. nil where one is not of its type.
      def shared(type)
        counted = type.layout.fetch(:counted)
        left = room = type.layout[:room]
        type.field_types.zip(type.field_labels).each_with_index.with_object([]) do |((of, labels), index), parts|
          # What one more of what it counts takes, which may be nothing; nil where it counts nothing.
          each = counted.each_value.filter_map { |count, bytes| bytes if count == index }.reduce(:+)
          sized = counted.key?(index) || (index == type.layout[:rest] && room)
          part =
            under(labels) do
              if counted.key?(index) then exactly(unclaimed(of), parts[counted[index].first])
              elsif sized then exactly(Type::BYTES, left)
              elsif each.nil? then value(of)
              else [collection_size, (left / each if left && each.positive?), unclaimed(of).hi].compact.min
              end
            end
          return nil if (sized || each) && !of.conforms?(part)

          left -= part * each if left && each
          parts << part
        end
      end

      # So many items, or bytes.
      def exactly(type, count)
        type.kind == :bytes ? sized(type, draw(type), count, count) : enclosed(count) { draw(type.of) }
      end

      # The type without its names and the claims on all of it.
      def unclaimed(type)
        case type.kind
        when :where then unclaimed(type.base)
        when :alias then unclaimed(type.of)
        else type
        end
      end

      # The parts of a value of a recursive type are one level deeper than it.
      def inside(type)
        return yield unless type.recursive?

        around = @left
        @left -= 1 if @left.positive?
        made = yield
        @left = around
        made
      end

      # Too deep for a collection of values that could go deeper still.
      def ends?(type) = @left.zero? && type.holds_recursive?

      # The items of one collection.
      def items(type, &) = ends?(type) ? [] : enclosed(collection_size, &)

      def enclosed(count, &one)
        @inside += 1
        made = Array.new(count, &one)
        @inside -= 1
        made
      end

      # How many items a collection has here.
      def collection_size = size(MOST[@inside + DEPTH - @left] || MOST.last)

      # As many bytes as a collection has items: all 0, all 255, or any.
      def bytes
        count = collection_size
        alike = [0, 255][@rng.below(8)]
        packed(count) { alike || @rng.below(256) }
      end

      def packed(count, &) = Array.new(count, &).pack("C*")

      # Few most of the time, sometimes near a number the program mentions; at most `most`.
      def size(most)
        count =
          case @rng.below(16)
          when 0..1 then 0
          when 2..4 then 1
          when 5..7 then 2
          when 8..9 then 3
          when 10..12 then 4 + @rng.below(5)
          when 13 then 9 + @rng.below(32)
          else
            near = @rng.pick(@mentions.ints.select { |n| n.between?(2, most) })
            near ? near + @rng.below(3) - 1 : 4 + @rng.below(5)
          end
        [count, most].min
      end

      def variant(type)
        variants = @left.zero? && type.recursive? ? type.shortest : type.variants
        chosen = variants.fetch(@rng.below(variants.size))
        return chosen if chosen.is_a?(Sum::Constant)

        inside(type) { chosen.new(*fields(chosen)) }
      end

      # A number the program mentions, one of the world, or one drawn a moment ago; nil without any. The kinds, such as
      # `ints` and `times`, never lean on each other.
      def known(kind)
        first = [0, 0, 1, 2][@rng.below(4)]
        numbers = [@mentions, @there.from(@labels), @drawn.from(@labels)].map(&kind).rotate(first).find { |from| !from.empty? }
        numbers && @rng.pick(numbers)
      end

      # A number a program may treat in a way of its own: one that is known, one beside it, a multiple, a distance.
      def near(kind, step = 1)
        number = known(kind)
        return nil if number.nil?

        number =
          case @rng.below(8)
          when 0 then number - known(kind)
          when 1 then number * @rng.between(2, 50)
          when 2..4 then number
          when 5 then number - step
          else number + step
          end
        Ints.fits?(number.numerator) && Ints.fits?(number.denominator) ? number : nil
      end

      # A small number, one of any magnitude, one where a machine word breaks, one near a known one.
      def int
        case @rng.below(16)
        when 0..4 then @rng.between(0, 10)
        when 5..6 then @rng.between(-10, -1)
        when 7 then @rng.between(11, 100)
        when 8..9 then magnitude
        when 10
          edge = @rng.pick(EDGES) + @rng.between(-1, 1)
          @rng.chance(1, 3) ? -edge : edge
        else near(:ints) || magnitude
        end
      end

      # In nanoseconds: none, near a known length, a few of one unit, before the beginning, or of any magnitude.
      def time
        case @rng.below(16)
        when 0..1 then 0
        when 2..8 then near(:times) || few
        when 9..13 then few
        when 14 then -few
        else magnitude
        end
      end

      # One to sixty of one unit of time.
      def few = @rng.pick(UNITS) * @rng.between(1, 60)

      # In days from 1970-01-01: near a known date, of these years, the end of a February, of a year or of a month, or any.
      def date
        case @rng.below(16)
        when 0..6 then near_date || of_these_years
        when 7..10 then of_these_years
        when 11..12 then begins(@rng.between(1890, 2110), 3) - @rng.below(3)
        when 13 then begins(@rng.between(1890, 2110), 1) - @rng.below(2)
        when 14 then begins(@rng.between(2020, 2031), @rng.between(1, 12)) - @rng.below(2)
        else @rng.between(Dates::ALL.min, Dates::ALL.max)
        end
      end

      def of_these_years = @rng.between(begins(2020, 1), begins(2032, 1) - 1)

      # A known date, the day before or after it, or one some days away.
      def near_date
        day = known(:dates)
        return nil if day.nil?

        day +=
          case @rng.below(8)
          when 0 then -@rng.between(2, 400)
          when 1 then @rng.between(2, 400)
          when 2..4 then 0
          when 5 then -1
          else 1
          end
        day if Dates::ALL.cover?(day)
      end

      # The first of a month.
      def begins(year, month) = ::Time.utc(year, month).to_i / Dates::DAY

      # One that the program mentions, or one made of parts that are easily taken for others.
      def url
        return @rng.pick(@mentions.urls) if @rng.below(16) < 5 && @mentions.urls.any?

        URL_PARTS.filter_map { |odds, some| @rng.pick(some) if odds == 1 || @rng.chance(1, odds) }.join
      end

      # Of a length in bits drawn first; one in four is negative.
      def magnitude
        number = of_bits(63)
        @rng.chance(1, 4) ? -number : number
      end

      # A number above zero of at most `most` bits, each length as likely.
      def of_bits(most)
        top = 1 << @rng.below(most)
        @rng.between(top, (2 * top) - 1)
      end

      # A number of the range: an end, one beside an end, one near a known one, which the block gives, one of any
      # distance from the end closest to zero, or any.
      def in_range(from, to)
        number =
          case @rng.below(16)
          when 0..2 then @rng.pick([from, to, from + 1, to - 1])
          when 3..6 then yield
          when 7..9
            away = of_bits((to - from).bit_length.clamp(1, 126))
            to <= 0 ? to - away : [from, 0].max + away
          end
        number&.between?(from, to) ? number : @rng.between(from, to)
      end

      # A word, printable ASCII, MIX, nothing, one of a length the program mentions, one it mentions, alone or between
      # words, or one near a known one.
      def text
        case @rng.below(16)
        when 0..2 then word
        when 3..4 then Array.new(@rng.below(13)) { (32 + @rng.below(95)).chr(Encoding::UTF_8) }.join
        when 5..7 then Array.new(@rng.below(9)) { @rng.pick(MIX) }.join
        when 8 then ""
        when 9..10
          length = size(LONGEST)
          (word * length)[0, length]
        when 11..13 then joined
        else
          there = @there.from(@labels).texts
          known = @rng.pick(there.empty? ? @drawn.from(@labels).texts : there)
          known ? like(known) : word
        end
      end

      # The text or the bytes with a size in lo..hi: the least or the most now and then, else its own or the end closest to
      # that. It is cut, or goes on with a word, or one to eight bytes, over and over. Of LONGEST at most, unless the least
      # is more.
      def sized(of, text, least, most)
        most = [most, [least, LONGEST].max].min
        size =
          case @rng.below(8)
          when 0 then least
          when 1 then most
          else text.size.clamp(least, most)
          end
        return text[0, size] if size <= text.size

        more = size - text.size
        text + ((of.kind == :bytes ? packed(1 + @rng.below(8)) { @rng.below(256) } : word) * more)[0, more]
      end

      # A text that a pattern leaves: one that the program mentions, one of the world or one drawn a moment ago, else one
      # that the walk makes.
      def fitting(walk)
        known =
          case @rng.below(16)
          when 0..2 then @mentions.texts
          when 3 then @there.from(@labels).texts
          when 4 then @drawn.from(@labels).texts
          else []
          end
        @rng.pick(known.select { |text| walk.takes?(text) }) || walk.text(@rng) { |most| size(most) }
      end

      def word = Array.new(1 + @rng.below(8)) { @rng.pick(WORD) }.join

      # Words, some of them empty, with a text the program mentions or a separator between them; of one word, only that.
      def joined
        between = @rng.chance(1, 4) ? nil : @rng.pick(@mentions.texts)
        between ||= @rng.pick(SEPARATORS)
        words = Array.new(1 + @rng.below(4)) { @rng.chance(1, 3) ? "" : word }
        words.size == 1 ? between : words.join(between)
      end

      # The text with every ASCII letter in the other case, with one character more, or with one less.
      def like(text)
        case @rng.below(4)
        when 0..1 then text.tr("a-zA-Z", "A-Za-z")
        when 2 then text + @rng.pick([" ", "a", "0"])
        else text[0...-1]
        end
      end
    end
  end
end
