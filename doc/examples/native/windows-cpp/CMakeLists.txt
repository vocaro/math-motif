cmake_minimum_required(VERSION 3.16)
project(MathMotifGallery CXX)
find_package(MathMotif CONFIG REQUIRED)
add_executable(gallery WIN32 main.cpp)
target_link_libraries(gallery PRIVATE MathMotif::MathMotif d2d1 dwrite user32 gdi32)
target_compile_definitions(gallery PRIVATE UNICODE _UNICODE NOMINMAX _WIN32_WINNT=0x0A00)
add_custom_command(TARGET gallery POST_BUILD
  COMMAND ${CMAKE_COMMAND} -E copy_if_different
    $<TARGET_FILE:MathMotif::MathMotif> $<TARGET_FILE_DIR:gallery>
  COMMAND ${CMAKE_COMMAND} -E copy_if_different
    ${CMAKE_CURRENT_SOURCE_DIR}/../gallery/formulas.tsv $<TARGET_FILE_DIR:gallery>
  VERBATIM)
enable_testing()
add_test(NAME gallery-smoke COMMAND gallery --smoke)
