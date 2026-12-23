# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: the ways an evaluation ends without a value.
# The same in every generated project; change the printer, not this file.

module Spec
  # A language failure: `fail Name(data)`, `Missing`, `DivByZero`, `Uneven`. Handled by `else`, by a rule's
  # refusal and by a test's `-> fail Name`. As a value it is what a refused trace step replies.
  class Failure < StandardError
    # `types` are the types of `data`, where a value does not say its own.
    attr_reader :name, :data, :types

    def initialize(name, data = [], types = [])
      @name = name
      @data = data
      @types = types
      super(name)
    end

    def ==(other) = other.is_a?(Failure) && name == other.name && data == other.data
    alias eql? ==

    def hash = [name, data].hash
  end

  # Evaluation stopped and nothing handles it: a broken claim (E-CLAIM), an operation outside its domain
  # (E-TYPE-MISMATCH, E-TYPE-ARITY, E-RUNTIME), an open choice (E-OPEN). `code` is the toolchain's.
  class Stop < StandardError
    attr_reader :code

    def initialize(code, message)
      @code = code
      super("#{code}: #{message}")
    end
  end

  # A `@pre` rules out the very call that a trace drew: its drawer may not make it.
  class Unowed < Stop; end

  # A `?hole` (F-BLOCKED) or a foreign body nothing here runs (B-FOREIGN): the check is blocked, not failed.
  class Blocked < StandardError
    attr_reader :code

    def initialize(code, message)
      @code = code
      super("#{code}: #{message}")
    end
  end

  # What comes after a trace was watched for as long as anybody looks, and neither shows nor rules out what a law asks of
  # it: the law is not broken, and does not hold either.
  class Open < Blocked
    def initialize = super("F-BLOCKED", "what the law asks of the time after a trace is neither shown nor ruled out")
  end

  # A test step or an assert that did not hold (F-TEST).
  class CheckFailed < StandardError; end

  def self.fail!(name, *data, types: []) = raise(Failure.new(name, data, types))

  def self.missing! = raise(Failure.new("Missing"))

  def self.stop!(code, message) = raise(Stop.new(code, message))

  # From here on no message says a value: the program has some with a label.
  def self.hide_values!
    @hides = true
  end

  def self.hides_values? = @hides ? true : false

  # `text`, which says a value; where values are hidden, that there is one.
  def self.said(text) = @hides ? "not said, for the program has values with a label" : text

  def self.hole!(name) = raise(Blocked.new("F-BLOCKED", "reached ?#{name}"))

  # `assert cond;`: false ends the check that reached it.
  def self.assert(held)
    stop!("E-TYPE-MISMATCH", "a condition is a Bool") unless [true, false].include?(held)
    raise CheckFailed, "an assert is false" unless held
  end

  # `try_call(x)`: `Ok(value)` or `Err(failure)`. A rule that fails has undone its own writes.
  def self.outcome
    Ok.new(yield)
  rescue Failure => e
    Err.new(e)
  end

  # `value else fallback` on an Option: the Option, or `none` when evaluating it fails.
  def self.try
    yield
  rescue Failure
    NONE
  end
end
