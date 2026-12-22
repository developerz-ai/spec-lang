# The `pipe` library's runtime for C++ (libs/pipe/real/cpp), included by the app's CMakeLists.txt.
add_library(lib_pipe STATIC lib/pipe/run.cpp)
target_include_directories(lib_pipe PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(lib_pipe PUBLIC program)
target_link_libraries(app PRIVATE lib_pipe)
