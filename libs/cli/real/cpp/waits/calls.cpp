// The `cli` library's runtime for C++ (libs/cli/real/cpp): the calls to the outside that this process makes.
#include "lib/cli/waits/calls.hpp"

#include <fcntl.h>
#include <poll.h>
#include <unistd.h>

#include <algorithm>
#include <array>
#include <cerrno>
#include <cstring>
#include <exception>
#include <map>
#include <mutex>
#include <system_error>
#include <utility>

#include "lib/cli/shell.hpp"
#include "lib/cli/waits/threads.hpp"
#include "lib/cli/waits/turn.hpp"
#include "rt/text.hpp"

namespace lib::cli::waits {

namespace {

// How many calls of one process are out at a time.
constexpr std::size_t kMost = 32;

[[noreturn]] void refuse() {
  throw Ended{failure(std::string{"a pipe: "} + std::strerror(errno), kRefused)};
}

}  // namespace

// ---- the bell ----

Bell::Bell() {
  std::array<int, 2> ends{};
  if (::pipe(ends.data()) != 0) refuse();
  out_ = UniqueFd{ends[0]};
  in_ = UniqueFd{ends[1]};
  if (::fcntl(ends[0], F_SETFL, O_NONBLOCK) != 0 || ::fcntl(ends[1], F_SETFL, O_NONBLOCK) != 0) refuse();
}

void Bell::ring(int end) {
  // When it cannot take one more byte, there is one to read already.
  [[maybe_unused]] const ssize_t written = ::write(end, "!", 1);
}

void Bell::wait(std::chrono::milliseconds time) const {
  struct pollfd readable{.fd = out_.get(), .events = POLLIN, .revents = 0};
  const int ready = ::poll(&readable, 1, static_cast<int>(time.count()));
  if (ready < 0 && errno != EINTR) refuse();
  std::array<char, 64> heard{};
  while (ready > 0 && ::read(out_.get(), heard.data(), heard.size()) > 0) {
  }
}

// ---- the calls ----

struct Calls::Post {
  std::mutex lock;
  // The replies that no turn has seen, by ticket.
  std::vector<std::pair<std::uint64_t, std::optional<rt::Data>>> came;
  // Where to ring; none when nobody listens any more.
  int bell;

  void bring(std::uint64_t ticket, std::optional<rt::Data> reply) {
    const std::scoped_lock held{lock};
    came.emplace_back(ticket, std::move(reply));
    if (bell >= 0) Bell::ring(bell);
  }
};

Calls::Calls(const std::optional<std::string>& path, const rt::meta::Waits& waits, const Bell& bell)
    : path_(path.value_or("")), waits_(waits), post_(std::make_shared<Post>()) {
  post_->bell = bell.end();
}

Calls::~Calls() {
  const std::scoped_lock held{post_->lock};
  post_->bell = -1;
}

bool Calls::has_room() const {
  return !is_closed_ && out_.size() < kMost;
}

bool Calls::is_ready() const {
  {
    const std::scoped_lock held{post_->lock};
    if (!post_->came.empty()) return true;
  }
  if (std::ranges::any_of(out_, [](const Flight& flight) { return flight.came.has_value(); })) return true;
  try {
    return has_room() && std::ranges::any_of(others_, [&](rt::Int number) { return lock_of(number).has_value(); });
  } catch (const Unstored&) {
    // Where nobody can look, they live.
    return false;
  }
}

std::optional<Lock> Calls::lock_of(rt::Int number) const {
  auto lock =
      acquire(path_ + ".call." + rt::to_string(number) + ".lock", LockMode::Exclusive, std::chrono::milliseconds{0});
  if (lock) return *std::move(lock);
  if (lock.error() != StoreError::Contended) throw Unstored{lock.error()};
  return std::nullopt;
}

void Calls::hear() {
  const std::scoped_lock held{post_->lock};
  for (auto& [ticket, reply] : std::exchange(post_->came, {})) {
    const auto flight = std::ranges::find(out_, ticket, &Flight::ticket);
    if (flight != out_.end()) flight->came = std::move(reply);
  }
}

Calls::State Calls::before() {
  hear();
  return {.out = out_, .taken = taken_, .others = others_};
}

void Calls::go_back(State before) {
  out_ = std::move(before.out);
  taken_ = std::move(before.taken);
  others_ = std::move(before.others);
}

void Calls::arrive(rt::Tasks& world) {
  for (const Flight& flight : out_) {
    if (!flight.came) continue;
    const auto& reply = *flight.came;
    // It is gone when another process has done what the run needed no reply for.
    auto& calls = world.outside.calls;
    const auto call = std::ranges::find_if(calls, [&](const auto& c) { return flight.is(c) && c.by == own_; });
    if (call == calls.end()) continue;
    const auto& ask = *std::ranges::find(waits_.asks, call->name, &rt::meta::Ask::name);
    const auto& type = (*ask.result)();
    if (reply && type.conforms && !type.conforms(*reply)) {
      rt::stop("E-CLAIM", "`" + call->name + "` gave a value that is not of its type");
    }
    world.arrive(*call, reply ? std::optional{ask.reply_of(*reply)} : std::nullopt);
  }
}

bool Calls::is_idle(const rt::Tasks& world) const {
  return std::ranges::any_of(world.outside.calls, [&](const auto& call) {
    return !call.by || (call.by != own_ && lock_of(*call.by).has_value());
  });
}

void Calls::take(rt::Tasks& world) {
  auto& calls = world.outside.calls;
  // A run that has taken a reply waits for it no more. One that the turn had no room for hears it in the next.
  std::erase_if(out_, [&](const Flight& flight) {
    return std::ranges::none_of(calls, [&](const auto& call) { return flight.is(call) && call.by == own_; });
  });
  std::map<rt::Int, bool> lives;
  std::vector<rt::Outgoing*> free;
  for (auto& call : calls) {
    if (!call.by) {
      free.push_back(&call);
    } else if (call.by == own_) {
      // A process that had the number before this one is dead.
      if (std::ranges::none_of(out_, [&](const Flight& flight) { return flight.is(call); })) free.push_back(&call);
    } else {
      const auto known = lives.find(*call.by);
      const bool is_living = known == lives.end() ? !lock_of(*call.by) : known->second;
      lives.insert_or_assign(*call.by, is_living);
      if (!is_living) free.push_back(&call);
    }
  }
  others_.clear();
  for (const auto& [number, is_living] : lives) {
    if (is_living) others_.push_back(number);
  }
  for (const rt::Outgoing* call : free) {
    const auto& ask = *std::ranges::find(waits_.asks, call->name, &rt::meta::Ask::name);
    const auto args = ask.data_of(call->args);
    for (std::size_t i = 0; i < args.size(); ++i) {
      const auto& type = (*ask.params[i].type)();
      if (type.conforms && !type.conforms(args[i])) {
        rt::stop("E-CLAIM", "`" + call->name + "` is asked with a value that is not of its type");
      }
    }
  }
  if (is_closed_ || free.empty()) return;
  for (rt::Int number{1}; !own_; number = number + rt::Int{1}) {
    if ((held_ = lock_of(number))) own_ = number;
  }
  for (rt::Outgoing* call : free) {
    if (out_.size() == kMost) return;
    call->by = own_;
    const auto& ask = *std::ranges::find(waits_.asks, call->name, &rt::meta::Ask::name);
    const auto& task = *std::ranges::find(waits_.tasks, call->run.task, &rt::meta::Task::number);
    rt::meta::Key key{.run = task.qualified + "/" + world.said(*call) + "/", .store = world.counters().seed};
    for (std::size_t i = 0; i < call->step.size(); ++i) key.run += (i > 0 ? "." : "") + rt::to_string(call->step[i]);
    out_.push_back({++last_, call->run, call->step});
    auto made = [post = post_, ticket = last_, name = call->name, make = ask.make, key = std::move(key),
                 args = ask.data_of(call->args)] {
      std::optional<rt::Data> reply;
      // One that throws says why, and gave no reply.
      try {
        reply = make(name, key, args);
      } catch (const rt::Stop& stopped) {
        write_all(STDERR_FILENO, "error: " + name + ": " + stopped.code + "\n");
      } catch (const std::exception& raised) {
        write_all(STDERR_FILENO, "error: " + name + ": " + bug_of(raised) + "\n");
      }
      post->bring(ticket, std::move(reply));
    };
    taken_.push_back({.ticket = last_, .name = call->name, .make = std::move(made)});
  }
}

void Calls::go_out() {
  for (auto& [ticket, name, make] : std::exchange(taken_, {})) {
    try {
      start_thread(std::move(make));
    } catch (const std::system_error& why) {
      write_all(STDERR_FILENO, "error: " + name + ": " + why.what() + "\n");
      post_->bring(ticket, std::nullopt);
    }
  }
}

}  // namespace lib::cli::waits
