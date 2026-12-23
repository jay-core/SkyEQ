cmake_minimum_required(VERSION 3.21)
project(SkyEqApo CXX)

set(CMAKE_MSVC_RUNTIME_LIBRARY MultiThreaded)
set(SKYEQ_FFI "${CMAKE_CURRENT_SOURCE_DIR}/../../../target/apo/release/skyeq_ffi.lib" CACHE FILEPATH "skyeq_ffi.lib built with crt-static")

add_library(SkyEqApo SHARED SkyEqApo.cpp SkyEqApo.def)
target_compile_features(SkyEqApo PRIVATE cxx_std_17)
target_compile_definitions(SkyEqApo PRIVATE UNICODE _UNICODE NOMINMAX _WIN32_WINNT=0x0A00 WINVER=0x0A00)
target_compile_options(SkyEqApo PRIVATE /W4 /WX /permissive- /EHsc)
target_include_directories(SkyEqApo PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/../../../include")
target_link_libraries(SkyEqApo PRIVATE "${SKYEQ_FFI}" ole32 oleaut32 advapi32 uuid propsys kernel32 ntdll userenv ws2_32 dbghelp bcrypt synchronization user32)

option(SKYEQ_TRACE "The effect writes what Windows asks of it" OFF)
if(SKYEQ_TRACE)
  target_compile_definitions(SkyEqApo PRIVATE SKYEQ_TRACE)
endif()

add_executable(sound tests/sound.cpp)
target_compile_features(sound PRIVATE cxx_std_17)
target_compile_definitions(sound PRIVATE UNICODE _UNICODE NOMINMAX _WIN32_WINNT=0x0A00 WINVER=0x0A00)
target_compile_options(sound PRIVATE /W4 /WX /permissive- /EHsc)
target_include_directories(sound PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/../../../include")
target_link_libraries(sound PRIVATE ole32 uuid propsys)
