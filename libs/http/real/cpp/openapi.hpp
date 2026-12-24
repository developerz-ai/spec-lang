// The `http` library's runtime for C++ (libs/http/real/cpp): the document of an app in OpenAPI 3.1, made of its
// declarations and nothing else. The schemas of its types are the compiler's; every language writes the same bytes.
#ifndef LIB_HTTP_OPENAPI_HPP
#define LIB_HTTP_OPENAPI_HPP

#include <string>

#include "lib/http/routes.hpp"

namespace lib::http {

std::string document(const rt::meta::App& app, const rt::meta::Answers& answers, const Routes& routes);

}  // namespace lib::http

#endif  // LIB_HTTP_OPENAPI_HPP
