cmake_minimum_required(VERSION 3.16)
project(math_motif_consumer CXX)

find_package(MathMotif CONFIG REQUIRED)
add_executable(consumer main.cpp)
target_link_libraries(consumer PRIVATE MathMotif::MathMotif)
add_custom_command(TARGET consumer POST_BUILD
  COMMAND ${CMAKE_COMMAND} -E copy_if_different
    $<TARGET_FILE:MathMotif::MathMotif> $<TARGET_FILE_DIR:consumer>
  VERBATIM)

enable_testing()
add_test(NAME consumer COMMAND consumer)
