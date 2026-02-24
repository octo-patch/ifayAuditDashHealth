cmake_minimum_required(VERSION 3.18)
project(ifay)

find_package(Torch REQUIRED)
set(CMAKE_CXX_FLAGS "${CMAKE_CXX_FLAGS} ${TORCH_CXX_FLAGS}")

add_executable(ifay ifay.cpp local_operations.cpp)
target_link_libraries(ifay "${TORCH_LIBRARIES}")
set_property(TARGET ifay PROPERTY CXX_STANDARD 17)

# Shared library for Rust FFI
add_library(ifay_ffi SHARED ifay.cpp local_operations.cpp)
target_link_libraries(ifay_ffi "${TORCH_LIBRARIES}")
set_property(TARGET ifay_ffi PROPERTY CXX_STANDARD 17)

# Test executable
add_executable(test_ifay test_ifay.cpp local_operations.cpp)
target_link_libraries(test_ifay "${TORCH_LIBRARIES}")
set_property(TARGET test_ifay PROPERTY CXX_STANDARD 17)

# Stress/performance test executable (optional)
if (EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/test_ifay_stress.cpp")
  add_executable(test_ifay_stress test_ifay_stress.cpp local_operations.cpp)
  target_link_libraries(test_ifay_stress "${TORCH_LIBRARIES}")
  set_property(TARGET test_ifay_stress PROPERTY CXX_STANDARD 17)
endif ()

# Algebraic laws matrix executable (optional)
if (EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/test_ifay_algebraic.cpp")
  add_executable(test_ifay_algebraic test_ifay_algebraic.cpp local_operations.cpp)
  target_link_libraries(test_ifay_algebraic "${TORCH_LIBRARIES}")
  set_property(TARGET test_ifay_algebraic PROPERTY CXX_STANDARD 17)
endif ()

# The following code block is suggested to be used on Windows.
# According to https://github.com/pytorch/pytorch/issues/25457,
# the DLLs need to be copied to avoid memory errors.
if (MSVC)
  file(GLOB TORCH_DLLS "${TORCH_INSTALL_PREFIX}/lib/*.dll")
  add_custom_command(TARGET ifay
                     POST_BUILD
                     COMMAND ${CMAKE_COMMAND} -E copy_if_different
                     ${TORCH_DLLS}
                     $<TARGET_FILE_DIR:ifay>)
  add_custom_command(TARGET test_ifay
                     POST_BUILD
                     COMMAND ${CMAKE_COMMAND} -E copy_if_different
                     ${TORCH_DLLS}
                     $<TARGET_FILE_DIR:test_ifay>)
  if (TARGET test_ifay_stress)
    add_custom_command(TARGET test_ifay_stress
                       POST_BUILD
                       COMMAND ${CMAKE_COMMAND} -E copy_if_different
                       ${TORCH_DLLS}
                       $<TARGET_FILE_DIR:test_ifay_stress>)
  endif ()
  if (TARGET test_ifay_algebraic)
    add_custom_command(TARGET test_ifay_algebraic
                       POST_BUILD
                       COMMAND ${CMAKE_COMMAND} -E copy_if_different
                       ${TORCH_DLLS}
                       $<TARGET_FILE_DIR:test_ifay_algebraic>)
  endif ()
  add_custom_command(TARGET ifay_ffi
                     POST_BUILD
                     COMMAND ${CMAKE_COMMAND} -E copy_if_different
                     ${TORCH_DLLS}
                     $<TARGET_FILE_DIR:ifay_ffi>)
endif (MSVC)