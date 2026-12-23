// The `peer` library's runtime for C++ (libs/peer/real/cpp): a program that answers lines until its input ends.
// A line is a command of the app and its arguments, with a tab between them. Each line the rule sent comes back after
// `> `, then `ok`, or `no <why>` when it was refused; the store holds the new world before the first of them.
#pragma once

#include "rt/meta.hpp"

namespace lib::peer {

// The process: lines on standard input, answers on standard output, until the input ends.
int main(const rt::meta::App& app, int argc, char** argv);

}  // namespace lib::peer
