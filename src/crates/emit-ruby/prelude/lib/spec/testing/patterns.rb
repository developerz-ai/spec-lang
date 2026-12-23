# frozen_string_literal: true

# The test runtime of the Ruby printer of spec-lang build: draws of texts that a pattern leaves.
# The same in every generated project; change the printer, not this file.

module Spec
  module Testing
    # What the patterns and the size of the type with this claim leave of all texts: `least` is the size of the shortest;
    # no text has a greater one than `most`, or without it there is always a longer one.
    def self.leaves(claim, pattern, least:, most: nil) = walks[claim] = Walk.new(pattern, least, most)

    # A walk along the table of a pattern that takes only what can still end, so no draw is thrown away.
    class Walk
      # The characters of a class: `ranges` of code points, and which of the printable ASCII ones and of MIX are in it.
      Characters = Data.define(:ranges, :plain, :mix)

      def initialize(pattern, least, most)
        @pattern = pattern
        @least = least
        @most = most
        plain = characters((32...127).map { |point| point.chr(Encoding::UTF_8) })
        mix = characters(Generator::MIX)
        ranges = pattern.classes.group_by(&:last)
        @classes = pattern.rows.first.each_index.map do |of|
          Characters.new(ranges.fetch(of).map { |first, last, _| [first, last] }, plain.fetch(of, []), mix.fetch(of, []))
        end
        # By how many characters are left, whether a text can end after exactly as many, by state. All behind the last row
        # are like it.
        @ends = [pattern.rows.each_index.map { |state| pattern.ends.include?(state) }]
      end

      def takes?(text) = text.size.between?(@least, @most || text.size) && @pattern.match?(text)

      # The size, for which the block draws that of a list, then whether the characters are plain ones, then one after the
      # other: a way that can still end, and a character that leads there.
      def text(rng)
        top = [@most, [Generator::LONGEST, @least].max].compact.min
        size =
          case rng.below(8)
          when 0 then @least
          when ->(way) { way == 1 && @most } then top
          else
            drawn = yield top
            drawn < @least ? [@least + drawn, top].min : drawn
          end
        size -= 1 while size > @least && !end?(size, 0)
        plain = rng.chance(1, 2)
        state = 0
        size.downto(1).map do |left|
          row = @pattern.rows[state]
          way = rng.pick(row.each_index.select { |of| end?(left - 1, row[of]) })
          state = row[way]
          character(rng, @classes[way], plain)
        end.join
      end

      private

      # The characters by their class, without those that are in none.
      def characters(some)
        by_class = some.group_by do |c|
          range = @pattern.classes.bsearch { |_, last, _| last >= c.ord }
          range.last if range && range.first <= c.ord
        end
        by_class.except(nil)
      end

      # Whether a text can end after exactly `left` more characters from this state.
      def end?(left, state)
        while @ends.size <= left
          last = @ends.last
          row = @pattern.rows.map { |states| states.any? { |to| last[to] } }
          break if row == last

          @ends << row
        end
        @ends[[left, @ends.size - 1].min][state]
      end

      def character(rng, characters, plain)
        way = plain ? 3 : rng.below(4)
        one = rng.pick({ 2 => characters.mix, 3 => characters.plain }.fetch(way, []))
        return one if one

        first, last = rng.pick(characters.ranges)
        point = way.zero? ? [first, last][rng.chance(1, 2) ? 0 : 1] : first + rng.below(last - first + 1)
        point.chr(Encoding::UTF_8)
      end
    end
  end
end
