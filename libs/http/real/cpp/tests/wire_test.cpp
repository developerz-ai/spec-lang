// The `http` library's runtime for C++ (libs/http/real/cpp): tests of what reads the wire. No app and no socket is needed.
#include "lib/http/wire.hpp"

#include <algorithm>
#include <array>
#include <iostream>
#include <random>
#include <string>
#include <string_view>

#include "lib/http/request.hpp"

namespace {

using lib::http::Bad;
using lib::http::Head;
using lib::http::read_head;

int failures = 0;

void expect(bool holds, std::string_view what) {
  if (holds) return;
  ++failures;
  std::cerr << "FAIL " << what << "\n";
}

// The status that refuses it, or 0.
template <class F>
int refusal(const F& read) {
  try {
    static_cast<void>(read());
    return 0;
  } catch (const Bad& bad) {
    return bad.status;
  }
}

int refused(const std::string& bytes) {
  return refusal([&] { return read_head(bytes); });
}

Head whole(const std::string& bytes) {
  const auto found = read_head(bytes);
  expect(found && found->second == bytes.size(), "a whole request is read to its end: " + bytes);
  return found ? found->first : Head{};
}

void a_request_is_read_as_it_is_written() {
  const Head head = whole("GET /a?b=c HTTP/1.1\r\nHost: a.example:80\r\nX-Key:  k 1 \r\nX-KEY: k2\r\n\r\n");
  expect(head.method == "GET" && head.target == "/a?b=c" && head.length == 0 && head.goes_on, "its first line");
  expect(head.header("x-key") == "k 1, k2" && !head.header("x"), "its headers");
  expect(!whole("GET / HTTP/1.0\r\n\r\n").goes_on, "1.0 ends the connection");
  expect(!whole("GET / HTTP/1.1\r\nHost: a\r\nConnection: x, Close\r\n\r\n").goes_on, "so does who says so");
  expect(whole("GET http://a.example?x=1 HTTP/1.1\r\nHost: a\r\n\r\n").target == "/?x=1", "a whole address");
  expect(!whole("\r\nPOST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: Chunked\r\n\r\n").length, "a body in chunks");
}

void a_request_that_could_be_two_is_none() {
  const auto with = [](const std::string& rest) {
    return "POST / HTTP/1.1\r\nHost: a\r\n" + rest + "\r\n\r\n";
  };
  for (const std::string& rest :
       {std::string{"Content-Length: 1\r\nTransfer-Encoding: chunked"},
        std::string{"Content-Length: 1\r\nContent-Length: 2"}, std::string{"Content-Length: 1\r\nContent-Length: 1"},
        std::string{"Content-Length: 1, 1"}, std::string{"Content-Length: +1"}, std::string{"Content-Length: 0x1"},
        std::string{"Content-Length:"}, std::string{"Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked"},
        std::string{"Transfer-Encoding: gzip, chunked"}, std::string{"Transfer-Encoding: chunked, identity"},
        std::string{"Transfer-Encoding : chunked"}, std::string{"X: a\r\n b"}, std::string{"X: a\nY: b"},
        std::string{"X: a\rY: b"}, std::string{"X: a\0b", 6}, std::string{": a"}, std::string{"no colon"},
        std::string{"Host: b"}}) {
    expect(refused(with(rest)) == 400, "refused: " + rest);
  }
  expect(refused("GET / HTTP/1.1\r\n\r\n") == 400, "no host");
  expect(refused("GET  / HTTP/1.1\r\nHost: a\r\n\r\n") == 400, "two spaces");
  expect(refused("GET a HTTP/1.1\r\nHost: a\r\n\r\n") == 400, "a path without a slash");
  expect(refused(with("Content-Length: 99999999999999999999999999")) == 413, "too long");
  expect(refused("GET / HTTP/2.0\r\nHost: a\r\n\r\n") == 505, "another version");
  expect(refused("BREW / HTTP/1.1\r\nHost: a\r\n\r\n") == 501, "a method that is none");
  expect(refused("GET /" + std::string(20'000, 'a') + " HTTP/1.1\r\n") == 431, "a path without an end");
  std::string many = "A: b";
  for (int i = 1; i < 100; ++i) many += "\r\nA: b";
  expect(refused(with(many)) == 431, "101 headers");
}

void chunks_are_put_together_wherever_they_are_cut() {
  const std::string bytes = "3\r\nabc\r\n00A\r\n0123456789\r\n0\r\n\r\nGET";
  for (std::size_t cut = 0; cut < bytes.size(); ++cut) {
    std::string body;
    std::string read = bytes.substr(0, cut);
    bool is_last = lib::http::take_chunks(read, body);
    read += bytes.substr(cut);
    is_last = is_last || lib::http::take_chunks(read, body);
    expect(is_last && body == "abc0123456789", "cut at " + std::to_string(cut));
  }
  const auto taken = [](std::string bytes) {
    return refusal([&] {
      std::string body;
      return lib::http::take_chunks(bytes, body);
    });
  };
  for (const char* bad :
       {"3;a=b\r\nabc\r\n", "3\nabc", "3\r\nabcd\r\n", "\r\n", "-1\r\n", "000000000000003\r\n", "0\r\nX: y\r\n\r\n"}) {
    expect(taken(bad) == 400, std::string{"refused: "} + bad);
  }
  expect(taken("FFFFFFFF\r\n") == 413, "a chunk too long");
}

// Whatever comes, the reader ends, reads no further than there is, and says the same of a request however it is cut.
void no_bytes_confuse_the_reader() {
  const std::array<std::string, 2> seeds{
      "POST /orders?x=%41 HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\n\r\nhello",
      "GET / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\nCookie: s=1\r\n\r\n5\r\nhello\r\n0\r\n\r\n"};
  const std::array<std::string, 12> parts{
      "\r\n",    "\n", "\r",      " ", ":", std::string(1, '\0'), "\xff", "0", "Content-Length: 5\r\n",
      "chunked", "\t", "HTTP/1.1"};
  std::minstd_rand chance{1};
  const auto next = [&](std::size_t n) {
    return static_cast<std::size_t>(chance()) % n;
  };
  for (std::size_t round = 0; round < 200'000; ++round) {
    std::string bytes = seeds[round % 2];
    for (std::size_t change = 0; change <= next(3); ++change) {
      bytes.replace(next(bytes.size()), next(8), parts[next(parts.size())]);
    }
    std::optional<std::pair<Head, std::size_t>> found;
    if (refusal([&] { return found = read_head(bytes); }) != 0 || !found) continue;
    const auto& [head, end] = *found;
    expect(end <= bytes.size() && read_head(bytes.substr(0, end)) == found, "the same without what follows: " + bytes);
    expect(!read_head(bytes.substr(0, end - 1)), "none before its end: " + bytes);
    const auto is_length = [](const auto& header) {
      return header.first == "content-length" || header.first == "transfer-encoding";
    };
    expect(std::ranges::count_if(head.headers, is_length) <= 1, "two lengths: " + bytes);
    std::string rest = bytes.substr(end);
    std::string body;
    if (refusal([&] { return lib::http::take_chunks(rest, body); }) != 0) continue;
    expect(body.size() + rest.size() <= bytes.size() - end, "more than there is: " + bytes);
  }
}

void a_path_leads_nowhere_above_its_root() {
  const std::array<std::pair<const char*, const char*>, 9> all{{{"/a/../b", "/b"},
                                                                {"/a/%2e%2E/b", "/b"},
                                                                {"/../../x", "/x"},
                                                                {"/a/.", "/a/"},
                                                                {"/a/..", "/"},
                                                                {"/", "/"},
                                                                {"/a//b", "/a//b"},
                                                                {"/a\\..\\b", "/b"},
                                                                {"/..%2fx", "/..%2fx"}}};
  for (const auto& [path, own] : all) {
    const auto found = lib::http::target_of(std::string{path} + "?q=/../a");
    expect(found.first == own && found.second == "q=/../a", std::string{path} + " is " + found.first);
  }
}

}  // namespace

int main() {
  a_request_is_read_as_it_is_written();
  a_request_that_could_be_two_is_none();
  chunks_are_put_together_wherever_they_are_cut();
  no_bytes_confuse_the_reader();
  a_path_leads_nowhere_above_its_root();
  return failures == 0 ? 0 : 1;
}
