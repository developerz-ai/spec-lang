// The `cli` library's runtime for C++ (libs/cli/real/cpp): who sends the lines of what waits.
#include "lib/cli/waits/sender.hpp"

#include <unistd.h>

#include <cerrno>
#include <chrono>
#include <cstring>
#include <utility>

#include "lib/cli/out.hpp"

namespace lib::cli::waits {

namespace {

// How long it tries for the place before it looks whether it is told to end.
constexpr std::chrono::milliseconds kTry{200};

}  // namespace

void Sender::stay(const std::function<bool()>& is_told) {
  stays_ = true;
  const auto end = std::chrono::steady_clock::now() + kPatience;
  while (app_.path && !place_ && !is_told()) {
    if (auto place = acquire(*app_.path + ".out.lock", LockMode::Exclusive, kTry)) {
      place_ = *std::move(place);
    } else if (place.error() != StoreError::Contended || std::chrono::steady_clock::now() >= end) {
      throw Unstored{place.error()};
    }
  }
}

Left Sender::turn(const std::vector<Request*>& requests) {
  Left left = turns_.take(requests, said_, [&](const Left& left) {
    if (!app_.path || place_ || left.lines.empty()) return;
    if (auto place = acquire(*app_.path + ".out.lock", LockMode::Exclusive, std::chrono::milliseconds{0})) {
      place_ = *std::move(place);
    }
  });
  said_ = 0;
  return left;
}

void Sender::finish() {
  if (said_ == 0) return;
  turns_.wait_for(kPatience);
  try {
    turns_.sent(said_, [](const Left&) {});
    said_ = 0;
  } catch (const Unstored&) {
    // The next one says it again.
    return;
  }
}

std::vector<std::string> Sender::send(std::vector<std::string> lines) {
  if (app_.path && !place_) return {};
  while (!lines.empty()) {
    if (said_ < lines.size()) say({lines.begin() + static_cast<std::ptrdiff_t>(said_), lines.end()});
    said_ = lines.size();
    try {
      lines = sent(lines.size());
    } catch (const Unstored& unstored) {
      const bool is_later = unstored.error == StoreError::Unwritable || unstored.error == StoreError::Contended;
      if (!is_later || !stays_) throw;
      return lines;
    }
    said_ = 0;
  }
  return lines;
}

std::vector<std::string> Sender::sent(std::size_t count) {
  for (;;) {
    try {
      return turns_
          .sent(count, [&](const Left& left) {
        // Under the store's lock: whoever leaves a line after this finds the place free.
        if (left.lines.empty() && !stays_) place_.reset();
      }).lines;
    } catch (const Unstored& unstored) {
      // They were sent, so they have to go, however long others are at the store. Whoever stays has more to do meanwhile.
      if (unstored.error != StoreError::Contended || stays_) throw;
    }
  }
}

void say(const std::vector<std::string>& lines) {
  if (write_all(STDOUT_FILENO, text_of(lines))) return;
  // Whoever read it is gone. The lines that were not sent stay in the store.
  const std::string why = errno == EPIPE ? " is closed" : std::string{": "} + std::strerror(errno);
  throw Ended{failure("standard output" + why, kRefused)};
}

}  // namespace lib::cli::waits
