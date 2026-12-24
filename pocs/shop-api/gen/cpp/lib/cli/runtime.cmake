# The `cli` library's runtime for C++ (libs/cli/real/cpp), included by the app's CMakeLists.txt: arguments from
# the manifest, the JSON store with its lock and atomic replace, and the `out` handler.
add_library(lib_cli STATIC
  lib/cli/args.cpp
  lib/cli/codec.cpp
  lib/cli/file.cpp
  lib/cli/journal.cpp
  lib/cli/json.cpp
  lib/cli/log.cpp
  lib/cli/out.cpp
  lib/cli/run.cpp
  lib/cli/shell.cpp
)
# What only an app has in which something waits.
if(EXISTS ${CMAKE_CURRENT_SOURCE_DIR}/lib/cli/waits)
  target_sources(lib_cli PRIVATE
    lib/cli/waits/calls.cpp
    lib/cli/waits/clock.cpp
    lib/cli/waits/form.cpp
    lib/cli/waits/main.cpp
    lib/cli/waits/sender.cpp
    lib/cli/waits/signals.cpp
    lib/cli/waits/threads.cpp
    lib/cli/waits/turn.cpp
  )
endif()
target_include_directories(lib_cli PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(lib_cli PUBLIC program)
target_precompile_headers(lib_cli REUSE_FROM manifest)
target_link_libraries(app PRIVATE lib_cli)

# The runtime's own tests: the store's format and its failure paths over the app's manifest.
add_executable(lib_cli_test lib/cli/tests/store_test.cpp)
target_link_libraries(lib_cli_test PRIVATE lib_cli program_blocked)
add_test(NAME lib_cli COMMAND lib_cli_test)
