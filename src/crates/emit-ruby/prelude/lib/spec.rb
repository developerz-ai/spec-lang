# frozen_string_literal: true

# The runtime of the Ruby printer of spec-lang build: what every printed program stands on.
# The same in every generated project; change the printer, not this file.

require_relative "spec/errors"
require_relative "spec/values"
require_relative "spec/order"
require_relative "spec/show"
require_relative "spec/prims"
require_relative "spec/place"
require_relative "spec/types"
require_relative "spec/program"
require_relative "spec/machine"
require_relative "spec/scalar"
require_relative "spec/rounding"
require_relative "spec/word"
require_relative "spec/decimal"
require_relative "spec/exact"
require_relative "spec/float"
require_relative "spec/bytes"
require_relative "spec/time"
require_relative "spec/identity"
require_relative "spec/unit"
require_relative "spec/array"
require_relative "spec/interval"
require_relative "spec/regex"
require_relative "spec/memo"
require_relative "spec/schedule"
