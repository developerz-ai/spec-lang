// The `http` library's runtime for C++ (libs/http/real/cpp): tests of what makes a call. They ask this machine alone.
#include <arpa/inet.h>
#include <netinet/in.h>
#include <poll.h>
#include <sys/socket.h>

#include <format>
#include <iostream>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "lib/cli/file.hpp"
#include "lib/http/calls/address.hpp"
#include "lib/http/calls/client.hpp"
#include "lib/http/calls/hash.hpp"

namespace {

int failures = 0;

void expect(bool holds, std::string_view what) {
  if (holds) return;
  ++failures;
  std::cerr << "FAIL " << what << "\n";
}

std::string hex(const lib::http::Hash& hash) {
  std::string text;
  for (const unsigned char byte : hash) text += std::format("{:02x}", byte);
  return text;
}

// The examples of FIPS 180-4, and what `sha256sum` says of as many `a` as end before, at and after the border of a block and
// of the room that its last one has for the length.
void a_hash_is_that_of_the_standard() {
  using Case = std::pair<std::string, std::string_view>;
  const std::vector<Case> all{
      {"", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"},
      {"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"},
      {"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
       "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"},
      {"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
       "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"},
      {std::string(1'000'000, 'a'), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"},
      {std::string(55, 'a'), "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"},
      {std::string(56, 'a'), "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"},
      {std::string(63, 'a'), "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34"},
      {std::string(64, 'a'), "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"},
      {std::string(65, 'a'), "635361c48bb9eab14198e76ea8ab7f1a41685d6ad62aa9146d301d4f17eb0ae0"},
      {std::string(119, 'a'), "31eba51c313a5c08226adf18d4a359cfdfd8d2e816b13f4af952f7ea6584dcfb"},
      {std::string(120, 'a'), "2f3d335432c70b580af0e8e1b3674a7c020d683aa5f73aaaedfdc55af904c21c"},
  };
  for (const auto& [bytes, hash] : all) {
    expect(hex(lib::http::sha256(bytes)) == hash, std::format("the hash of {} bytes", bytes.size()));
  }
}

// RFC 4231, and keys that end before, at and after the border of a block, as Python's `hmac` has them.
void a_signature_is_that_of_the_standard() {
  struct Case {
    std::string key;
    std::string bytes;
    std::string_view hash;
  };
  std::string counted;
  for (char byte = 1; byte <= 25; ++byte) counted += byte;
  const std::vector<Case> all{
      {std::string(20, '\x0b'), "Hi There", "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"},
      {"Jefe", "what do ya want for nothing?", "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"},
      {std::string(20, '\xaa'), std::string(50, '\xdd'),
       "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe"},
      {counted, std::string(50, '\xcd'), "82558a389a443c0ea4cc819899f2083a85f0faa3e578f8077a2e3ff46729665b"},
      {std::string(20, '\x0c'), "Test With Truncation",
       "a3b6167473100ee06e0c796c2955552bfa6f7c0a6a8aef8b93f860aab0cd20c5"},
      {std::string(131, '\xaa'), "Test Using Larger Than Block-Size Key - Hash Key First",
       "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"},
      {std::string(131, '\xaa'),
       "This is a test using a larger than block-size key and a larger than block-size data. The key needs to be hashed "
       "before being used by the HMAC algorithm.",
       "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2"},
      {std::string(63, 'k'), "abc", "23670528b6b8c55d2f8ef2f36c1f000cec7c23ec76881c485f2e89b5fe705cca"},
      {std::string(64, 'k'), "abc", "ae0c0e4a2340cf50185eb46aaa8723f4769153661612e212fb0d1fa3170c6202"},
      {std::string(65, 'k'), "abc", "ed378e5dfa30dc98814ba09b2e610d9b6af66054922ceef9480da094a3f11b2d"},
  };
  for (const auto& [key, bytes, hash] : all) {
    expect(hex(lib::http::hmac_sha256(key, bytes)) == hash,
           std::format("a key of {} bytes over {} bytes", key.size(), bytes.size()));
  }
}

// The examples of RFC 4648, and the two letters that are neither.
void base64_is_that_of_the_standard() {
  const std::vector<std::pair<std::string, std::string>> all{{"", ""},
                                                             {"f", "Zg=="},
                                                             {"fo", "Zm8="},
                                                             {"foo", "Zm9v"},
                                                             {"foob", "Zm9vYg=="},
                                                             {"fooba", "Zm9vYmE="},
                                                             {"foobar", "Zm9vYmFy"},
                                                             {"\xfb\xff\xfe", "+//+"}};
  for (const auto& [bytes, text] : all) {
    expect(lib::http::base64(bytes) == text && lib::http::from_base64(text) == bytes, "base64: " + text);
  }
}

void only_what_everybody_reaches_is_public() {
  for (const char* address : {"8.8.8.8", "172.15.0.1", "172.32.0.1", "100.128.0.1", "2606:4700::1111"}) {
    expect(lib::http::is_public(address), address);
  }
  for (const char* address :
       {"127.0.0.1", "0.0.0.0", "10.0.0.7", "172.16.0.1", "172.31.255.255", "169.254.169.254", "255.255.255.255",
        "::", "::1", "fe80::1%lo", "fd00::1", "::ffff:127.0.0.1", "::ffff:8.8.8.8", "64:ff9b::7f00:1",
        "2002:7f00:1::", "2001:db8::1", "2620:4f:8000::1", "localhost", ""}) {
    expect(!lib::http::is_public(address), address);
  }
}

// Why a call of a name that has these addresses is lost.
std::string why(int port, bool is_inside, const lib::http::Resolve& resolve) {
  try {
    static_cast<void>(lib::http::exchange({.method = "GET",
                                           .is_secure = false,
                                           .host = "a.example",
                                           .port = port,
                                           .target = "/",
                                           .headers = {},
                                           .body = "",
                                           .is_inside = is_inside},
                                          resolve));
    return "a reply";
  } catch (const lib::http::Lost& lost) {
    return std::string{lost.why};
  }
}

// Whoever owns a name says what its addresses are, and may say otherwise each time.
void a_name_leads_nobody_inside() {
  // It listens and answers nobody, so whoever comes here stays in its line.
  const lib::cli::UniqueFd here{::socket(AF_INET, SOCK_STREAM, 0)};
  sockaddr_in at{};
  at.sin_family = AF_INET;
  at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  socklen_t size = sizeof at;
  // NOLINTBEGIN(cppcoreguidelines-pro-type-reinterpret-cast): as POSIX has it.
  const bool is_there = ::bind(here.get(), reinterpret_cast<const sockaddr*>(&at), sizeof at) == 0 &&
                        ::listen(here.get(), 8) == 0 &&
                        ::getsockname(here.get(), reinterpret_cast<sockaddr*>(&at), &size) == 0;
  // NOLINTEND(cppcoreguidelines-pro-type-reinterpret-cast)
  expect(is_there, "a socket that listens");
  const int port = ntohs(at.sin_port);
  using Names = std::vector<std::string>;
  const std::vector<Names> all{{"127.0.0.1"}, {"::1"}, {"::ffff:127.0.0.1"}, {"8.8.8.8", "127.0.0.1"}};
  for (const Names& names : all) {
    expect(why(port, false, [&](const std::string&) { return names; }) == "inside", names.back());
  }
  int asked = 0;
  const auto turns = [&](const std::string&) {
    return ++asked == 1 ? Names{"::1"} : Names{"127.0.0.1"};
  };
  expect(why(port, true, turns) == "connect" && asked == 1, "it is looked up once, and goes to what it was told");
  // Asked with `poll`: not every system lets go of an `accept` that nobody comes to.
  pollfd line{.fd = here.get(), .events = POLLIN, .revents = 0};
  expect(::poll(&line, 1, 1) == 0, "nobody came here");
  expect(why(port, false, [](const std::string&) { return Names{}; }) == "address", "a name without an address");
}

}  // namespace

int main() {
  a_hash_is_that_of_the_standard();
  a_signature_is_that_of_the_standard();
  base64_is_that_of_the_standard();
  only_what_everybody_reaches_is_public();
  a_name_leads_nobody_inside();
  return failures == 0 ? 0 : 1;
}
