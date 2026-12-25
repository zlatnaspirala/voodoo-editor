param(
    [string]$EmsdkPath = $env:EMSDK,
    [string]$JoltPath = $env:JOLT_PHYSICS_DIR,
    [string]$JoltLibraryDir = $env:JOLT_WASM_LIBRARY_DIR,
    [string]$OutputDir = (Join-Path $PSScriptRoot "physics-worker")
)

$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

if ([string]::IsNullOrWhiteSpace($EmsdkPath)) { throw "EMSDK is required." }
if ([string]::IsNullOrWhiteSpace($JoltPath)) { throw "JOLT_PHYSICS_DIR is required." }
$emsdkRoot = (Resolve-Path $EmsdkPath).Path
$joltRoot = (Resolve-Path $JoltPath).Path
$bridgeDir = Join-Path $repoRoot "crates/voodoo-physics/cpp"
$bridgeSource = Join-Path $bridgeDir "joltc_bridge.cpp"
if (-not (Test-Path $bridgeSource -PathType Leaf)) { throw "Jolt bridge source not found: $bridgeSource" }

$env:EMSDK = $emsdkRoot
$env:JOLT_PHYSICS_DIR = $joltRoot
$env:EMSDK = $emsdkRoot
if ($env:OS -eq "Windows_NT") {
    $envPath = Join-Path $emsdkRoot "emsdk_env.bat"
    if (-not (Test-Path $envPath -PathType Leaf)) { throw "emsdk_env.bat not found: $envPath" }
    $environmentLines = & $env:ComSpec /d /s /c ('call "' + $envPath + '" >nul && set')
} else {
    $envPath = Join-Path $emsdkRoot "emsdk_env.sh"
    if (-not (Test-Path $envPath -PathType Leaf)) { throw "emsdk_env.sh not found: $envPath" }
    $environmentLines = & bash -c 'source "$1" >/dev/null && env' _ $envPath
}
if ($LASTEXITCODE -ne 0) { throw "Could not initialize Emscripten SDK." }
foreach ($line in $environmentLines) {
    if ($line -match "^([^=]+)=(.*)$") {
        [Environment]::SetEnvironmentVariable($matches[1], $matches[2], "Process")
    }
}
$env:EMSDK = $emsdkRoot
$emxx = Get-Command em++ -ErrorAction SilentlyContinue
if (-not $emxx) { throw "em++ was not found after activating EMSDK." }

if ([string]::IsNullOrWhiteSpace($JoltLibraryDir)) {
    $searchRoot = Join-Path $joltRoot "Build/WASM_Distribution"
} else {
    $searchRoot = (Resolve-Path $JoltLibraryDir).Path
}
$archive = Get-ChildItem -Path $searchRoot -Filter "libJolt.a" -File -Recurse -ErrorAction SilentlyContinue |
    Sort-Object FullName | Select-Object -First 1
if (-not $archive) {
    throw "libJolt.a not found under $searchRoot. Run web/build-jolt-wasm.ps1 first or set JOLT_WASM_LIBRARY_DIR."
}

New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$output = Join-Path $OutputDir "jolt-physics-worker.mjs"
$exports = @(
    "_malloc", "_free",
    "_voodoo_jolt_create", "_voodoo_jolt_destroy",
    "_voodoo_jolt_character_create", "_voodoo_jolt_character_destroy",
    "_voodoo_jolt_character_set_position", "_voodoo_jolt_character_move",
    "_voodoo_jolt_remove_body", "_voodoo_jolt_add_box", "_voodoo_jolt_add_sphere",
    "_voodoo_jolt_add_convex_hull", "_voodoo_jolt_add_mesh",
    "_voodoo_jolt_apply_impulse", "_voodoo_jolt_move_kinematic", "_voodoo_jolt_set_motion_type", "_voodoo_jolt_get_body_velocities", "_voodoo_jolt_set_body_velocities",
    ""_voodoo_jolt_step", "_voodoo_jolt_read_transforms", "_voodoo_jolt_poll_collisions", "_voodoo_jolt_poll_character_contacts""
) -join ","
$exportedFunctions = "['" + ($exports -replace ",", "','") + "']"

# The worker accesses Emscripten's typed heap views directly when uploading
# collider geometry and reading native Jolt output buffers. Export those views
# on the modularized Module object; exporting only cwrap leaves HEAPF32/HEAPU32
# undefined and makes the first mesh collider fail during registration.
$runtimeMethods = "['cwrap','HEAPF32','HEAPU32','HEAPU8']"
$arguments = @(
    "-O3", "-std=c++17",
    "-DJPH_CROSS_PLATFORM_DETERMINISTIC",
    "-DJPH_DISABLE_CUSTOM_ALLOCATOR",
    "-I", $joltRoot,
    "-I", $bridgeDir,
    $bridgeSource,
    $archive.FullName,
    "-o", $output,
    "-sMODULARIZE=1",
    "-sEXPORT_ES6=1",
    "-sEXPORT_NAME=createJoltPhysicsModule",
    "-sENVIRONMENT=worker",
    "-sFILESYSTEM=0",
    "-sALLOW_MEMORY_GROWTH=1",
    "-sINITIAL_MEMORY=134217728",
    "-sMAXIMUM_MEMORY=2147483648",
    "-sSTACK_SIZE=1048576",
    "-sEXPORTED_FUNCTIONS=$exportedFunctions",
    "-sEXPORTED_RUNTIME_METHODS=$runtimeMethods"
)
Write-Host "[PhysicsWorker] Linking worker-owned Jolt module..."
Write-Host "[PhysicsWorker] Jolt archive: $($archive.FullName)"
& $emxx.Source @arguments
if ($LASTEXITCODE -ne 0) { throw "Worker Jolt Emscripten link failed with exit code $LASTEXITCODE" }

$wasm = Join-Path $OutputDir "jolt-physics-worker.wasm"
if (-not (Test-Path $output -PathType Leaf) -or -not (Test-Path $wasm -PathType Leaf)) {
    throw "Emscripten completed without producing both worker module files."
}
Write-Host "[PhysicsWorker] SUCCESS: $output"
Write-Host "[PhysicsWorker] SUCCESS: $wasm"
