// The `slow` library's runtime for C++ (src/libs/slow/real/cpp): somebody who takes their time.
#ifndef LIB_SLOW_SLOW_HPP
#define LIB_SLOW_SLOW_HPP

#include <optional>
#include <string_view>
#include <vector>

#include "rt/data.hpp"
#include "rt/meta.hpp"

namespace lib::slow {

// The answer to a call, or nothing when it is lost.
std::optional<rt::Data> call(std::string_view name, const rt::meta::Key& key, const std::vector<rt::Data>& args);

}  // namespace lib::slow

#endif  // LIB_SLOW_SLOW_HPP
