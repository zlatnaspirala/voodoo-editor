param(
    [string]$EmsdkPath = $env:EMSDK,
    [string]$JoltPath = $env:JOLT_PHYSICS_DIR
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($EmsdkPath)) {
    throw "Emscripten SDK path is missing. Configure it in the Voodoo Editor or pass -EmsdkPath."
}
if ([string]::IsNullOrWhiteSpace($JoltPath)) {
    throw "Jolt source path is missing. Configure Jolt Physics in the Voodoo Editor or pass -JoltPath."
}

$emsdkRoot = (Resolve-Path $EmsdkPath).Path
$joltRoot = (Resolve-Path $JoltPath).Path
$emsdkEnv = Join-Path $emsdkRoot "emsdk_env.bat"
$emsdkShell = Join-Path $emsdkRoot "emsdk_env.sh"
if ($env:OS -eq "Windows_NT") {
    if (-not (Test-Path $emsdkEnv -PathType Leaf)) {
        throw "emsdk_env.bat was not found under the configured SDK root: $emsdkRoot"
    }
} elseif (-not (Test-Path $emsdkShell -PathType Leaf)) {
    throw "emsdk_env.sh was not found under the configured SDK root: $emsdkRoot"
}
if (-not (Test-Path (Join-Path $joltRoot "Build/CMakeLists.txt") -PathType Leaf)) {
    throw "Jolt Build/CMakeLists.txt was not found under: $joltRoot"
}
if (-not (Test-Path (Join-Path $joltRoot "Jolt/Jolt.h") -PathType Leaf)) {
    throw "Jolt/Jolt.h was not found under: $joltRoot"
}

# Import the SDK environment into this PowerShell process. This supports
# Emscripten 6.x .exe launchers and older SDK layouts.
$env:EMSDK = $emsdkRoot
if ($env:OS -eq "Windows_NT") {
    $environmentLines = & $env:ComSpec /d /s /c ('call "' + $emsdkEnv + '" >nul && set')
} else {
    $environmentLines = & bash -c 'source "$1" >/dev/null && env' _ $emsdkShell
}
if ($LASTEXITCODE -ne 0) {
    throw "Could not initialize the Emscripten SDK under $emsdkRoot"
}
foreach ($line in $environmentLines) {
    if ($line -match "^([^=]+)=(.*)$") {
        [Environment]::SetEnvironmentVariable($matches[1], $matches[2], "Process")
    }
}
$env:EMSDK = $emsdkRoot
$env:JOLT_PHYSICS_DIR = $joltRoot

$emcmake = Get-Command emcmake -ErrorAction SilentlyContinue
if (-not $emcmake) {
    $candidate = Join-Path $emsdkRoot "upstream/emscripten/emcmake.exe"
    if (Test-Path $candidate -PathType Leaf) {
        $emcmakePath = $candidate
    } else {
        throw "emcmake was not found after initializing EMSDK at $emsdkRoot"
    }
} else {
    $emcmakePath = $emcmake.Source
}
if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
    throw "CMake was not found. Install CMake and ensure cmake is on PATH."
}

$buildDir = Join-Path $joltRoot "Build/WASM_Distribution"
$cmakeSource = Join-Path $joltRoot "Build"

Write-Host "[JoltWeb] EMSDK: $emsdkRoot"
Write-Host "[JoltWeb] Jolt:  $joltRoot"
Write-Host "[JoltWeb] Configuring deterministic, non-SIMD WebAssembly build..."

$cmakeArgs = @(
    "cmake", "-S", $cmakeSource, "-B", $buildDir,
    "-DCMAKE_BUILD_TYPE=Distribution",
    "-DCROSS_PLATFORM_DETERMINISTIC=ON",
    "-DENABLE_ALL_WARNINGS=OFF",
    "-DINTERPROCEDURAL_OPTIMIZATION=OFF",
    "-DENABLE_OBJECT_STREAM=OFF",
    "-DDEBUG_RENDERER_IN_DEBUG_AND_RELEASE=OFF",
    "-DPROFILER_IN_DEBUG_AND_RELEASE=OFF",
    "-DUSE_AVX2=OFF", "-DUSE_AVX=OFF",
    "-DUSE_SSE4_1=OFF", "-DUSE_SSE4_2=OFF",
    "-DUSE_LZCNT=OFF", "-DUSE_TZCNT=OFF",
    "-DUSE_F16C=OFF", "-DUSE_FMADD=OFF",
    "-DUSE_WASM_SIMD=OFF",
    "-DTARGET_UNIT_TESTS=OFF",
    "-DTARGET_HELLO_WORLD=OFF",
    "-DTARGET_PERFORMANCE_TEST=OFF",
    "-DTARGET_SAMPLES=OFF",
    "-DTARGET_VIEWER=OFF",
    "-DDISABLE_CUSTOM_ALLOCATOR=ON"
)
& $emcmakePath @cmakeArgs
if ($LASTEXITCODE -ne 0) {
    throw "Jolt WebAssembly CMake configuration failed with exit code $LASTEXITCODE"
}

Write-Host "[JoltWeb] Building static Jolt library..."
& cmake --build $buildDir --config Distribution --target Jolt --parallel
if ($LASTEXITCODE -ne 0) {
    throw "Jolt WebAssembly compilation failed with exit code $LASTEXITCODE"
}

$archive = Get-ChildItem -Path $buildDir -Filter "libJolt.a" -File -Recurse |
    Sort-Object FullName |
    Select-Object -First 1
if (-not $archive) {
    throw "Jolt build completed but libJolt.a was not found under $buildDir"
}

Write-Host "[JoltWeb] SUCCESS: $($archive.FullName)"
Write-Host "[JoltWeb] Cargo will use this archive through JOLT_WASM_LIBRARY_DIR."
