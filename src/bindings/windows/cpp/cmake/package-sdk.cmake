# Add a relocatable CMake package to the assembled Windows SDK.
cmake_minimum_required(VERSION 3.16)
include(CMakePackageConfigHelpers)

if(NOT IS_ABSOLUTE "${SDK_DIR}")
  message(FATAL_ERROR "Set SDK_DIR to the absolute path of the assembled SDK.")
endif()
if(RID STREQUAL "win-x64")
  set(MATH_MOTIF_SDK_ARCH "x64")
elseif(RID STREQUAL "win-arm64")
  set(MATH_MOTIF_SDK_ARCH "arm64")
else()
  message(FATAL_ERROR "Set RID to win-x64 or win-arm64.")
endif()

set(package_dir "lib/cmake/MathMotif")
configure_package_config_file(
  "${CMAKE_CURRENT_LIST_DIR}/MathMotifConfig.cmake.in"
  "${SDK_DIR}/${package_dir}/MathMotifConfig.cmake"
  INSTALL_DESTINATION "${package_dir}"
  INSTALL_PREFIX "${SDK_DIR}")
write_basic_package_version_file(
  "${SDK_DIR}/${package_dir}/MathMotifConfigVersion.cmake"
  VERSION "${VERSION}"
  COMPATIBILITY SameMajorVersion
  # Architecture is checked by MathMotifConfig.cmake, including x64 versus ARM64.
  ARCH_INDEPENDENT)
