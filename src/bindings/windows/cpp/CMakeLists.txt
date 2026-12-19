cmake_minimum_required(VERSION 3.16)
project(mathml_motif_cpp CXX)

# Where mathml_motif_windows.dll and its import library, mathml_motif_windows.dll.lib, are on Windows,
# or libmathml_motif_windows.dylib or .so elsewhere, where it has the core's C interface alone.
set(MATHML_MOTIF_LIBRARY_DIR "" CACHE PATH "The directory of the built mathml_motif_windows library")
if(NOT MATHML_MOTIF_LIBRARY_DIR)
  message(FATAL_ERROR "Set MATHML_MOTIF_LIBRARY_DIR to the directory of the built mathml_motif_windows library")
endif()

get_filename_component(MATHML_MOTIF_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../../../.." ABSOLUTE)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

add_executable(mathml_motif_tests tests/tests.cpp)
target_include_directories(mathml_motif_tests PRIVATE
  include
  "${MATHML_MOTIF_ROOT}/src/capi/include"
  "${MATHML_MOTIF_ROOT}/src/bindings/windows/native/include")
target_compile_definitions(mathml_motif_tests PRIVATE "MATHML_MOTIF_ROOT=\"${MATHML_MOTIF_ROOT}\"")

if(MSVC)
  target_compile_options(mathml_motif_tests PRIVATE /W4 /WX /permissive- /utf-8)
  target_link_libraries(mathml_motif_tests PRIVATE
    "${MATHML_MOTIF_LIBRARY_DIR}/mathml_motif_windows.dll.lib" d2d1 windowscodecs ole32 uuid)
  # Windows finds the DLL beside the program.
  add_custom_command(TARGET mathml_motif_tests POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
      "${MATHML_MOTIF_LIBRARY_DIR}/mathml_motif_windows.dll" $<TARGET_FILE_DIR:mathml_motif_tests>)
  option(MATHML_MOTIF_BUILD_PROBE "Build the package performance probe" OFF)
  if(MATHML_MOTIF_BUILD_PROBE)
    add_executable(mathml_motif_probe "${MATHML_MOTIF_ROOT}/tools/layoutperformance/WindowsProbe.cpp")
    target_include_directories(mathml_motif_probe PRIVATE include
      "${MATHML_MOTIF_ROOT}/src/capi/include" "${MATHML_MOTIF_ROOT}/src/bindings/windows/native/include")
    target_compile_options(mathml_motif_probe PRIVATE /W4 /WX /permissive- /utf-8)
    target_link_libraries(mathml_motif_probe PRIVATE "${MATHML_MOTIF_LIBRARY_DIR}/mathml_motif_windows.dll.lib" d2d1 psapi)
    add_custom_command(TARGET mathml_motif_probe POST_BUILD
      COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${MATHML_MOTIF_LIBRARY_DIR}/mathml_motif_windows.dll" $<TARGET_FILE_DIR:mathml_motif_probe>)
  endif()
else()
  target_compile_options(mathml_motif_tests PRIVATE -Wall -Wextra -pedantic -Werror)
  target_link_directories(mathml_motif_tests PRIVATE "${MATHML_MOTIF_LIBRARY_DIR}")
  target_link_libraries(mathml_motif_tests PRIVATE mathml_motif_windows)
  set_target_properties(mathml_motif_tests PROPERTIES BUILD_RPATH "${MATHML_MOTIF_LIBRARY_DIR}")
endif()

enable_testing()
add_test(NAME mathml_motif_tests COMMAND mathml_motif_tests)
