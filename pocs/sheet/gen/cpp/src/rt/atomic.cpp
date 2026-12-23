// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/atomic.hpp"

namespace rt {

void Atomic::take_back() noexcept {
  const Level failed = levels_.back();
  levels_.pop_back();
  while (entries_.size() > failed.entries) {
    entries_.back()->take_back();
    entries_.pop_back();
  }
  whole_.resize(failed.whole);
}

void Atomic::keep() {
  const Level done = levels_.back();
  levels_.pop_back();
  if (levels_.empty()) {
    entries_.clear();
    whole_.clear();
    return;
  }
  // What the enclosing rule keeps whole already needs no second entry.
  const Level outer = levels_.back();
  const auto kept = [&](const void* state) {
    return keeps_whole(outer.whole, done.whole, state);
  };
  const auto entries = entries_.begin() + static_cast<std::ptrdiff_t>(done.entries);
  entries_.erase(std::remove_if(entries, entries_.end(), [&](const auto& e) { return kept(e->state()); }),
                 entries_.end());
  const auto whole = whole_.begin() + static_cast<std::ptrdiff_t>(done.whole);
  whole_.erase(std::remove_if(whole, whole_.end(), kept), whole_.end());
  // Rules called in a loop add up like writes do: past the limit the states they wrote are kept whole.
  const std::size_t end = entries_.size();
  if (end - outer.entries <= kParts) return;
  for (std::size_t i = done.entries; i < end; ++i) {
    if (keeps_whole(outer.whole, whole_.size(), entries_[i]->state())) continue;
    if (auto entry = entries_[i]->whole()) {
      whole_.push_back(entry->state());
      entries_.push_back(std::move(entry));
    }
  }
}

}  // namespace rt
