// The `pipe` library's runtime for C++ (libs/pipe/real/cpp): the app's one rule with `@on(piped)` gets standard input
// and the words after the program's name; what it wrote goes to standard output when it has ended well.
#pragma once

#include "rt/meta.hpp"

namespace lib::pipe {

// The process. Exit codes: 0 done, 1 refused, 2 the input is no UTF-8.
int main(const rt::meta::App& app, int argc, char** argv);

}  // namespace lib::pipe
