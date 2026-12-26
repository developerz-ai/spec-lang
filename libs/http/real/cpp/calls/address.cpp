// The `http` library's runtime for C++ (libs/http/real/cpp): whether everybody reaches an address, and a host as
// it is written. The tables are those of libs/http/contract.slg.
#include "lib/http/calls/address.hpp"

#include <arpa/inet.h>

#include <algorithm>
#include <array>
#include <cstddef>
#include <optional>
#include <ranges>
#include <string_view>

namespace lib::http {

namespace {

// What is special of IPv4.
constexpr std::array kKept4{
    std::string_view{"0.0.0.0/8"},       std::string_view{"10.0.0.0/8"},     std::string_view{"100.64.0.0/10"},
    std::string_view{"127.0.0.0/8"},     std::string_view{"169.254.0.0/16"}, std::string_view{"172.16.0.0/12"},
    std::string_view{"192.0.0.0/24"},    std::string_view{"192.0.2.0/24"},   std::string_view{"192.31.196.0/24"},
    std::string_view{"192.52.193.0/24"}, std::string_view{"192.88.99.0/24"}, std::string_view{"192.168.0.0/16"},
    std::string_view{"192.175.48.0/24"}, std::string_view{"198.18.0.0/15"},  std::string_view{"198.51.100.0/24"},
    std::string_view{"203.0.113.0/24"},  std::string_view{"224.0.0.0/4"},    std::string_view{"240.0.0.0/4"},
};

// What IANA has given out of IPv6, and what is special of it.
constexpr std::array kGiven6{
    std::string_view{"2001:200::/23"},  std::string_view{"2001:400::/22"},  std::string_view{"2001:800::/21"},
    std::string_view{"2001:1200::/23"}, std::string_view{"2001:1400::/22"}, std::string_view{"2001:1800::/21"},
    std::string_view{"2001:2000::/19"}, std::string_view{"2001:4000::/21"}, std::string_view{"2001:4800::/22"},
    std::string_view{"2001:4c00::/23"}, std::string_view{"2001:5000::/20"}, std::string_view{"2001:8000::/18"},
    std::string_view{"2003::/18"},      std::string_view{"2400::/11"},      std::string_view{"2600::/12"},
    std::string_view{"2610::/23"},      std::string_view{"2620::/23"},      std::string_view{"2630::/12"},
    std::string_view{"2800::/12"},      std::string_view{"2a00::/11"},      std::string_view{"2c00::/12"},
};
constexpr std::array kKept6{
    std::string_view{"2001:db8::/32"},
    std::string_view{"2620:4f:8000::/48"},
};

// The names that nobody can register, and what networks and their resolvers call themselves.
constexpr std::array kKeptNames{
    std::string_view{"alt"},   std::string_view{"arpa"},      std::string_view{"invalid"},
    std::string_view{"local"}, std::string_view{"localhost"}, std::string_view{"onion"},
    std::string_view{"test"},  std::string_view{"internal"},  std::string_view{"corp"},
    std::string_view{"home"},  std::string_view{"mail"},      std::string_view{"intranet"},
    std::string_view{"lan"},   std::string_view{"private"},   std::string_view{"localdomain"},
    std::string_view{"svc"},   std::string_view{"consul"}};

bool is_letter(char c) {
  return c >= 'a' && c <= 'z';
}

bool is_label(std::string_view label) {
  const auto is_sign = [](char c) {
    return is_letter(c) || (c >= '0' && c <= '9') || c == '-';
  };
  return !label.empty() && label.size() <= 63 && std::ranges::all_of(label, is_sign) && !label.starts_with('-') &&
         !label.ends_with('-');
}

struct Bytes {
  std::array<unsigned char, 16> all{};
  bool is_4 = false;
};

std::optional<Bytes> bytes_of(const std::string& address) {
  Bytes bytes;
  bytes.is_4 = ::inet_pton(AF_INET, address.c_str(), bytes.all.data()) == 1;
  // The network card behind a `%` says nothing of who reaches it.
  const std::string plain = address.substr(0, address.find('%'));
  if (bytes.is_4 || ::inet_pton(AF_INET6, plain.c_str(), bytes.all.data()) == 1) return bytes;
  return std::nullopt;
}

// Whether a network, `10.0.0.0/8`, holds the address: its first bits are the same.
bool holds(std::string_view net, const Bytes& address) {
  const std::size_t at = net.find('/');
  const auto first = bytes_of(std::string{net.substr(0, at)});
  const std::size_t bits = std::stoul(std::string{net.substr(at + 1)});
  if (!first || first->is_4 != address.is_4) return false;
  for (std::size_t i = 0; i < bits; ++i) {
    const unsigned mask = 0x80U >> (i % 8);
    if ((first->all.at(i / 8) & mask) != (address.all.at(i / 8) & mask)) return false;
  }
  return true;
}

}  // namespace

bool is_public(const std::string& address) {
  const auto bytes = bytes_of(address);
  if (!bytes) return false;
  const auto is_in = [&](std::string_view net) {
    return holds(net, *bytes);
  };
  if (bytes->is_4) return std::ranges::none_of(kKept4, is_in);
  return std::ranges::any_of(kGiven6, is_in) && std::ranges::none_of(kKept6, is_in);
}

bool is_public_host(std::string_view host) {
  if (host.starts_with('[')) return is_public(std::string{host.substr(1, host.size() - 2)});
  if (host.find_first_not_of("0123456789.") == std::string_view::npos) return is_public(std::string{host});
  const std::size_t dot = host.rfind('.');
  if (dot == std::string_view::npos || host.size() > 253) return false;
  const std::string_view last = host.substr(dot + 1);
  // No number, and none that is kept.
  if (last.size() < 2 || !std::ranges::all_of(last, is_letter) || std::ranges::contains(kKeptNames, last)) return false;
  return std::ranges::all_of(std::views::split(host, '.'),
                             [](const auto& label) { return is_label({label.begin(), label.end()}); });
}

}  // namespace lib::http
