cmake_minimum_required(VERSION 3.16)
project(math_motif_cpp CXX)

# Where math_motif_windows.dll and its import library, math_motif_windows.dll.lib, are on Windows,
# or libmath_motif_windows.dylib or .so elsewhere, where it lays out with font files and draws nothing.
set(MATH_MOTIF_LIBRARY_DIR "" CACHE PATH "The directory of the built math_motif_windows library")
if(NOT MATH_MOTIF_LIBRARY_DIR)
  message(FATAL_ERROR "Set MATH_MOTIF_LIBRARY_DIR to the directory of the built math_motif_windows library")
endif()

get_filename_component(MATH_MOTIF_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../../../.." ABSOLUTE)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

add_executable(math_motif_tests tests/tests.cpp tests/windows_header_before.cpp tests/windows_header_after.cpp)
target_include_directories(math_motif_tests PRIVATE
  include
  "${MATH_MOTIF_ROOT}/src/capi/include"
  "${MATH_MOTIF_ROOT}/src/bindings/windows/native/include")
target_compile_definitions(math_motif_tests PRIVATE "MATH_MOTIF_ROOT=\"${MATH_MOTIF_ROOT}\"")

if(MSVC)
  target_compile_options(math_motif_tests PRIVATE /W4 /WX /permissive- /utf-8)
  target_link_libraries(math_motif_tests PRIVATE
    "${MATH_MOTIF_LIBRARY_DIR}/math_motif_windows.dll.lib" d2d1 windowscodecs ole32 uuid)
  # Windows finds the DLL beside the program.
  add_custom_command(TARGET math_motif_tests POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
      "${MATH_MOTIF_LIBRARY_DIR}/math_motif_windows.dll" $<TARGET_FILE_DIR:math_motif_tests>)
  option(MATH_MOTIF_BUILD_PROBE "Build the package performance probe" OFF)
  if(MATH_MOTIF_BUILD_PROBE)
    add_executable(math_motif_probe "${MATH_MOTIF_ROOT}/tools/layoutperformance/WindowsProbe.cpp")
    target_include_directories(math_motif_probe PRIVATE include
      "${MATH_MOTIF_ROOT}/src/capi/include" "${MATH_MOTIF_ROOT}/src/bindings/windows/native/include")
    target_compile_options(math_motif_probe PRIVATE /W4 /WX /permissive- /utf-8)
    target_link_libraries(math_motif_probe PRIVATE "${MATH_MOTIF_LIBRARY_DIR}/math_motif_windows.dll.lib" d2d1 psapi)
    add_custom_command(TARGET math_motif_probe POST_BUILD
      COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${MATH_MOTIF_LIBRARY_DIR}/math_motif_windows.dll" $<TARGET_FILE_DIR:math_motif_probe>)
  endif()
else()
  target_compile_options(math_motif_tests PRIVATE -Wall -Wextra -pedantic -Werror)
  target_link_directories(math_motif_tests PRIVATE "${MATH_MOTIF_LIBRARY_DIR}")
  target_link_libraries(math_motif_tests PRIVATE math_motif_windows)
  set_target_properties(math_motif_tests PROPERTIES BUILD_RPATH "${MATH_MOTIF_LIBRARY_DIR}")
endif()

enable_testing()
add_test(NAME math_motif_tests COMMAND math_motif_tests)

# The tests of a panic in the library, on one of their own: scripts/build-panic-tests.sh builds it, and says where.
set(MATH_MOTIF_PANIC_LIBRARY_DIR "" CACHE PATH "The directory of the math_motif_windows library of the panic tests")
if(MATH_MOTIF_PANIC_LIBRARY_DIR)
  add_executable(math_motif_panic_tests tests/panics.cpp)
  target_include_directories(math_motif_panic_tests PRIVATE
    include
    "${MATH_MOTIF_ROOT}/src/capi/include"
    "${MATH_MOTIF_ROOT}/src/bindings/windows/native/include")
  target_compile_definitions(math_motif_panic_tests PRIVATE "MATH_MOTIF_ROOT=\"${MATH_MOTIF_ROOT}\"")
  # Away from the other program, beside which Windows has the library of the same name that is shipped.
  set_target_properties(math_motif_panic_tests PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/panics")
  if(MSVC)
    target_compile_options(math_motif_panic_tests PRIVATE /W4 /WX /permissive- /utf-8)
    target_link_libraries(math_motif_panic_tests PRIVATE "${MATH_MOTIF_PANIC_LIBRARY_DIR}/math_motif_windows.dll.lib" d2d1)
    add_custom_command(TARGET math_motif_panic_tests POST_BUILD
      COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${MATH_MOTIF_PANIC_LIBRARY_DIR}/math_motif_windows.dll" $<TARGET_FILE_DIR:math_motif_panic_tests>)
  else()
    target_compile_options(math_motif_panic_tests PRIVATE -Wall -Wextra -pedantic -Werror)
    find_package(Threads REQUIRED)
    target_link_directories(math_motif_panic_tests PRIVATE "${MATH_MOTIF_PANIC_LIBRARY_DIR}")
    target_link_libraries(math_motif_panic_tests PRIVATE math_motif_windows Threads::Threads)
    set_target_properties(math_motif_panic_tests PROPERTIES BUILD_RPATH "${MATH_MOTIF_PANIC_LIBRARY_DIR}")
  endif()
  add_test(NAME math_motif_panic_tests COMMAND math_motif_panic_tests)
endif()
