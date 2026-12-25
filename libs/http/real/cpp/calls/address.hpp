// The `http` library's runtime for C++ (libs/http/real/cpp): whether everybody reaches an address.
#ifndef LIB_HTTP_CALLS_ADDRESS_HPP
#define LIB_HTTP_CALLS_ADDRESS_HPP

#include <string>

namespace lib::http {

// `address`: as a resolver gives it, without brackets. What is no address is reached by nobody.
bool is_public(const std::string& address);

}  // namespace lib::http

#endif  // LIB_HTTP_CALLS_ADDRESS_HPP
