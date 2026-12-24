// The `cli` library's runtime for C++ (libs/cli/real/cpp): the journal of a run in the store, what each step gave, by its
// place. libs/cli/real/README.md says it for every language.
#ifndef LIB_CLI_JOURNAL_HPP
#define LIB_CLI_JOURNAL_HPP

#include <string>

#include "lib/cli/json.hpp"
#include "rt/meta.hpp"

namespace lib::cli {

// The type of the place of a step, `[1,0,2]`.
const rt::meta::Type& step_type();

// The list of the entries, ascending by step. Throws Full.
void encode_journal(std::string& out, const rt::meta::Journal& journal, const rt::Data& data);
// Throws Unfit.
rt::Data decode_journal(const rt::meta::Journal& journal, const Json& json);

}  // namespace lib::cli

#endif  // LIB_CLI_JOURNAL_HPP
