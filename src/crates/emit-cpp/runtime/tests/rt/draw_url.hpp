// The draws of addresses, each in its normal form.
#ifndef RT_DRAW_URL_HPP
#define RT_DRAW_URL_HPP

#include <array>
#include <cstdint>
#include <vector>

#include "rt/draw.hpp"
#include "rt/url.hpp"

namespace rt::test {

namespace detail {
// How rarely a part is there, and what it is one of.
struct UrlPart {
  std::uint64_t odds;
  std::vector<Text> some;
};

inline const std::array<UrlPart, 7> url_parts = {{
    {1, {"https://", "https://", "https://", "http://", "wss://", "postgres://"}},
    {8, {"ada@", "ada:pw@"}},
    {1, {"a.example", "b.example", "www.a.example", "localhost", "127.0.0.1", "10.0.0.1", "[::1]", "[2001:db8::1]"}},
    {4, {":1", ":8080", ":8443", ":65535"}},
    {1, {"/", "/", "/a", "/a/b", "/a/", "/a%20b", "//a", "/a@b:1"}},
    {4, {"?a=1", "?a=1&b=%26", "?", "?a=/?@:"}},
    {8, {"#a", "#", "#a?b/c", "#a#b"}},
}};
}  // namespace detail

// One that the check mentions, or one made of parts that are easily taken for others.
inline Url draw_url(Rng& rng, const std::vector<Url>& mentioned) {
  if (rng.below(16) < 5 && !mentioned.empty()) return mentioned[rng.below(mentioned.size())];
  Url url;
  for (const detail::UrlPart& part : detail::url_parts) {
    if (part.odds == 1 || rng.chance(1, part.odds)) url.text += part.some[rng.below(part.some.size())];
  }
  return url;
}

}  // namespace rt::test

#endif  // RT_DRAW_URL_HPP
