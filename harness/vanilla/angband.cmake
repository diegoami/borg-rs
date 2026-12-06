# Included after the pinned upstream CMake targets have been declared.
option(SUPPORT_BORG_HARNESS "Build the deterministic Borg harness" OFF)
option(SUPPORT_BORG_RECORDING "Build the recording frontend" OFF)
set(BORG_IMPL "c" CACHE STRING "Borg implementation: c or rust")
if(NOT SUPPORT_BORG OR NOT SUPPORT_BORG_HARNESS OR SUPPORT_BORG_RECORDING)
    message(FATAL_ERROR "The vanilla target requires the headless Borg harness with recording off")
endif()

set(PORT_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/..")
target_sources(OurExecutable PRIVATE src/main-borgh.c)
target_compile_definitions(OurCoreLib PRIVATE BORG_HARNESS)
target_compile_definitions(OurExecutable PRIVATE ALLOW_BORG BORG_HARNESS USE_BORGH)

if(BORG_IMPL STREQUAL "c")
    set_source_files_properties(src/borg/borg.c PROPERTIES
        COMPILE_OPTIONS "-include;${PORT_ROOT}/harness/measurement/c-adapter.h")
elseif(BORG_IMPL STREQUAL "rust")
    set_property(SOURCE src/buildid.c APPEND PROPERTY COMPILE_DEFINITIONS BORG_PROFILE_FROM_RUST)
    get_target_property(core_sources OurCoreLib SOURCES)
    list(FILTER core_sources EXCLUDE REGEX "^src/borg/")
    set_property(TARGET OurCoreLib PROPERTY SOURCES "${core_sources}")

    find_package(Python3 REQUIRED COMPONENTS Interpreter)
    set(rust_source "${CMAKE_CURRENT_BINARY_DIR}/measurement-rust")
    set(rust_target "${CMAKE_CURRENT_BINARY_DIR}/cargo")
    set(rust_library "${rust_target}/release/libborg_rs.a")
    add_custom_target(BorgRs ALL
        COMMAND "${Python3_EXECUTABLE}" "${PORT_ROOT}/harness/measurement/rust-overlay.py"
            "${PORT_ROOT}" "${rust_source}"
        COMMAND cargo build --locked --release -p borg-rs --no-default-features --features vanilla-angband
            --manifest-path "${rust_source}/Cargo.toml" --target-dir "${rust_target}"
        BYPRODUCTS "${rust_library}"
        USES_TERMINAL
        VERBATIM)
    add_dependencies(OurExecutable BorgRs)
    target_link_libraries(OurExecutable PRIVATE "${rust_library}" pthread dl m)
else()
    message(FATAL_ERROR "BORG_IMPL must be c or rust")
endif()
