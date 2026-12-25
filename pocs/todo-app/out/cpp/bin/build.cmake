# The C++ printer's, the same in every project `spec-lang build` prints. Do not edit.
# Builds the project into build/, as the scripts beside this file ask for it.
#
# One build at a time runs in a folder: two would overwrite the precompiled header that the other's compilers are reading,
# which then take many times the memory they need. A second waits for the end of the first. The system gives the lock back
# when the process that has it ends, however it ends, so nobody waits for one that has died.
#
# It makes the file BUILT when all went well, and says nothing when it did not: a script of CMake that ends with an error
# says so behind the reason, which is what somebody wants to read last.
cmake_minimum_required(VERSION 3.28)
cmake_path(GET CMAKE_CURRENT_LIST_DIR PARENT_PATH folder)
if(NOT BUILT)
  message(FATAL_ERROR "bin/build asks for this, with -DBUILT=<file>")
endif()
# One of a process that had the same number and was killed.
file(REMOVE ${folder}/${BUILT})

file(LOCK ${folder}/build.lock TIMEOUT 0 RESULT_VARIABLE taken)
if(NOT taken STREQUAL "0")
  message(NOTICE "another build runs in ${folder}: this one waits for its end")
  file(LOCK ${folder}/build.lock)
endif()

# A folder that is configured keeps its generator.
if(NOT EXISTS ${folder}/build/CMakeCache.txt)
  find_program(ninja ninja PATHS ENV PATH NO_DEFAULT_PATH)
  if(ninja)
    set(generator -G Ninja)
  endif()
endif()
execute_process(
  COMMAND ${CMAKE_COMMAND} -S . -B build ${generator} -DCMAKE_BUILD_TYPE=Release
  WORKING_DIRECTORY ${folder} RESULT_VARIABLE code
)
if(NOT code EQUAL 0)
  return()
endif()

# How many compilers at once: without a number `make` starts one for every file there is.
set(jobs "$ENV{CMAKE_BUILD_PARALLEL_LEVEL}")
if(jobs STREQUAL "" OR jobs EQUAL 0)
  cmake_host_system_information(RESULT jobs QUERY NUMBER_OF_LOGICAL_CORES)
endif()
# TARGETS: these alone, else all. GO_ON: past one that fails.
if(TARGETS)
  set(targets --target ${TARGETS})
endif()
if(GO_ON AND EXISTS ${folder}/build/build.ninja)
  set(go_on -- -k 0)
elseif(GO_ON)
  set(go_on -- -k)
endif()
execute_process(
  COMMAND ${CMAKE_COMMAND} --build build --parallel ${jobs} ${targets} ${go_on}
  WORKING_DIRECTORY ${folder} RESULT_VARIABLE code
)
if(code EQUAL 0)
  file(TOUCH ${folder}/${BUILT})
endif()
