// The `http` library's runtime for C++ (libs/http/real/cpp): an app that listens.
#include "lib/http/main.hpp"

#include <cstdlib>

#include "lib/cli/waits/main.hpp"
#include "lib/http/openapi.hpp"
#include "lib/http/serve.hpp"

namespace lib::http {

namespace {

cli::Output openapi(const cli::waits::App& app, const std::vector<std::string_view>& args) {
  if (!args.empty()) return cli::failure("unexpected argument \"" + std::string{args.front()} + "\"", cli::kUsage);
  return {document(app.manifest, app.manifest.answers.value(), Routes{app.manifest}), {}, 0};
}

}  // namespace

int main(const rt::meta::App& manifest, const rt::meta::Waits& waits, int argc, char** argv) {
  const std::vector<cli::waits::Own> own{
      {"openapi", "openapi  prints what can be asked of it, as an OpenAPI document", openapi},
      {"serve", std::string{kServe}, serve}};
  const int code = cli::waits::main_of(manifest, waits, own, argc, argv);
  // The threads of its connections still have a hand on what an ordinary end destroys. Nothing here is buffered.
  std::_Exit(code);
}

}  // namespace lib::http
