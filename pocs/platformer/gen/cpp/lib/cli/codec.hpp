// The `cli` library's runtime for C++ (libs/cli/real/cpp): the store's file format, derived from the states'
// declared types alone. libs/cli/real/README.md says what each type is written as, for every language.
#ifndef LIB_CLI_CODEC_HPP
#define LIB_CLI_CODEC_HPP

#include <cstddef>
#include <string>
#include <string_view>
#include <vector>

#include "lib/cli/json.hpp"
#include "rt/meta.hpp"

namespace lib::cli {

// A value the store cannot hold: an Int past 2^53, or one nested too deep.
struct Full {};
// Valid JSON that is not a world of this program, or not the value that somebody was asked for: where in it, `lines[2].sku`,
// and why.
struct Unfit {
  std::string at = {};
  std::string why = {};
};
// A state the app does not store, or none for one it does: another app wrote it, or another version of this one.
struct OtherStates {
  std::string why;
};

// What another version of the program has to finish, or a later format than this one knows.
struct OtherVersion {
  std::string why;
};

// Appends the text as a JSON string.
void quote(std::string& out, std::string_view text);

// How many digits an Int may have: a store takes none that a reader of JSON may round.
enum class Digits { stored, all };

// A value of a type, canonically. Throws Full.
void encode(std::string& out, const rt::meta::Type& type, const rt::Data& data, Digits digits = Digits::stored);
// The value of the type that it is written as, checked against the declared type. Throws Unfit.
rt::Data decode(const rt::meta::Type& type, const Json& json);
// The same from somebody who was asked for it by this name, and may leave out an Option. Throws Unfit.
rt::Data decode_asked(const rt::meta::Type& type, const Json& json, std::string_view name);
// What whoever left out a value of this type is told.
std::string missing(const rt::meta::Type& type);

// The states' places in their list, in file order: every one that is not a collection, then the collections.
std::vector<std::size_t> layout(const std::vector<rt::meta::State>& states);
// Appends these states of a record of all of them as members of an object, each after a comma. Throws Full.
void encode_states(std::string& out, const std::vector<rt::meta::State>& states, const std::vector<std::size_t>& which,
                   const rt::Data& values);
// Throws OtherStates unless the object has these states and no others, beside what is there for the store itself.
void expect_states(const std::vector<rt::meta::State>& states, const Json& object,
                   const std::vector<std::string_view>& own);
// These states of an object that has them, as a record. Throws Unfit.
rt::Data decode_states(const std::vector<rt::meta::State>& states, const Json& object);
// One line with these members, each after a comma. Throws Full when it is nested too deep.
std::string document(std::string_view members);
// Throws Unfit unless it is an object of version 1.
void expect_version(const Json& json);

// The world's bytes. Throws Full.
std::string encode_world(const rt::meta::App& app, const rt::Data& world);
// What a stored document holds of a world, each state checked against its declared type. Throws Unfit, OtherStates.
rt::Data decode_world(const rt::meta::App& app, const Json& json);

}  // namespace lib::cli

#endif  // LIB_CLI_CODEC_HPP
