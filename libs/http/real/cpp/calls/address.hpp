// The `http` library's runtime for C++ (libs/http/real/cpp): whether everybody reaches an address, and a host as
// it is written.
#ifndef LIB_HTTP_CALLS_ADDRESS_HPP
#define LIB_HTTP_CALLS_ADDRESS_HPP

#include <string>
#include <string_view>

namespace lib::http {

// `address`: as a resolver gives it, without brackets. What is no address is reached by nobody.
bool is_public(const std::string& address);

// `is_public` of libs/http/contract.slg, of a host as a `Url` writes it: in small letters, an address in one way, and no `xn--`.
bool is_public_host(std::string_view host);

}  // namespace lib::http

#endif  // LIB_HTTP_CALLS_ADDRESS_HPP
