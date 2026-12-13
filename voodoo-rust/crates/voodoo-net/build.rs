use std::path::{Path, PathBuf};

fn emscripten_tool(sdk_root: &Path, emscripten_bin: &Path, names: &[&str]) -> Option<PathBuf> {
    names
        .iter()
        .map(|name| emscripten_bin.join(name))
        .chain(names.iter().map(|name| sdk_root.join("upstream").join("bin").join(name)))
        .find(|path| path.is_file())
}

fn configured_sdk_root() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("EMSDK").map(PathBuf::from) {
        return Some(path);
    }

    // Also infer the SDK from cc-rs target-specific compiler settings. This
    // supports direct Cargo builds where CC is configured but EMSDK is not.
    for key in [
        "CC_wasm32_unknown_emscripten",
        "CC_wasm32-unknown-emscripten",
        "TARGET_CC",
        "CC",
    ] {
        let Some(compiler) = std::env::var_os(key).map(PathBuf::from) else {
            continue;
        };
        let Some(emscripten_bin) = compiler.parent() else {
            continue;
        };
        if emscripten_bin.file_name().is_some_and(|name| name == "emscripten") {
            if let Some(upstream) = emscripten_bin.parent() {
                if let Some(root) = upstream.parent() {
                    return Some(root.to_path_buf());
                }
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=c_shim/webrtc_emscripten.c");
    for key in [
        "EMSDK",
        "CC_wasm32_unknown_emscripten",
        "CC_wasm32-unknown-emscripten",
        "TARGET_CC",
        "CC",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "emscripten" {
        return;
    }

    let mut build = cc::Build::new();
    build.file("c_shim/webrtc_emscripten.c");

    // cc-rs on Windows may default to the legacy emar.bat launcher even
    // when a recent Emscripten SDK only provides native .exe launchers.
    // Resolve tools explicitly so direct Cargo builds work as well.
    if let Some(sdk) = configured_sdk_root() {
        let sdk = sdk.canonicalize().unwrap_or(sdk);
        let emscripten_bin = sdk.join("upstream").join("emscripten");

        if let Some(compiler) = emscripten_tool(
            &sdk,
            &emscripten_bin,
            &["emcc.exe", "emcc.bat", "emcc"],
        ) {
            build.compiler(compiler);
        }

        // Prefer the Emscripten archiver; llvm-ar is compatible for creating
        // this static archive and is present in the SDK LLVM tool directory.
        if let Some(archiver) = emscripten_tool(
            &sdk,
            &emscripten_bin,
            &["emar.exe", "emar.bat", "emar", "llvm-ar.exe", "llvm-ar"],
        ) {
            build.archiver(archiver);
        }
    }

    build.compile("voodoo_webrtc_emscripten");
}