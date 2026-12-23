# The `peer` library's runtime for C++ (libs/peer/real/cpp), included by the app's CMakeLists.txt: lines on standard
# input, each one run of the `cli` runtime.
add_library(lib_peer STATIC lib/peer/main.cpp)
target_include_directories(lib_peer PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(lib_peer PUBLIC program lib_cli)
target_link_libraries(app PRIVATE lib_peer)
