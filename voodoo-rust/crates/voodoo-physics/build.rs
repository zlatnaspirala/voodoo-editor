use std::path::{Path, PathBuf};

fn find_library(root: &Path, file_name: &str) -> Option<PathBuf> {
    let mut pending = vec![root.to_path_buf()];
    let mut libraries = Vec::new();

    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name().and_then(|name| name.to_str()) == Some(file_name) {
                libraries.push(path);
            }
        }
    }

    libraries.sort_by_key(|path| {
        let components = path
            .components()
            .filter_map(|component| component.as_os_str().to_str())
            .map(str::to_ascii_lowercase)
            .collect::<Vec<_>>();
        let has_component = |name: &str| components.iter().any(|component| component == name);
        (
            has_component("debug"),
            !has_component("distribution"),
            !has_component("release"),
            path.components().count(),
            path.clone(),
        )
    });

    libraries.into_iter().next()
}

fn main() {
    println!("cargo:rerun-if-changed=cpp/joltc_bridge.h");
    println!("cargo:rerun-if-changed=cpp/joltc_bridge.cpp");
    println!("cargo:rerun-if-env-changed=JOLT_PHYSICS_DIR");
    println!("cargo:rerun-if-env-changed=JOLT_WASM_LIBRARY_DIR");

    let jolt_enabled = std::env::var("CARGO_FEATURE_JOLT_CPP").is_ok();
    if !jolt_enabled {
        return;
    }

    let jolt_dir = std::env::var("JOLT_PHYSICS_DIR").expect(
        "JOLT_PHYSICS_DIR must point to the cloned JoltPhysics repository when feature 'jolt-cpp' is enabled",
    );

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_os == "windows" && target_env == "msvc" {
        let build_dir = Path::new(&jolt_dir).join("Build").join("Windows");
        let library = find_library(&build_dir, "Jolt.lib")
            .unwrap_or_else(|| {
                panic!(
                    "Jolt.lib was not found under {}. Run scripts\\install_all.bat (Full Stack) to configure and build Jolt for Windows (Release).",
                    build_dir.display()
                )
            });
        let library_dir = library
            .parent()
            .expect("Jolt library has no parent directory");
        println!("cargo:warning=Using Jolt library: {}", library.display());
        println!("cargo:rerun-if-changed={}", library.display());
        println!("cargo:rustc-link-search=native={}", library_dir.display());
    } else if target_os == "android" {
        let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
        let android_abi = match target_arch.as_str() {
            "aarch64" => "arm64-v8a",
            "arm" => "armeabi-v7a",
            "x86_64" => "x86_64",
            "x86" => "x86",
            other => panic!("Unsupported Android architecture for Jolt: {other}"),
        };
        let android_build_dir = Path::new(&jolt_dir)
            .join("Build")
            .join("Voodoo")
            .join("Android")
            .join(android_abi);
        let library = find_library(&android_build_dir, "libJolt.a")
            .unwrap_or_else(|| {
                panic!(
                    "Android Jolt archive (libJolt.a) for ABI '{android_abi}' was not found under {}. Build Jolt for this Android ABI first.",
                    android_build_dir.display()
                )
            });
        let library_dir = library
            .parent()
            .expect("Android Jolt archive has no parent directory");
        println!("cargo:warning=Using Android Jolt library: {}", library.display());
        println!("cargo:rerun-if-changed={}", library.display());
        println!("cargo:rustc-link-search=native={}", library_dir.display());
    } else if target_os == "emscripten" {
        let build_dir = Path::new(&jolt_dir).join("Build");
        let configured_dir = std::env::var_os("JOLT_WASM_LIBRARY_DIR").map(PathBuf::from);
        let library = configured_dir
            .as_deref()
            .and_then(|dir| find_library(dir, "libJolt.a"))
            .or_else(|| find_library(&build_dir.join("WASM_Distribution"), "libJolt.a"))
            .or_else(|| find_library(&build_dir.join("WASM_Release"), "libJolt.a"))
            .or_else(|| find_library(&build_dir.join("WASM_Debug"), "libJolt.a"))
            .unwrap_or_else(|| {
                panic!(
                    "The Jolt WebAssembly static library (libJolt.a) was not found. Build Jolt with Emscripten first, or set JOLT_WASM_LIBRARY_DIR to the directory containing libJolt.a. See docs/web-runtime-networking.md."
                )
            });
        let library_dir = library
            .parent()
            .expect("Jolt WebAssembly library has no parent directory");
        println!("cargo:warning=Using Jolt WebAssembly library: {}", library.display());
        println!("cargo:rerun-if-changed={}", library.display());
        println!("cargo:rustc-link-search=native={}", library_dir.display());
    }

    let mut build = cc::Build::new();

    let profile = std::env::var("PROFILE").unwrap_or_default();
    if profile == "release" {
        build.define("NDEBUG", None);
    }

    println!("cargo:warning=Jolt bridge target OS: {target_os}");
    println!("cargo:warning=Jolt bridge target arch: {}", std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default());
    println!("cargo:warning=Jolt bridge profile: {}", std::env::var("PROFILE").unwrap_or_default());
    println!("cargo:warning=Jolt bridge deterministic: enabled");
    build
        .cpp(true)
        .std("c++17")
        .include(&jolt_dir)
        .include("cpp")
        .file("cpp/joltc_bridge.cpp")
        .define("JPH_CROSS_PLATFORM_DETERMINISTIC", None);
    if target_os == "emscripten" {
        build.define("JPH_DISABLE_CUSTOM_ALLOCATOR", None);
    } else if target_os == "ios" {
        build.define("JPH_DISABLE_CUSTOM_ALLOCATOR", None);
    } else if target_os == "android" {
        build.define("JPH_OBJECT_LAYER_BITS", Some("16"))
          .define("JPH_OBJECT_STREAM", None)
          .define("JPH_PROFILE_ENABLED", None)
          .define("JPH_USE_CPU_COMPUTE", None);
    }

    build.compile("voodoo_joltc_bridge");
    println!("cargo:rustc-link-lib=static=Jolt");
}
