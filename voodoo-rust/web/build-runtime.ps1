$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo build -p voodoo-runtime --bin voodoo-runtime-web --release --target wasm32-unknown-emscripten --target-dir target/web-runtime --config .cargo/config-web-runtime.toml
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$stage = "packages/web"
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Get-ChildItem "target/web-runtime/wasm32-unknown-emscripten/release" -File | Where-Object { $_.Name -in @("voodoo-runtime-web.js", "voodoo-runtime-web.wasm", "voodoo-runtime-web.data") } | Copy-Item -Destination $stage -Force
Copy-Item "web/shell-runtime.html" (Join-Path $stage "shell.html") -Force
