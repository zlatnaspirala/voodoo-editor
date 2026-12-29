@echo off
setlocal enabledelayedexpansion

:: ============================================================================
:: Voodoo Rust (alias: voodoo) - Windows Automatic Dependency Installer (.bat)
:: Usage:
::   install_all.bat             -> Interactive prompt (Full vs Core Desktop)
::   install_all.bat --all       -> Unattended install (Core + WebAssembly + Jolt C++)
::   install_all.bat --minimal   -> Core Windows native build tools + Rust only
::   install_all.bat --cmake     -> CMake only
::   install_all.bat --python    -> Python only
::   install_all.bat --emscripten -> Emscripten SDK only (Git + Python prerequisites)
::   install_all.bat --jolt      -> JoltPhysics only (Git, CMake, MSVC, Jolt)
:: ============================================================================

title Voodoo Rust - Automatic Environment Installer
echo.
echo ============================================================================
echo   VOODOO RUST (alias: voodoo) - Automatic Windows Setup
echo ============================================================================
echo.

set "MODE=ASK"
if /I "%~1"=="--all" set "MODE=ALL"
if /I "%~1"=="--minimal" set "MODE=MINIMAL"
if /I "%~1"=="--cmake" set "MODE=CMAKE"
if /I "%~1"=="--python" set "MODE=PYTHON"
if /I "%~1"=="--emscripten" set "MODE=EMSCRIPTEN"
if /I "%~1"=="--jolt" set "MODE=JOLT"

if "%MODE%"=="ASK" (
    echo Select installation profile:
    echo   [1] Full Stack (Git, Rust, VS C++ Build Tools, CMake, Python, Emscripten, JoltPhysics)
    echo   [2] Core Desktop Only (Git, Rust 1.85+, VS C++ Build Tools, CMake)
    echo   [3] CMake Only
    echo   [4] Python Only
    echo   [5] Emscripten Only (Git + Python prerequisites)
    echo   [6] JoltPhysics Only (Git, CMake, VS C++ Build Tools, JoltPhysics)
    echo.
    set /p "CHOICE=Enter 1-6 [default 1]: "
    if "!CHOICE!"=="2" (
        set "MODE=MINIMAL"
    ) else if "!CHOICE!"=="3" (
        set "MODE=CMAKE"
    ) else if "!CHOICE!"=="4" (
        set "MODE=PYTHON"
    ) else if "!CHOICE!"=="5" (
        set "MODE=EMSCRIPTEN"
    ) else if "!CHOICE!"=="6" (
        set "MODE=JOLT"
    ) else (
        set "MODE=ALL"
    )
)

where winget >nul 2>&1
if errorlevel 1 (
    echo [ERROR] winget was not found on this Windows system.
    echo Please install "App Installer" from the Microsoft Store and re-run this script.
    exit /b 1
)

if /I "%MODE%"=="CMAKE" goto :ONLY_CMAKE
if /I "%MODE%"=="PYTHON" goto :ONLY_PYTHON
if /I "%MODE%"=="EMSCRIPTEN" goto :ONLY_EMSCRIPTEN

echo [1/6] Checking Git...
where git >nul 2>&1
if errorlevel 1 (
    echo Installing Git via winget...
    winget install --id Git.Git -e --source winget --accept-package-agreements --accept-source-agreements
) else (
    echo   OK: Git already installed.
)

echo [2/6] Checking CMake and Python 3...
where cmake >nul 2>&1
if errorlevel 1 (
    echo Installing CMake via winget...
    winget install --id Kitware.CMake -e --source winget --accept-package-agreements --accept-source-agreements
) else (
    echo   OK: CMake already installed.
)

if /I "%MODE%"=="JOLT" goto :SKIP_PYTHON

where python >nul 2>&1
if errorlevel 1 (
    echo Installing Python 3.12 via winget...
    winget install --id Python.Python.3.12 -e --source winget --accept-package-agreements --accept-source-agreements
) else (
    echo   OK: Python already installed.
)

:SKIP_PYTHON
echo [3/6] Checking Visual Studio Build Tools 2022 (MSVC C++ Workload)...
if not exist "%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" (
    if not exist "%ProgramFiles%\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" (
        echo Installing Visual Studio 2022 C++ Build Tools...
        winget install --id Microsoft.VisualStudio.2022.BuildTools -e --source winget --accept-package-agreements --accept-source-agreements --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
    ) else (
        echo   OK: Visual Studio 2022 Community C++ tools detected.
    )
) else (
    echo   OK: Visual Studio 2022 Build Tools detected.
)

if /I "%MODE%"=="JOLT" goto :JOLT_SETUP

echo [4/6] Checking Rustup & Rust Toolchain (Edition 2024 / 1.85+)...
where rustup >nul 2>&1
if errorlevel 1 (
    echo Installing Rustup via winget...
    winget install --id Rustlang.Rustup -e --source winget --accept-package-agreements --accept-source-agreements
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
)
call rustup default stable
call rustup update stable
call rustup target add wasm32-unknown-emscripten
call rustup target add aarch64-linux-android

if /I "%MODE%"=="MINIMAL" goto :DONE

:EMSDK_SETUP
echo [5/6] Bonus: Setting up Emscripten SDK (emsdk 4.0+ for WebGPU / WebGL2)...
set "EMSDK_DIR=%USERPROFILE%\emsdk"
if not exist "%EMSDK_DIR%\emsdk.bat" (
    git clone https://github.com/emscripten-core/emsdk.git "%EMSDK_DIR%"
)
pushd "%EMSDK_DIR%"
call emsdk.bat install latest
if errorlevel 1 (
    echo [ERROR] Emscripten SDK installation failed.
    popd
    exit /b 1
)
call emsdk.bat activate latest
if errorlevel 1 (
    echo [ERROR] Emscripten SDK activation failed.
    popd
    exit /b 1
)
call emsdk_env.bat
if errorlevel 1 (
    echo [ERROR] Could not activate the Emscripten environment.
    popd
    exit /b 1
)
setx EMSDK "%EMSDK_DIR%" >nul
set "PATH=%EMSDK_DIR%\upstream\emscripten;%EMSDK_DIR%\upstream\bin;%PATH%"
where emcc >nul 2>&1
if errorlevel 1 (
    echo [ERROR] emcc is missing after Emscripten activation.
    popd
    exit /b 1
)
where llvm-ar >nul 2>&1
if errorlevel 1 (
    echo [ERROR] llvm-ar is missing from the Emscripten LLVM toolchain.
    echo Re-run: emsdk install latest
    popd
    exit /b 1
)
popd
if /I "%MODE%"=="EMSCRIPTEN" goto :DONE

:JOLT_SETUP
echo [6/6] Bonus: Cloning & Building JoltPhysics C++ (JOLT_PHYSICS_DIR)...
if defined JOLT_PHYSICS_DIR (
    set "JOLT_DIR=%JOLT_PHYSICS_DIR%"
) else (
    set "JOLT_DIR=%USERPROFILE%\JoltPhysics"
)
if not exist "%JOLT_DIR%\Build\CMakeLists.txt" (
    git clone https://github.com/jrouwe/JoltPhysics.git "%JOLT_DIR%"
)
set "JOLT_BUILD_DIR=%JOLT_DIR%\Build\Windows"
echo   Configuring Windows Jolt build: %JOLT_BUILD_DIR%
rem Use the tested Windows safe configuration so the Jolt library's
rem JPH_VERSION_ID matches the feature flags used by voodoo_joltc_bridge.
cmake -S "%JOLT_DIR%\Build" -B "%JOLT_BUILD_DIR%" ^
    -DCMAKE_BUILD_TYPE=Release ^
    -DCROSS_PLATFORM_DETERMINISTIC=ON ^
    -DENABLE_ALL_WARNINGS=OFF ^
    -DFLOATING_POINT_EXCEPTIONS_ENABLED=OFF ^
    -DDEBUG_RENDERER_IN_DEBUG_AND_RELEASE=OFF ^
    -DDEBUG_RENDERER_IN_DISTRIBUTION=OFF ^
    -DPROFILER_IN_DEBUG_AND_RELEASE=OFF ^
    -DPROFILER_IN_DISTRIBUTION=OFF ^
    -DENABLE_OBJECT_STREAM=OFF
if errorlevel 1 (
    echo [ERROR] Jolt Windows CMake configuration failed.
    exit /b 1
)
echo   Building Jolt static library (Windows / Release)...
cmake --build "%JOLT_BUILD_DIR%" --config Release --target Jolt --parallel
if errorlevel 1 (
    echo [ERROR] Jolt Windows Release build failed.
    exit /b 1
)
if not exist "%JOLT_BUILD_DIR%\Release\Jolt.lib" if not exist "%JOLT_BUILD_DIR%\Jolt.lib" (
    echo [ERROR] Jolt build completed but Jolt.lib was not found under %JOLT_BUILD_DIR%.
    exit /b 1
)
setx JOLT_PHYSICS_DIR "%JOLT_DIR%" >nul

:ONLY_CMAKE
echo [CMake] Checking CMake...
where cmake >nul 2>&1
if errorlevel 1 (
    echo Installing CMake via winget...
    winget install --id Kitware.CMake -e --source winget --accept-package-agreements --accept-source-agreements
    if errorlevel 1 exit /b 1
) else (
    echo   OK: CMake already installed.
)
goto :DONE

:ONLY_PYTHON
echo [Python] Checking Python 3...
where python >nul 2>&1
if errorlevel 1 (
    echo Installing Python 3.12 via winget...
    winget install --id Python.Python.3.12 -e --source winget --accept-package-agreements --accept-source-agreements
    if errorlevel 1 exit /b 1
) else (
    echo   OK: Python already installed.
)
goto :DONE

:ONLY_EMSCRIPTEN
echo [Emscripten] Checking Git prerequisite...
where git >nul 2>&1
if errorlevel 1 (
    winget install --id Git.Git -e --source winget --accept-package-agreements --accept-source-agreements
    if errorlevel 1 exit /b 1
) else (
    echo   OK: Git already installed.
)
echo [Emscripten] Checking Python prerequisite...
where python >nul 2>&1
if errorlevel 1 (
    winget install --id Python.Python.3.12 -e --source winget --accept-package-agreements --accept-source-agreements
    if errorlevel 1 exit /b 1
) else (
    echo   OK: Python already installed.
)
goto :EMSDK_SETUP

:DONE
echo.
echo ============================================================================
echo   Voodoo Rust setup finished!
if /I "%MODE%"=="CMAKE" (
    echo   CMake setup complete.
    goto :END
)
if /I "%MODE%"=="PYTHON" (
    echo   Python setup complete.
    goto :END
)
if /I "%MODE%"=="EMSCRIPTEN" (
    echo   Emscripten SDK setup complete.
    echo   Open a NEW terminal so EMSDK environment variables load.
    goto :END
)
if /I "%MODE%"=="JOLT" (
    echo   JoltPhysics setup complete.
    echo   JOLT_PHYSICS_DIR has been saved. Open a NEW terminal to load it.
    echo   Jolt library: %JOLT_BUILD_DIR%
    goto :END
)
echo   Open a NEW terminal so EMSDK and JOLT_PHYSICS_DIR variables load.
echo   For Web builds run: scripts\build_web.bat
echo   Launch editor:
echo     cargo run -p voodoo-editor --release
echo   Or with full Jolt C++ physics:
echo     cargo run -p voodoo-editor --release --features voodoo-physics/jolt-cpp
echo ============================================================================
echo.
:END
endlocal
