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

# Only an app that calls other machines has these, and links libcurl. The manifest names their `call`.
if(EXISTS ${CMAKE_CURRENT_SOURCE_DIR}/lib/http/calls)
  find_package(CURL 7.85)
  if(NOT CURL_FOUND)
    message(FATAL_ERROR "this app calls other machines, for which it needs libcurl 7.85 or newer: "
      "apt install libcurl4-openssl-dev, dnf install libcurl-devel, brew install curl")
  endif()
  add_library(lib_http_calls STATIC
    lib/http/calls/address.cpp
    lib/http/calls/client.cpp
    lib/http/calls/hash.cpp
    lib/http/calls/main.cpp
    lib/http/calls/reply.cpp
  )
  target_link_libraries(lib_http_calls PUBLIC lib_http CURL::libcurl)
  target_precompile_headers(lib_http_calls REUSE_FROM manifest)
  target_link_libraries(manifest PUBLIC lib_http_calls)
  add_executable(lib_http_calls_test lib/http/calls/tests/calls_test.cpp)
  target_link_libraries(lib_http_calls_test PRIVATE lib_http_calls program_blocked)
  add_test(NAME lib_http_calls COMMAND lib_http_calls_test)
endif()

# The runtime's own tests: what reads the wire.
add_executable(lib_http_test lib/http/tests/wire_test.cpp)
target_link_libraries(lib_http_test PRIVATE lib_http program_blocked)
add_test(NAME lib_http COMMAND lib_http_test)
# And what a request can cost the others, over the app's manifest.
add_executable(lib_http_desk_test lib/http/tests/desk_test.cpp)
target_link_libraries(lib_http_desk_test PRIVATE lib_http program_blocked)
add_test(NAME lib_http_desk COMMAND lib_http_desk_test)
