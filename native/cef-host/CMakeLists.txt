# Octavius Studio — CEF native browser host.
#
# Builds `octavius_cef` as a static library containing the whole CEF host, and
# `octavius-cef-host` as the executable that (a) serves as CEF's subprocess
# entry point and (b) hosts the Phase-1 standalone POC.
#
# CEF_ROOT must point at an extracted CEF binary distribution
# (cef_binary_<ver>_windows64). See docs/20_SUBSYSTEM_SPECS/browser-agent/cef-integration/README.md.
#
#   cmake -S native/cef-host -B native/cef-host/build -G "Visual Studio 18 2026" -A x64 -DCEF_ROOT=<path>
#   cmake --build native/cef-host/build --config Release

cmake_minimum_required(VERSION 3.21)
project(octavius_cef LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

if(NOT DEFINED CEF_ROOT)
  message(FATAL_ERROR "CEF_ROOT must be set to an extracted CEF binary distribution")
endif()
set(CEF_ROOT "${CEF_ROOT}" CACHE PATH "CEF binary distribution root")
# The sandboxed distribution requires the bootstrap-DLL launch pattern (the
# executable is a DLL started by bootstrap.exe). The host runs as an ordinary
# executable with `settings.no_sandbox = true` until the packaging phase wires
# the sandbox bootstrap in; the two must agree or the process faults at
# CefInitialize. This does not weaken web security (TLS/origin isolation stay).
option(USE_SANDBOX "Enable or disable use of the sandbox." OFF)
list(APPEND CMAKE_MODULE_PATH "${CEF_ROOT}/cmake")
set(CEF_RUNTIME_LIBRARY_FLAG "/MD" CACHE STRING "CEF runtime library" FORCE)
find_package(CEF REQUIRED)

add_subdirectory(${CEF_LIBCEF_DLL_WRAPPER_PATH} libcef_dll_wrapper)

# Logical target used to link the libcef dynamic library.
if(OS_MAC)
  set(CEF_HELPER_TARGET "octavius-cef-host_Helper")
  set(CEF_HELPER_OUTPUT_NAME "octavius-cef-host Helper")
else()
  ADD_LOGICAL_TARGET("libcef_lib" "${CEF_LIB_DEBUG}" "${CEF_LIB_RELEASE}")
endif()

# --- the host library ------------------------------------------------------
add_library(octavius_cef STATIC
  src/octavius_cef.cpp
)
target_include_directories(octavius_cef PUBLIC
  "${CMAKE_CURRENT_SOURCE_DIR}/include"
  "${CEF_INCLUDE_PATH}"
)
# Use CEF's own macros so every target shares the wrapper's CRT (/MT) and
# compile flags; mixing /MT and /MD is a hard link error.
SET_COMMON_TARGET_PROPERTIES(octavius_cef)
target_link_libraries(octavius_cef PUBLIC
  libcef_lib
  libcef_dll_wrapper
  ${CEF_STANDARD_LIBS}
)

# --- subprocess / POC executable ------------------------------------------
# Determine the output directory BEFORE the target and manifest command exist:
# ADD_WINDOWS_MANIFEST embeds CEF_TARGET_OUT_DIR at macro-expansion time.
SET_CEF_TARGET_OUT_DIR()
add_executable(octavius-cef-host WIN32 poc/poc_win.cpp)
SET_EXECUTABLE_TARGET_PROPERTIES(octavius-cef-host)
if(OS_WINDOWS)
  ADD_WINDOWS_MANIFEST("${CMAKE_CURRENT_SOURCE_DIR}/win" "octavius-cef-host" "exe")
endif()
add_dependencies(octavius-cef-host libcef_dll_wrapper)
target_link_libraries(octavius-cef-host PRIVATE octavius_cef)
COPY_FILES("octavius-cef-host" "${CEF_BINARY_FILES}" "${CEF_BINARY_DIR}" "${CEF_TARGET_OUT_DIR}")
COPY_FILES("octavius-cef-host" "${CEF_RESOURCE_FILES}" "${CEF_RESOURCE_DIR}" "${CEF_TARGET_OUT_DIR}")