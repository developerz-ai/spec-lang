// The `http` library's runtime for C++ (libs/http/real/cpp): what a task asks of another machine by `http.call`. Only an app
// that calls somebody has this, and links libcurl.
#ifndef LIB_HTTP_CALLS_MAIN_HPP
#define LIB_HTTP_CALLS_MAIN_HPP

#include <optional>
#include <string_view>
#include <vector>

#include "rt/data.hpp"
#include "rt/meta.hpp"

namespace lib::http {

// The value of the operation, or nothing when the call was lost.
std::optional<rt::Data> call(std::string_view name, const rt::meta::Key& key, const std::vector<rt::Data>& args);

}  // namespace lib::http

#endif  // LIB_HTTP_CALLS_MAIN_HPP
