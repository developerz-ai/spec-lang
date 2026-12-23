# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: what a pure `fn` gave, kept.
# The same in every generated project; change the printer, not this file.

module Spec
  # `@memo(size: n)`: what the last `size` arguments gave. Only a pure `fn` has it, so nobody can tell but by the time.
  def self.memo(owner, name, size)
    kept = {}
    owner.singleton_class.prepend(Module.new do
      define_method(name) do |*args, **named|
        key = [args, named]
        next kept.fetch(key) if kept.key?(key)

        super(*args, **named).tap do |value|
          kept.shift if kept.size >= size
          kept[key] = value
        end
      end
    end)
  end
end
