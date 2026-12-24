# The `slow` library's runtime for C++ (src/libs/slow/real/cpp), included by the app's CMakeLists.txt. The manifest names
# its `call`.
add_library(lib_slow STATIC lib/slow/slow.cpp)
target_include_directories(lib_slow PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(lib_slow PUBLIC program)
target_link_libraries(manifest PUBLIC lib_slow)
