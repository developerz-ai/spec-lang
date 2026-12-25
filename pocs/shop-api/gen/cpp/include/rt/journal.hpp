// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// The journal of a run as `Data` and back, for the store of an app. An entry is the fields of its variant: what the step
// gave, or when a block began.
#ifndef RT_JOURNAL_HPP
#define RT_JOURNAL_HPP

#include <type_traits>
#include <utility>
#include <variant>

#include "rt/data.hpp"
#include "rt/outcome.hpp"

namespace rt::journal {

// A failure and back: its name and its data.
using Told = Data (*)(const Failure& failure);
using Read = Failure (*)(const Data& data);

template <class Entry>
Data written(const Entry& entry, Told told) {
  return std::visit([&](const auto& made) {
    if constexpr (requires { made.gave; }) {
      const Data of = made.gave.ok() ? to_data(made.gave.value()) : told(made.gave.failure());
      return Data::fields(entry.alt.index(), {Data::fields(made.gave.ok() ? 0 : 1, {of})});
    } else {
      return Data::fields(entry.alt.index(), {to_data(made.at)});
    }
  }, entry.alt);
}

template <class Entry, std::size_t I>
Entry variant_of(const Data& data, Read read) {
  using Made = std::variant_alternative_t<I, decltype(Entry::alt)>;
  const Data& of = data.values().at(0);
  if constexpr (requires(Made made) { made.gave; }) {
    using Gave = decltype(Made::gave);
    const Data& value = of.values().at(0);
    if (of.variant() == 0) return Entry{Made{Gave::of(from<typename Gave::Value>(value))}};
    return Entry{Made{Gave::refused(read(value))}};
  } else {
    return Entry{Made{from<decltype(Made::at)>(of)}};
  }
}

template <class Entry>
Entry read(const Data& data, Read failure) {
  constexpr std::size_t count = std::variant_size_v<decltype(Entry::alt)>;
  if (data.variant() >= count) mismatch("an entry of a journal");
  return [&]<std::size_t... I>(std::index_sequence<I...>) {
    using Make = Entry (*)(const Data&, Read);
    static constexpr Make makes[] = {&variant_of<Entry, I>...};
    return makes[data.variant()](data, failure);
  }(std::make_index_sequence<count>{});
}

}  // namespace rt::journal

#endif  // RT_JOURNAL_HPP
