// The `http` library's runtime for C++ (libs/http/real/cpp): between the requests and the world.
#include "lib/http/desk.hpp"

#include <algorithm>
#include <iterator>
#include <thread>
#include <utility>

#include "lib/cli/codec.hpp"
#include "lib/cli/waits/main.hpp"

namespace lib::http {

namespace {

using cli::StoreError;
using cli::waits::Held;
using cli::waits::Left;
using cli::waits::Unstored;
using rt::meta::Kind;
using rt::meta::Type;

// The pause between two tries of a lock.
constexpr std::chrono::milliseconds kPause{20};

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

Asking::Asking(const Routes& routes, const rt::meta::App& app, const Route& route,
               std::optional<std::pair<const Caller*, std::string>> key, Sent sent)
    : routes_(routes), app_(app), route_(route), key_(std::move(key)), sent_(std::move(sent)) {}

void Asking::make(Held& held) {
  by_.clear();
  Answer answer;
  try {
    answer = made(held);
  } catch (const Refused& refused) {
    answer = refused.answer;
  } catch (const rt::Failure& failure) {
    answer = refused(failure, app_);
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
  const auto values = arguments(route_, sent_, std::move(by));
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
  // An id says nothing of whoever has it, where no label says otherwise; any other value may be one that nobody writes down.
  if (of.wanted.starts_with("Id[") && !route_.hides_caller) cli::encode(by_, of, whose.some(), cli::Digits::all);
  return may_lack ? whose : whose.some();
}

void Desk::ask(std::unique_ptr<Asking> asking) {
  if (asking->reads()) {
    try {
      if (sender_.turns().look(*asking, true)) return asking->tell();
    } catch (const Unstored&) {
      // Another process has the store: then it waits like any other.
    }
    asking->forget();
  }
  waiting_.push_back(std::move(asking));
}

std::optional<Left> Desk::first(const std::function<bool()>& is_told) {
  while (!is_told()) {
    try {
      return sender_.turn({});
    } catch (const Unstored& why) {
      // It is tried again when it listens: whoever asks for no write has an answer.
      if (why.error == StoreError::Unwritable) return nothing();
      if (why.error != StoreError::Contended) throw;
    }
    std::this_thread::sleep_for(kPause);
  }
  return std::nullopt;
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
      if (askings.empty()) std::this_thread::sleep_for(cli::waits::kPause);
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
