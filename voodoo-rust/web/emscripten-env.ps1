function Initialize-VoodooEmscriptenEnvironment {
    param(
        [Parameter(Mandatory = $true)]
        [string]$EmsdkPath
    )

    $configuredPath = $EmsdkPath.Trim().Trim('"').Trim("'")
    if ([string]::IsNullOrWhiteSpace($configuredPath)) {
        throw "Emscripten SDK path is empty. Configure EMSDK in Package Configuration."
    }

    $resolved = (Resolve-Path $configuredPath -ErrorAction Stop).Path
    $compilerNames = @("emcc.exe", "emcc.bat", "emcc", "emcc.py")
    $hasCompiler = $false
    foreach ($name in $compilerNames) {
        if (Test-Path (Join-Path $resolved $name) -PathType Leaf) {
            $hasCompiler = $true
            break
        }
    }

    if ($hasCompiler) {
        # The user may enter the upstream/emscripten directory instead of the SDK root.
        $emscriptenBin = $resolved
        $sdkRoot = Split-Path (Split-Path $resolved -Parent) -Parent
    } else {
        $sdkRoot = $resolved
        $emscriptenBin = Join-Path $sdkRoot "upstream/emscripten"
    }

    if (-not (Test-Path $emscriptenBin -PathType Container)) {
        throw "Emscripten compiler directory not found: $emscriptenBin"
    }

    $activationScript = Join-Path $sdkRoot "emsdk_env.bat"
    if (-not (Test-Path $activationScript -PathType Leaf)) {
        throw "emsdk_env.bat not found under the configured SDK root: $sdkRoot"
    }

    # Import the complete SDK environment into this PowerShell process.
    # emsdk_env.bat is the activation script; compiler launchers are resolved separately.
    $environmentLines = & $env:ComSpec /d /s /c ('call "' + $activationScript + '" >nul && set')
    if ($LASTEXITCODE -ne 0) {
        throw "Could not initialize Emscripten SDK: $sdkRoot"
    }
    foreach ($line in $environmentLines) {
        $separator = $line.IndexOf("=")
        if ($separator -gt 0) {
            $key = $line.Substring(0, $separator)
            $value = $line.Substring($separator + 1)
            [Environment]::SetEnvironmentVariable($key, $value, "Process")
        }
    }

    $findCompiler = {
        param([string]$Name)
        # Emscripten 6.x uses native .exe launchers. Prefer them; keep older
        # .bat / extensionless SDK layouts as compatibility fallbacks.
        foreach ($suffix in @(".exe", ".bat", "")) {
            $candidate = Join-Path $emscriptenBin ($Name + $suffix)
            if (Test-Path $candidate -PathType Leaf) {
                return $candidate
            }
        }
        return $null
    }

    $emcc = & $findCompiler "emcc"
    $emxx = & $findCompiler "em++"
    $emar = & $findCompiler "emar"
    if (-not $emar) {
        $llvmAr = Join-Path $sdkRoot "upstream/bin/llvm-ar.exe"
        if (-not (Test-Path $llvmAr -PathType Leaf)) {
            $llvmAr = Join-Path $sdkRoot "upstream/bin/llvm-ar"
        }
        if (Test-Path $llvmAr -PathType Leaf) {
            $emar = $llvmAr
        }
    }

    if (-not $emcc) {
        throw "Emscripten C compiler not found in $emscriptenBin (checked emcc.exe, emcc.bat and emcc)."
    }
    if (-not $emxx) {
        throw "Emscripten C++ compiler not found in $emscriptenBin (checked em++.exe, em++.bat and em++)."
    }
    if (-not $emar) {
        throw "Emscripten archiver not found in $emscriptenBin or $sdkRoot/upstream/bin."
    }

    $env:EMSDK = $sdkRoot
    $env:EMCC = $emcc
    $env:EMXX = $emxx
    $env:EMAR = $emar
    $env:CC = $emcc
    $env:CXX = $emxx
    $env:AR = $emar
    $env:PATH = "$emscriptenBin;$(Join-Path $sdkRoot 'upstream/bin');$env:PATH"

    foreach ($target in @("wasm32-unknown-emscripten", "wasm32_unknown_emscripten")) {
        [Environment]::SetEnvironmentVariable("CC_$target", $emcc, "Process")
        [Environment]::SetEnvironmentVariable("CXX_$target", $emxx, "Process")
        [Environment]::SetEnvironmentVariable("AR_$target", $emar, "Process")
    }
    $env:CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER = $emxx

    Write-Host "[Emscripten] SDK: $sdkRoot"
    Write-Host "[Emscripten] C compiler: $emcc"
    Write-Host "[Emscripten] C++ compiler: $emxx"
    Write-Host "[Emscripten] Archiver: $emar"

    return [PSCustomObject]@{
        SdkRoot = $sdkRoot
        EmscriptenBin = $emscriptenBin
        Emcc = $emcc
        Emxx = $emxx
        Emar = $emar
    }
}
