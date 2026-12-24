// The `http` library's runtime for C++ (libs/http/real/cpp), with the standard library and POSIX alone: what `use http;`
// adds to an app. What a request may be and what its answer is, libs/http/README.md says for every language.
#ifndef LIB_HTTP_MAIN_HPP
#define LIB_HTTP_MAIN_HPP

#include "rt/meta.hpp"

namespace lib::http {

// The process: argv and the environment in, the two streams and an exit code out.
[[noreturn]] int main(const rt::meta::App& manifest, const rt::meta::Waits& waits, int argc, char** argv);

}  // namespace lib::http

#endif  // LIB_HTTP_MAIN_HPP
