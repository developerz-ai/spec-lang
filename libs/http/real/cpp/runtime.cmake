# The `http` library's runtime for C++ (libs/http/real/cpp), included by the app's CMakeLists.txt: the paths from the
# manifest, HTTP/1.1, and the server, on the turns of `cli`.
find_package(Threads REQUIRED)
add_library(lib_http STATIC
  lib/http/answer.cpp
  lib/http/desk.cpp
  lib/http/log.cpp
  lib/http/main.cpp
  lib/http/openapi.cpp
  lib/http/request.cpp
  lib/http/routes.cpp
  lib/http/serve.cpp
  lib/http/wire.cpp
)
target_link_libraries(lib_http PUBLIC lib_cli Threads::Threads)
target_precompile_headers(lib_http REUSE_FROM manifest)
target_link_libraries(app PRIVATE lib_http)

# The runtime's own tests: what reads the wire.
add_executable(lib_http_test lib/http/tests/wire_test.cpp)
target_link_libraries(lib_http_test PRIVATE lib_http program_blocked)
add_test(NAME lib_http COMMAND lib_http_test)
