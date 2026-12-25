param(
    [string]$EmsdkPath = $env:EMSDK
)

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
. (Join-Path $PSScriptRoot "emscripten-env.ps1")

if ([string]::IsNullOrWhiteSpace($EmsdkPath)) {
    $packageConfigPath = Join-Path (Get-Location) "voodoo.package.config.json"
    if (Test-Path $packageConfigPath -PathType Leaf) {
        try {
            $packageConfig = Get-Content $packageConfigPath -Raw | ConvertFrom-Json
            $EmsdkPath = [string]$packageConfig.emsdk_path
        } catch {
            throw "Could not read package configuration $packageConfigPath : $_"
        }
    }
}

$null = Initialize-VoodooEmscriptenEnvironment -EmsdkPath $EmsdkPath

cargo build -p voodoo-editor --bin voodoo-editor-app --profile wasm-release --target wasm32-unknown-emscripten --target-dir target/web-editor --config .cargo/config-web-editor.toml
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$stage = "packages/web-editor"
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Get-ChildItem "target/web-editor/wasm32-unknown-emscripten/wasm-release" -File | Where-Object { $_.Name -in @("voodoo-editor-app.js", "voodoo_editor_app.wasm", "voodoo_editor_app.data") } | Copy-Item -Destination $stage -Force
Copy-Item "web/shell-editor.html" (Join-Path $stage "shell.html") -Force
