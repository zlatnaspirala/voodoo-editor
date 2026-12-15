$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo build -p voodoo-editor --bin voodoo-editor-app --release --target wasm32-unknown-emscripten --target-dir target/web-editor --config .cargo/config-web-editor.toml
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$stage = "packages/web-editor"
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Get-ChildItem "target/web-editor/wasm32-unknown-emscripten/release" -File | Where-Object { $_.Name -in @("voodoo-editor-app.js", "voodoo-editor-app.wasm", "voodoo-editor-app.data") } | Copy-Item -Destination $stage -Force
Copy-Item "web/shell-editor.html" (Join-Path $stage "shell.html") -Force
