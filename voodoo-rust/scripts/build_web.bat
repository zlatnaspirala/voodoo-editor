@echo off
setlocal

:: Build the Voodoo Rust WebAssembly target using the installed Emscripten SDK.
:: This wrapper activates the SDK in this process, so every terminal works.

set "WORKSPACE=%~dp0.."
if not defined EMSDK set "EMSDK=%USERPROFILE%\emsdk"
if not exist "%EMSDK%\emsdk_env.bat" (
    echo [ERROR] Emscripten SDK was not found at "%EMSDK%".
    echo Run scripts\install_all.bat --all or set EMSDK to your SDK root.
    exit /b 1
)

call "%EMSDK%\emsdk_env.bat"
if errorlevel 1 (
    echo [ERROR] Emscripten environment activation failed.
    exit /b 1
)

set "EMSCRIPTEN_BIN=%EMSDK%\upstream\emscripten"
set "LLVM_BIN=%EMSDK%\upstream\bin"
set "PATH=%EMSCRIPTEN_BIN%;%LLVM_BIN%;%PATH%"

if exist "%EMSCRIPTEN_BIN%\emcc.exe" (
    set "EMCC=%EMSCRIPTEN_BIN%\emcc.exe"
) else if exist "%EMSCRIPTEN_BIN%\emcc.bat" (
    set "EMCC=%EMSCRIPTEN_BIN%\emcc.bat"
) else (
    echo [ERROR] Emscripten C compiler not found under "%EMSCRIPTEN_BIN%".
    exit /b 1
)

if exist "%EMSCRIPTEN_BIN%\em++.exe" (
    set "EMXX=%EMSCRIPTEN_BIN%\em++.exe"
) else if exist "%EMSCRIPTEN_BIN%\em++.bat" (
    set "EMXX=%EMSCRIPTEN_BIN%\em++.bat"
) else (
    echo [ERROR] Emscripten C++ compiler not found under "%EMSCRIPTEN_BIN%".
    exit /b 1
)

if exist "%EMSCRIPTEN_BIN%\emar.exe" (
    set "EMAR=%EMSCRIPTEN_BIN%\emar.exe"
) else if exist "%EMSCRIPTEN_BIN%\emar.bat" (
    set "EMAR=%EMSCRIPTEN_BIN%\emar.bat"
) else if exist "%LLVM_BIN%\llvm-ar.exe" (
    set "EMAR=%LLVM_BIN%\llvm-ar.exe"
) else (
    echo [ERROR] Neither emar nor llvm-ar was found in the Emscripten SDK.
    exit /b 1
)

where llvm-ar >nul 2>&1
if errorlevel 1 (
    echo [ERROR] llvm-ar is missing. Repair the Emscripten SDK LLVM tools.
    exit /b 1
)

set "CC_wasm32_unknown_emscripten=%EMCC%"
set "CC_wasm32-unknown-emscripten=%EMCC%"
set "CXX_wasm32_unknown_emscripten=%EMXX%"
set "CXX_wasm32-unknown-emscripten=%EMXX%"
set "AR_wasm32_unknown_emscripten=%EMAR%"
set "AR_wasm32-unknown-emscripten=%EMAR%"
set "CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER=%EMXX%"

rustup target add wasm32-unknown-emscripten
if errorlevel 1 exit /b 1

pushd "%WORKSPACE%"
cargo build -p voodoo-editor --release --target wasm32-unknown-emscripten --profile wasm-release %*
set "BUILD_EXIT=%ERRORLEVEL%"
popd
exit /b %BUILD_EXIT%
