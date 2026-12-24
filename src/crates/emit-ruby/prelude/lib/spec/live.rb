# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: what a law asks of the time after a trace.
# The same in every generated project; change the printer, not this file.

module Spec
  # `t.eventually(p)`: whether the block is true of a world from `from` on, a step of the trace or a state of it, or its
  # start.
  def self.eventually(trace, from: nil, &) = reached?(trace, from, nil, &)

  # `t.within(d, p)`: the same of a world no later than `limit` after the first of them.
  def self.within(limit, trace, from: nil, &) = reached?(trace, from, limit, &)

  def self.reached?(trace, from, limit)
    from = from.after if from.is_a?(Step)
    worlds = trace.states.drop(from ? from.spec_index : 0) + (trace.tail ? trace.tail.worlds : [])
    stop!("E-CLAIM", "`within` less than nothing") if limit&.negative?
    last = limit && (worlds.first.spec_at + limit)
    worlds.each do |world|
      return false if last && world.spec_at > last
      return true if yield world
    end
    # All that happens before the end of the tail was seen, and at rest nothing happens any more.
    return false if trace.tail && (trace.tail.rest || (last && last < trace.tail.until))

    raise Open
  end
  private_class_method :reached?
end
