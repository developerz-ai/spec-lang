// The `http` library's runtime for C++ (libs/http/real/cpp): SHA-256 (FIPS 180-4), HMAC with it (RFC 2104) and base64 (RFC
// 4648), which neither the standard library nor libcurl has.
#ifndef LIB_HTTP_CALLS_HASH_HPP
#define LIB_HTTP_CALLS_HASH_HPP

#include <array>
#include <string>
#include <string_view>

namespace lib::http {

using Hash = std::array<unsigned char, 32>;

Hash sha256(std::string_view bytes);
Hash hmac_sha256(std::string_view key, std::string_view bytes);
std::string base64(const std::string& bytes);
// Up to the first letter that is none of them.
std::string from_base64(std::string_view text);

}  // namespace lib::http

#endif  // LIB_HTTP_CALLS_HASH_HPP
