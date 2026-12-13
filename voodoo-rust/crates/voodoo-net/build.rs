use std::path::{Path, PathBuf};

fn emscripten_tool(sdk_root: &Path, emscripten_bin: &Path, names: &[&str]) -> Option<PathBuf> {
    names
        .iter()
        .map(|name| emscripten_bin.join(name))
        .chain(names.iter().map(|name| sdk_root.join("upstream").join("bin").join(name)))
        .find(|path| path.is_file())
}

fn main() {
    println!("cargo:rerun-if-changed=c_shim/webrtc_emscripten.c");
    println!("cargo:rerun-if-env-changed=EMSDK");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "emscripten" {
        return;
    }

    let mut build = cc::Build::new();
    build.file("c_shim/webrtc_emscripten.c");

    // cc-rs on Windows may default to the legacy emar.bat launcher even
    // when a recent Emscripten SDK only provides native .exe launchers.
    // Resolve tools from EMSDK explicitly so plain cargo build works too.
    if let Some(sdk) = std::env::var_os("EMSDK").map(PathBuf::from) {
        let sdk = sdk.canonicalize().unwrap_or(sdk);
        let emscripten_bin = sdk.join("upstream").join("emscripten");

        if let Some(compiler) = emscripten_tool(
            &sdk,
            &emscripten_bin,
            &["emcc.exe", "emcc.bat", "emcc"],
        ) {
            build.compiler(compiler);
        }

        // Prefer Emscripten emar; llvm-ar is a compatible archive fallback.
        if let Some(archiver) = emscripten_tool(
            &sdk,
            &emscripten_bin,
            &["emar.exe", "emar.bat", "emar", "llvm-ar.exe", "llvm-ar"],
        ) {
            build.archiver(archiver);
        }

        let llvm_bin = sdk.join("upstream").join("bin");
        if let Some(path) = std::env::var_os("PATH") {
            let mut paths = vec![emscripten_bin, llvm_bin];
            paths.extend(std::env::split_paths(&path));
            if let Ok(path) = std::env::join_paths(paths) {
                std::env::set_var("PATH", path);
            }
        }
    }

    build.compile("voodoo_webrtc_emscripten");
}