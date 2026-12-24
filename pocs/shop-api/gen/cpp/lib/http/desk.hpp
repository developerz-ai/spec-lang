// The `http` library's runtime for C++ (libs/http/real/cpp): between the requests and the world, which one thread has. A
// question is answered at once, a call waits for the next turn, and every call of a turn has its answer after the one
// write.
#ifndef LIB_HTTP_DESK_HPP
#define LIB_HTTP_DESK_HPP

#include <chrono>
#include <cstddef>
#include <expected>
#include <future>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "lib/cli/waits/sender.hpp"
#include "lib/http/request.hpp"

namespace lib::http {

// So many calls are written at once.
inline constexpr std::size_t kTogether = 256;

// What a request came to, and what the log says of it.
struct Done {
  Answer answer;
  // Who asked, as JSON, when that is an id.
  std::string by = {};
  // The code of a stop.
  std::string stop = {};
};

// A request on its way to be a call: who asks is looked up in the world that the call meets.
class Asking final : public cli::waits::Request {
 public:
  Asking(const Routes& routes, const rt::meta::Answers& answers, const Route& route,
         std::optional<std::pair<const Caller*, std::string>> key, std::expected<Said, Answer> said);

  bool is_done() const override {
    return done_.has_value();
  }
  void make(cli::waits::Held& held) override;
  bool stopped(const std::string& code) override;

  bool reads() const {
    return route_.reads();
  }
  Clock::duration waited() const {
    return Clock::now() - since_;
  }
  // What it came to in a turn that was not written.
  void forget() {
    done_.reset();
  }

  // Its connection waits for this.
  std::future<Done> done() {
    return told_.get_future();
  }
  void tell() {
    told_.set_value(*std::move(done_));
  }
  void tell(Answer answer) {
    told_.set_value({.answer = std::move(answer)});
  }

 private:
  Answer made(cli::waits::Held& held);
  // The value of `by`; throws Refused when nobody knows who asks.
  rt::Data caller(cli::waits::Held& held, const rt::meta::Type& type);

  const Routes& routes_;
  const rt::meta::Answers& answers_;
  const Route& route_;
  std::optional<std::pair<const Caller*, std::string>> key_;
  // What the request carries, or what is wrong with it.
  std::expected<Said, Answer> said_;
  Clock::time_point since_ = Clock::now();
  std::string by_;
  std::optional<Done> done_;
  std::promise<Done> told_;
};

// The calls that wait, and whoever makes the turns.
class Desk {
 public:
  // The bell rings at each reply from the outside.
  Desk(const cli::waits::App& app, const cli::waits::Bell& bell) : sender_(app, bell, std::chrono::milliseconds{0}) {}

  bool is_empty() const {
    return waiting_.empty();
  }
  bool has_room() const {
    return waiting_.size() < kTogether;
  }
  cli::waits::Sender& sender() {
    return sender_;
  }

  // Answers a question at once. When something is due first, or another process has the store, it waits like any other.
  void ask(std::unique_ptr<Asking> asking);
  // The first turn: what is due comes first, and a store that nobody can read is told before anybody asks.
  cli::waits::Left first();
  // One turn with the calls that wait; what it throws the server cannot live with.
  cli::waits::Left turn();

 private:
  using Askings = std::vector<std::unique_ptr<Asking>>;

  cli::waits::Left with(const Askings& askings);
  // A turn may have had no room for some: they are the first of the next.
  void answer(Askings askings);
  cli::waits::Left unstored(Askings askings, cli::StoreError error);
  // One of them does not fit into the store, and the others do.
  cli::waits::Left one_by_one(Askings askings);

  cli::waits::Sender sender_;
  Askings waiting_;
};

}  // namespace lib::http

#endif  // LIB_HTTP_DESK_HPP
