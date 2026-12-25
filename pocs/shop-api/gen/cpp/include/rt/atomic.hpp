// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// How a rule stays atomic without a copy of the world. Every write of a state inside a rule first keeps what
// puts the old value back; a rule that fails runs those entries, newest first, and the outermost rule that ends
// well forgets them. So a rule costs what it writes, and never more than one copy of each state it writes.
#ifndef RT_ATOMIC_HPP
#define RT_ATOMIC_HPP

#include <algorithm>
#include <atomic>
#include <concepts>
#include <cstddef>
#include <exception>
#include <functional>
#include <memory>
#include <type_traits>
#include <utility>
#include <vector>

#include "rt/collections.hpp"

namespace rt {

// A place inside a state: `Place{world.boards, [no](auto& boards) -> auto& { return at(boards, no).rows; }}`.
// The path owns its keys and is walked again when the write is taken back: an address inside a collection does
// not outlive a change of that collection.
template <class S, class Path>
struct Place {
  S& state;
  Path path;
};
template <class S, class Path>
Place(S&, Path) -> Place<S, Path>;

// What a machine is made of: the writes of its states, and the step that takes them back.
class Atomic {
 public:
  // One rule call: from here to the end of the scope. Left by an exception, every write since is taken back.
  class Step {
   public:
    explicit Step(Atomic& machine) : machine_(machine), thrown_(std::uncaught_exceptions()) {
      machine_.open();
    }
    ~Step() {
      if (is_cancelled_ || std::uncaught_exceptions() > thrown_) {
        machine_.take_back();
      } else {
        machine_.keep();
      }
    }
    Step(const Step&) = delete;
    Step& operator=(const Step&) = delete;

    // It ends well, and what it wrote is taken back all the same.
    void cancel() {
      is_cancelled_ = true;
    }

   private:
    Atomic& machine_;
    int thrown_;
    bool is_cancelled_ = false;
  };

  [[nodiscard]] Step atomic() {
    return Step{*this};
  }

  // ---- writes: of a state (`assign(world.count, n)`), or of a Place inside one ----

  // `state = value`: the old value moves into its entry, so a write of a whole state copies nothing.
  template <class S>
  void assign(S& state, std::type_identity_t<S> value) {
    if (must_keep(state)) add_whole(state, std::move(state));
    state = std::move(value);
  }
  template <class S, class Path, class T>
  void assign(Place<S, Path> place, T value) {
    auto&& target = place.path(place.state);
    if (may_add_part(place.state)) {
      add_part(place.state,
               [path = place.path, old = T(std::move(target))](S& state) mutable { path(state) = std::move(old); });
    }
    target = std::move(value);
  }

  // `map[key] = value`: added, or replaced.
  template <class At, class K, class V>
  void put(At&& at, K key, V value) {
    auto place = place_of(at);
    auto& map = place.path(place.state);
    const auto found = map.find(key);
    if (found == map.end()) {
      if (may_add_part(place.state)) {
        add_part(place.state, [path = place.path, key](auto& state) { path(state).erase(key); });
      }
      map.emplace(std::move(key), std::move(value));
      return;
    }
    if (may_add_part(place.state)) {
      add_part(place.state, [path = place.path, key = std::move(key), old = std::move(found->second)](
                                auto& state) mutable { path(state).find(key)->second = std::move(old); });
    }
    found->second = std::move(value);
  }
  // Of a Set.
  template <class At, class T>
  void insert(At&& at, T item) {
    auto place = place_of(at);
    auto& set = place.path(place.state);
    if (set.contains(item)) return;
    if (may_add_part(place.state)) {
      add_part(place.state, [path = place.path, item](auto& state) { path(state).erase(item); });
    }
    set.insert(std::move(item));
  }
  // Of a Set by element, of a Map by key.
  template <class At, class K>
  void erase(At&& at, const K& key) {
    auto place = place_of(at);
    auto& from = place.path(place.state);
    const auto found = from.find(key);
    if (found == from.end()) return;
    if (may_add_part(place.state)) {
      add_part(place.state, [path = place.path, node = from.extract(found)](auto& state) mutable {
        path(state).insert(std::move(node));
      });
    } else {
      from.erase(found);
    }
  }

  template <class At, class T>
  void push(At&& at, T item) {
    auto place = place_of(at);
    auto& list = place.path(place.state);
    if (may_add_part(place.state)) {
      add_part(place.state, [path = place.path](auto& state) { path(state).pop_back(); });
    }
    list.push_back(std::move(item));
  }
  // `item` put before `index` (0..=size); outside fails Missing.
  template <class At, class T>
  void insert_at(At&& at, Int index, T item) {
    auto place = place_of(at);
    auto& list = place.path(place.state);
    if (index.index(list.size() + 1) > list.size()) missing();
    if (may_add_part(place.state)) {
      add_part(place.state, [path = place.path, index](auto& state) { rt::remove_at(path(state), index); });
    }
    rt::insert_at(list, index, std::move(item));
  }
  // The item at `index` removed; outside fails Missing.
  template <class At>
  void remove_at(At&& at, Int index) {
    auto place = place_of(at);
    auto& list = place.path(place.state);
    typename std::remove_reference_t<decltype(list)>::value_type item = rt::at(list, index);
    if (may_add_part(place.state)) {
      add_part(place.state, [path = place.path, index, item = std::move(item)](auto& state) mutable {
        rt::insert_at(path(state), index, std::move(item));
      });
    }
    rt::remove_at(list, index);
  }

  // One step on a `Shared`; what it held before is put back as any other value is.
  template <class At, class T>
  void store(At&& at, T value, std::memory_order order) {
    held(place_of(at)).store(value, order);
  }
  template <class At, class T>
  auto fetch_add(At&& at, T n, std::memory_order order) {
    return held(place_of(at)).fetch_add(n, order);
  }
  template <class At, class T>
  void replace_if(At&& at, T old, T value, std::memory_order order) {
    held(place_of(at)).replace_if(old, value, order);
  }

  // A handler about to do something: what it was before the rule used it is kept once per rule.
  template <class H>
  H& use(std::unique_ptr<H>& handler) {
    if (must_keep(handler)) add_whole(handler, handler->clone());
    return *handler;
  }

 private:
  // One write that can be taken back.
  class Entry {
   public:
    virtual ~Entry() = default;
    virtual void take_back() = 0;
    // An entry that puts the entry's whole state back as it is now; none when this one does already.
    virtual std::unique_ptr<Entry> whole() const {
      return nullptr;
    }
    // Which state it writes, by its address in the machine.
    virtual const void* state() const = 0;
  };
  template <class S>
  class Whole final : public Entry {
   public:
    Whole(S& state, S old) : state_(state), old_(std::move(old)) {}
    void take_back() override {
      state_ = std::move(old_);
    }
    const void* state() const override {
      return &state_;
    }

   private:
    S& state_;
    S old_;
  };
  // What the writes inside one state have in common: a write has a type of its own, and little is made for each.
  template <class S>
  class Inside : public Entry {
   public:
    explicit Inside(S& state) : state_(state) {}
    std::unique_ptr<Entry> whole() const override {
      return std::make_unique<Whole<S>>(state_, state_);
    }
    const void* state() const override {
      return &state_;
    }

   protected:
    S& state_;
  };
  template <class S, class F>
  class Part final : public Inside<S> {
   public:
    Part(S& state, F back) : Inside<S>(state), back_(std::move(back)) {}
    void take_back() override {
      back_(this->state_);
    }

   private:
    F back_;
  };

  // An open rule: where its entries start, and where the states it keeps whole do.
  struct Level {
    std::size_t entries;
    std::size_t whole;
  };

  // Past this many entries a rule keeps the states it still writes whole: a loop that writes one place a
  // million times keeps it once.
  static constexpr std::size_t kParts = 64;

  // What a write names: a Place as it is, a state as the place that is all of it.
  template <class S, class Path>
  static Place<S, Path> place_of(Place<S, Path> at) {
    return at;
  }
  template <class S>
  static Place<S, std::identity> place_of(S& at) {
    return {at, {}};
  }

  // The `Shared` at the place, once what it holds is kept.
  template <class S, class Path>
  decltype(auto) held(Place<S, Path> place) {
    if (may_add_part(place.state)) {
      add_part(place.state, [path = place.path, old = place.path(place.state).get()](S& state) {
        path(state).store(old, std::memory_order_relaxed);
      });
    }
    return place.path(place.state);
  }

  // Whether a write of `state` can still need its old value: inside a rule that does not keep it whole yet.
  bool must_keep(const auto& state) const {
    return !levels_.empty() && !keeps_whole(levels_.back().whole, whole_.size(), &state);
  }
  // The same for a write inside `state`. A rule with many entries keeps the state whole here instead.
  template <class S>
  bool may_add_part(S& state) {
    if (!must_keep(state)) return false;
    if (entries_.size() - levels_.back().entries < kParts) return true;
    add_whole(state, S(state));
    return false;
  }
  bool keeps_whole(std::size_t from, std::size_t to, const void* state) const {
    const auto begin = whole_.begin() + static_cast<std::ptrdiff_t>(from);
    const auto end = whole_.begin() + static_cast<std::ptrdiff_t>(to);
    return std::find(begin, end, state) != end;
  }
  template <class S>
  void add_whole(S& state, S old) {
    entries_.push_back(std::make_unique<Whole<S>>(state, std::move(old)));
    whole_.push_back(&state);
  }
  template <class S, class F>
  void add_part(S& state, F back) {
    // Without a `unique_ptr` of each such type, which would be most of what a compiler does for a write.
    entries_.push_back(std::unique_ptr<Entry>(new Part<S, F>(state, std::move(back))));
  }

  void open() {
    levels_.push_back({entries_.size(), whole_.size()});
  }
  // The innermost rule failed.
  void take_back() noexcept;
  // The innermost rule ended well: its entries are the enclosing rule's, or nobody's.
  void keep();

  std::vector<std::unique_ptr<Entry>> entries_;
  std::vector<const void*> whole_;
  std::vector<Level> levels_;
};

}  // namespace rt

#endif  // RT_ATOMIC_HPP
