// The `http` library's runtime for C++ (libs/http/real/cpp): between the requests and the world.
#include "lib/http/desk.hpp"

#include <algorithm>
#include <iterator>
#include <thread>
#include <utility>

#include "lib/cli/codec.hpp"

namespace lib::http {

namespace {

using cli::StoreError;
using cli::waits::Held;
using cli::waits::Left;
using cli::waits::Unstored;
using rt::meta::Kind;
using rt::meta::Type;

// The pause between two tries of a lock, and of a store that cannot be written.
constexpr std::chrono::milliseconds kPause{20};
constexpr std::chrono::seconds kLongPause{1};

// After a turn that did nothing.
Left nothing() {
  Left left;
  left.more = true;
  return left;
}

Answer unknown(const std::vector<Caller>& callers) {
  std::string names;
  for (const Caller& caller : callers) {
    if (!names.empty()) names += ", ";
    names += caller.in == KeyIn::bearer   ? "Bearer"
             : caller.in == KeyIn::cookie ? "Key in=\"cookie\""
                                          : "Key in=\"header\"";
  }
  Answer answer = wrong(401, "Unauthorized");
  answer.headers.emplace_back("WWW-Authenticate", names);
  return answer;
}

}  // namespace

Asking::Asking(const Routes& routes, const rt::meta::Answers& answers, const Route& route,
               std::optional<std::pair<const Caller*, std::string>> key, std::expected<Said, Answer> said)
    : routes_(routes), answers_(answers), route_(route), key_(std::move(key)), said_(std::move(said)) {}

void Asking::make(Held& held) {
  by_.clear();
  Answer answer;
  try {
    answer = made(held);
  } catch (const Refused& refused) {
    answer = refused.answer;
  } catch (const rt::Failure& failure) {
    answer = refused(failure, answers_);
  }
  done_ = Done{.answer = std::move(answer), .by = by_};
}

bool Asking::stopped(const std::string& code) {
  done_ = Done{.answer = http::stopped(), .by = by_, .stop = code};
  return true;
}

Answer Asking::made(Held& held) {
  // Who asks comes first: nobody else is told what is wrong with their request.
  std::optional<rt::Data> by;
  if (route_.by) by = caller(held, route_.by->type());
  if (!said_) throw Refused{said_.error()};
  const auto values = arguments(route_, *said_, std::move(by));
  return given((*route_.called->result)(), held.call(*route_.called, values));
}

rt::Data Asking::caller(Held& held, const Type& type) {
  const bool may_lack = type.kind == Kind::Option;
  if (!key_ && may_lack) return rt::Data::none();
  if (!key_) throw Refused{unknown(routes_.callers)};
  rt::Data whose = rt::Data::none();
  try {
    whose = held.call(*key_->first->who, rt::meta::Args{rt::Data{key_->second}});
  } catch (const rt::Failure&) {
    // Then it is nobody's.
    throw Refused{unknown(routes_.callers)};
  }
  if (whose.is_none()) throw Refused{unknown(routes_.callers)};
  const Type& of = may_lack ? (*type.args.at(0))() : type;
  // An id says nothing of whoever has it; any other value may be one that nobody writes down.
  if (of.wanted.starts_with("Id[")) cli::encode(by_, of, whose.some(), cli::Digits::all);
  return may_lack ? whose : whose.some();
}

void Desk::ask(std::unique_ptr<Asking> asking) {
  if (asking->reads()) {
    try {
      sender_.turns().look(*asking);
    } catch (const Unstored&) {
      asking->forget();
    }
    if (asking->is_done()) return asking->tell();
  }
  waiting_.push_back(std::move(asking));
}

Left Desk::first() {
  const auto end = Clock::now() + kPatience;
  for (;;) {
    try {
      return sender_.turn({});
    } catch (const Unstored& unstored) {
      if (unstored.error != StoreError::Contended || Clock::now() >= end) throw;
    }
    std::this_thread::sleep_for(kPause);
  }
}

Left Desk::turn() {
  Askings askings = std::exchange(waiting_, {});
  try {
    Left left = with(askings);
    answer(std::move(askings));
    return left;
  } catch (const Unstored& why) {
    return unstored(std::move(askings), why.error);
  }
}

Left Desk::with(const Askings& askings) {
  std::vector<cli::waits::Request*> requests;
  for (const auto& asking : askings) {
    asking->forget();
    requests.push_back(asking.get());
  }
  return sender_.turn(requests);
}

void Desk::answer(Askings askings) {
  for (auto& asking : askings) {
    if (asking->is_done()) {
      asking->tell();
    } else {
      waiting_.push_back(std::move(asking));
    }
  }
}

Left Desk::unstored(Askings askings, StoreError error) {
  switch (error) {
    case StoreError::Contended:
      // Nothing was done. Whoever has waited too long is told.
      for (auto& asking : askings) {
        if (asking->waited() > kPatience) {
          asking->tell(http::unstored(error));
        } else {
          waiting_.push_back(std::move(asking));
        }
      }
      std::this_thread::sleep_for(kPause);
      return nothing();
    case StoreError::Full:
      if (askings.size() > 1) return one_by_one(std::move(askings));
      if (askings.empty()) throw Unstored{error};
      break;
    case StoreError::Unwritable:
      if (askings.empty()) std::this_thread::sleep_for(kLongPause);
      break;
    case StoreError::Unreadable:
      for (auto& asking : askings) asking->tell(http::unstored(error));
      throw Unstored{error};
  }
  for (auto& asking : askings) asking->tell(http::unstored(error));
  return nothing();
}

Left Desk::one_by_one(Askings askings) {
  for (auto& asking : askings) {
    Askings one;
    one.push_back(std::move(asking));
    try {
      with(one);
      answer(std::move(one));
    } catch (const Unstored& why) {
      if (why.error == StoreError::Contended) {
        waiting_.push_back(std::move(one.front()));
      } else {
        one.front()->tell(http::unstored(why.error));
      }
    }
  }
  return nothing();
}

}  // namespace lib::http
