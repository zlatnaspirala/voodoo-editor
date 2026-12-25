# New workflow

<pre>
Editor configuration
    |
    +-- EMSDK path
    |
    +-- JOLT_PHYSICS_DIR
             |
             v
web/build-jolt-wasm.ps1
    |
    +-- Initialize Emscripten automatically
    +-- Configure deterministic Jolt WASM
    +-- Disable SIMD
    +-- Build libJolt.a
             |
             v
Editor discovers archive directory
    |
    +-- JOLT_WASM_LIBRARY_DIR
    +-- JOLT_PHYSICS_DIR
             |
             v
Cargo Web Runtime build
    |
    +-- voodoo-physics/jolt-cpp
             |
             v
packages/web
</pre>


```
$env:VOODOO_WEB_JOLT = "1"
$env:VOODOO_WEB_PHYSICS_WORKER = "1"
$env:JOLT_PHYSICS_DIR = "F:\ path to JoltPhysics"
$env:JOLT_WASM_LIBRARY_DIR = " path to \JoltPhysics\Build\WASM_Distribution"

.\web\build-runtime.ps1
```

Windows case for my computer:
```
$env:JOLT_PHYSICS_DIR = "F:\htdocs\PRIVATE_SERVER\jolt\JoltPhysics"             
$env:VOODOO_WEB_PHYSICS_WORKER = "1"
$env:VOODOO_WEB_JOLT = "1"  
web/build-runtime.ps1 
```


Terminal cmd test :
```
cargo build -p voodoo-runtime --no-default-features --features web-runtime,voodoo-physics/jolt-cpp --target wasm32-unknown-emscripten
```
