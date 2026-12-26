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
    set(BORG_RS_PROFILE "vanilla-angband" CACHE INTERNAL "Pinned official Rust Borg profile")
    set(vanilla_features "vanilla-angband")
    if("$ENV{BORG_TRACK_R_CAUTION}" STREQUAL "frozen")
        list(APPEND vanilla_features "test-frozen-vanilla-caution")
        set(BORG_RS_CAUTION "frozen" CACHE INTERNAL "Official Rust Borg caution rules")
    elseif("$ENV{BORG_TRACK_R_CAUTION}" MATCHES "^(|stock)$")
        set(BORG_RS_CAUTION "stock" CACHE INTERNAL "Official Rust Borg caution rules")
    else()
        message(FATAL_ERROR "BORG_TRACK_R_CAUTION must be stock or frozen")
    endif()
    list(JOIN vanilla_features "," vanilla_features)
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
        COMMAND cargo build --locked --release -p borg-rs --no-default-features --features "${vanilla_features}"
            --manifest-path "${rust_source}/Cargo.toml" --target-dir "${rust_target}"
        BYPRODUCTS "${rust_library}"
        USES_TERMINAL
        VERBATIM)
    add_dependencies(OurExecutable BorgRs)
    target_link_libraries(OurExecutable PRIVATE "${rust_library}" pthread dl m)
else()
    message(FATAL_ERROR "BORG_IMPL must be c or rust")
endif()
