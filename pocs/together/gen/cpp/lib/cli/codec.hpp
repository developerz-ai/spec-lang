// The `cli` library's runtime for C++ (libs/cli/real/cpp): the store's file format, derived from the states'
// declared types alone. libs/cli/real/README.md says what each type is written as, for every language.
#pragma once

#include <string>

#include "lib/cli/json.hpp"
#include "rt/meta.hpp"

namespace lib::cli {

// A value the store cannot hold: an Int past 2^53, or one nested too deep.
struct Full {};
// Valid JSON that is not a world of this program.
struct Unfit {};
// A state the app does not store, or none for one it does: another app wrote it, or another version of this one.
struct OtherStates {
  std::string why;
};

// The world's bytes. Throws Full.
std::string encode_world(const rt::meta::App& app, const rt::Data& world);
// What a stored document holds of a world, each state checked against its declared type. Throws Unfit, OtherStates.
rt::Data decode_world(const rt::meta::App& app, const Json& json);

}  // namespace lib::cli
