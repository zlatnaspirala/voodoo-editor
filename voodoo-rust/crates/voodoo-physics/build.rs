use std::path::{Path, PathBuf};

fn find_jolt_library(root: &Path) -> Option<PathBuf> {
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
            } else if path.file_name().and_then(|name| name.to_str()) == Some("Jolt.lib") {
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
        let build_dir = Path::new(&jolt_dir).join("Build");
        let preferred_build_dir = build_dir.join("out");
        let library = find_jolt_library(&preferred_build_dir)
            .or_else(|| find_jolt_library(&build_dir))
            .unwrap_or_else(|| {
                panic!(
                    "Jolt.lib was not found under {}. Build Jolt for Windows (Release) first.",
                    build_dir.display()
                )
            });
        let library_dir = library
            .parent()
            .expect("Jolt library has no parent directory");
        println!("cargo:warning=Using Jolt library: {}", library.display());
        println!("cargo:rerun-if-changed={}", library.display());
        println!("cargo:rustc-link-search=native={}", library_dir.display());
    }

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .include(&jolt_dir)
        .include("cpp")
        .file("cpp/joltc_bridge.cpp")
        .define("JPH_CROSS_PLATFORM_DETERMINISTIC", None);

    if target_os == "emscripten" {
        build.flag("-msimd128").define("JPH_DISABLE_CUSTOM_ALLOCATOR", None);
    } else if target_os == "ios" {
        build.define("JPH_DISABLE_CUSTOM_ALLOCATOR", None);
    }

    build.compile("voodoo_joltc_bridge");
    println!("cargo:rustc-link-lib=Jolt");
}
