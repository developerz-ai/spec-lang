// Projected by hand from the errors of note @store that name a state (docs/contract.md section 2, "Errors"). Stand-in for spec-lang build output; change the spec, not this file.
#pragma once

#include <optional>
#include <string>
#include <string_view>

namespace todo::store {

// Why bytes that are no store of this app are one of a later spec-lang, of another app or of another
// version of it, as the user is told: the format, or the state that only one of the two has. Nothing
// when they are no store at all. Read only once the store was refused, so it costs a good one nothing.
[[nodiscard]] std::optional<std::string> other_store(std::string_view bytes);

}  // namespace todo::store
