$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
$cargoFeatures = @("--features", "web-runtime")

if ($env:VOODOO_WEB_JOLT -eq "1") {
    if ([string]::IsNullOrWhiteSpace($env:JOLT_PHYSICS_DIR)) {
        throw "VOODOO_WEB_JOLT=1 requires JOLT_PHYSICS_DIR to point to the JoltPhysics source root."
    }

    $cargoFeatures = @("--features", "web-runtime,voodoo-physics/jolt-cpp")
    Write-Host "[WebPhysics] Building with Jolt WebAssembly backend."
} else {
    Write-Host "[WebPhysics] Building with deterministic fallback. Set VOODOO_WEB_JOLT=1 to enable Jolt."
}
cargo build -p voodoo-runtime --bin voodoo-runtime-web --profile wasm-release --target wasm32-unknown-emscripten --target-dir target/web-runtime --config .cargo/config-web-runtime.toml @cargoFeatures
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$stage = "packages/web"
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Get-ChildItem "target/web-runtime/wasm32-unknown-emscripten/wasm-release" -File | Where-Object { $_.Name -in @("voodoo-runtime-web.js", "voodoo_runtime_web.wasm", "voodoo_runtime_web.data") } | Copy-Item -Destination $stage -Force
Copy-Item "web/shell-runtime.html" (Join-Path $stage "shell.html") -Force
Copy-Item "web/.htaccess" (Join-Path $stage ".htaccess") -Force
$workerStage = Join-Path $stage "physics-worker"
New-Item -ItemType Directory -Force -Path $workerStage | Out-Null
Copy-Item "web/physics-worker/protocol.mjs" $workerStage -Force
Copy-Item "web/physics-worker/host.mjs" $workerStage -Force
if ($env:VOODOO_WEB_PHYSICS_WORKER -eq "1") {
    if ($env:VOODOO_WEB_JOLT -ne "1") {
        throw "VOODOO_WEB_PHYSICS_WORKER=1 requires VOODOO_WEB_JOLT=1."
    }
    & web/build-physics-worker.ps1
    if ($LASTEXITCODE -ne 0) { throw "Dedicated Jolt physics worker build failed." }
    Copy-Item "web/physics-worker/worker.mjs" $workerStage -Force
    Copy-Item "web/physics-worker/smoke-test.html" $workerStage -Force
    Copy-Item "web/physics-worker/jolt-physics-worker.mjs" $workerStage -Force
    Copy-Item "web/physics-worker/jolt-physics-worker.wasm" $workerStage -Force
}
