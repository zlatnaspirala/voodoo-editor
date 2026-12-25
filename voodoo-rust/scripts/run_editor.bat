@echo off
setlocal

:: Launch the native Windows editor with the MSVC toolchain.
:: Emscripten variables belong only to Web builds and must not leak into
:: native Cargo build scripts (for example ring's cc build).

set "WORKSPACE=%~dp0.."

:: Select the compiler that matches x86_64-pc-windows-msvc.
set "CC=cl.exe"
set "CXX=cl.exe"
set "AR=lib.exe"
set "RANLIB="

:: Remove Emscripten and cross-target compiler flags from this child process.
set "EMCC="
set "EMXX="
set "EMAR="
set "EMCC_CFLAGS="
set "CC_wasm32_unknown_emscripten="
set "CC_wasm32-unknown-emscripten="
set "CXX_wasm32_unknown_emscripten="
set "CXX_wasm32-unknown-emscripten="
set "AR_wasm32_unknown_emscripten="
set "AR_wasm32-unknown-emscripten="
set "CFLAGS="
set "CXXFLAGS="
set "CPPFLAGS="
set "ARFLAGS="
set "CFLAGS_x86_64-pc-windows-msvc="
set "CXXFLAGS_x86_64-pc-windows-msvc="
set "CFLAGS_x86_64_pc_windows_msvc="
set "CXXFLAGS_x86_64_pc_windows_msvc="
set "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER="

pushd "%WORKSPACE%"
cargo run -p voodoo-editor %*
set "BUILD_EXIT=%ERRORLEVEL%"
popd
exit /b %BUILD_EXIT%
