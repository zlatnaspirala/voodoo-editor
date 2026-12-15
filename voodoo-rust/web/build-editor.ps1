$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo build -p voodoo-editor --bin voodoo-editor-app --profile wasm-release --target wasm32-unknown-emscripten --target-dir target/web-editor --config .cargo/config-web-editor.toml
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$stage = "packages/web-editor"
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Get-ChildItem "target/web-editor/wasm32-unknown-emscripten/wasm-release" -File | Where-Object { $_.Name -in @("voodoo-editor-app.js", "voodoo_editor_app.wasm", "voodoo_editor_app.data") } | Copy-Item -Destination $stage -Force
Copy-Item "web/shell-editor.html" (Join-Path $stage "shell.html") -Force
