$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($env:JOLT_PHYSICS_DIR)) {
    throw "Set JOLT_PHYSICS_DIR to the JoltPhysics source root before running this script."
}

$joltRoot = (Resolve-Path $env:JOLT_PHYSICS_DIR).Path
$buildDir = Join-Path $joltRoot "Build/WASM_Distribution"

if (-not (Get-Command emcmake -ErrorAction SilentlyContinue)) {
    throw "emcmake was not found. Activate the Emscripten SDK environment first."
}
if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
    throw "cmake was not found. Install CMake and ensure it is on PATH."
}

Write-Host "[JoltWeb] Configuring deterministic Emscripten Distribution build..."
& emcmake cmake -S $joltRoot -B $buildDir -DCMAKE_BUILD_TYPE=Distribution -DTARGET_HELLO_WORLD=OFF -DTARGET_PERFORMANCE_TEST=OFF -DCROSS_PLATFORM_DETERMINISTIC=ON -DDISABLE_CUSTOM_ALLOCATOR=ON -DUSE_WASM_SIMD=OFF
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[JoltWeb] Building static Jolt library..."
& cmake --build $buildDir --config Distribution --target Jolt --parallel
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$archive = Get-ChildItem -Path $buildDir -Filter "libJolt.a" -File -Recurse | Select-Object -First 1
if (-not $archive) {
    throw "Jolt build completed but libJolt.a was not found under $buildDir."
}

Write-Host "[JoltWeb] Ready: $($archive.FullName)"
Write-Host "[JoltWeb] Next, set VOODOO_WEB_JOLT=1 and run web/build-runtime.ps1."
