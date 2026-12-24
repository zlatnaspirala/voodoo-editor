@echo off
setlocal
set "SCRIPT_DIR=%~dp0"
set "EMSDK_ROOT=%~1"
set "JOLT_ROOT=%~2"

if not defined EMSDK_ROOT set "EMSDK_ROOT=%EMSDK%"
if not defined JOLT_ROOT set "JOLT_ROOT=%JOLT_PHYSICS_DIR%"

if not defined EMSDK_ROOT (
  echo [JoltWeb] Usage: build-jolt-wasm.bat "C:\path\to\emsdk" "C:\path\to\JoltPhysics"
  echo [JoltWeb] Or set EMSDK and JOLT_PHYSICS_DIR first.
  exit /b 2
)
if not defined JOLT_ROOT (
  echo [JoltWeb] JOLT_PHYSICS_DIR is missing.
  exit /b 2
)

powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT_DIR%build-jolt-wasm.ps1" -EmsdkPath "%EMSDK_ROOT%" -JoltPath "%JOLT_ROOT%"
exit /b %ERRORLEVEL%
