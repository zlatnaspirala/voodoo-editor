use crate::assets::{AssetKind, AssetRegistry, PbrMaterialDocument};
use crate::egui_rhi::EguiRhiRenderer;
use crate::input::{ControllerKind, ControllerRuntime, EditorCameraState, KeyboardState};
use crate::project::{
    ProjectState, SavedAnimationClip, SavedEntity, SavedMaterial, SavedPhysics, SavedPrimitiveKind, SavedProjectFile,
    SavedRenderSettings, SavedMeshGeometry, SavedMeshMaterial, SavedMeshSlot, SavedGeometryRef, SavedCinematicPath, SavedProjectileAsset, SavedProjectileLauncher, SavedNetworkSettings, SubScriptData,
};
use crate::ui::ai_node_window::AiNodeWindowState;
use crate::ui::character_editor::{CharacterEditorState, CharacterRigData};
use crate::ui::assets_panel::{AssetsPanelAction, AssetsPanelState};
use crate::ui::game_ui::UiCanvasEditorExt;
use voodoo_runtime::ui::{UiCanvas, UiElementKind, UiInteractionEvent};
use crate::ui::gizmo::{GizmoMode, GizmoState};
use crate::ui::hierarchy::{HierarchyUiState, PendingSpawnKind};
use crate::ui::node_canvas::{GraphEditorTab, NodeCanvasState};
use crate::ui::subscript_window::SubScriptWindowState;
use crate::ui::viewport::{draw_render_controls, draw_render_info};
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use voodoo_runtime::{
    core as voodoo_core, gltf as voodoo_gltf, graph as voodoo_graph, net as voodoo_net,
    physics as voodoo_physics, render as voodoo_render, rhi as voodoo_rhi,
    execute_main_script_frame, execute_sub_script_event, execute_sub_script_frame,
};
use voodoo_graph::compile_visual_script;
use voodoo_core::{
    Aabb, EntityId, KinematicCollider, KinematicRole, LightData, LightId, LightKind, MaterialId,
    MeshId, ProbeId, ProjectionMode, ReflectionProbeData, Scene, SceneCameraData, SplatId, Transform,
    Text3DData, VertexAnimMode, WaterPlaneData,
};
use voodoo_gltf::{
    AnimationClip, BlockingVolumesDocument, GeometryBucket, GltfError, PbrMaterialAsset,
    RgbColorJson, SceneImport, VolumeJson, VolumePhysicsJson, build_blocking_volumes_document,
    build_morph_to_target, create_box, create_capsule, create_cone, create_cylinder,
    create_icosphere, create_named_geometry, create_pbr_sphere, create_plane, create_subdivided_box, create_sprite_quad,
    create_terrain_grid, create_torus, create_torus_knot, create_text_3d, export_blocking_volumes_json,
    import_blocking_volumes_json, load_glb_bytes, load_obj_bytes, load_ply_bytes,
    parse_bvh_animation, terrain_entry_to_geometry,
};
use voodoo_graph::{EngineScriptHost, EventKind, ScriptVm};
use voodoo_net::{NetEmitMask, NetTransport, NetworkSession, ReplicationPacket};
use voodoo_physics::{BodyDesc, BodyShape, CollisionEvent, MotionType, PhysicsWorld, SoftBodyKind, SoftBodySettings};
use voodoo_render::{CullModeKind, VoodooRenderer};
use voodoo_rhi::RhiDevice;
use voodoo_runtime::softbody::SoftBodyRuntimeSystem;
use voodoo_runtime::projectiles::ProjectileRuntime;
use voodoo_runtime::{FractureDebrisSettings, FractureDebrisSystem, FractureRuntimeSystem};
use std::collections::{HashMap, HashSet};
#[cfg(target_os = "emscripten")]
use std::ffi::{c_char, CStr};

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct PackageConfig {
    android_ndk_path: String,
    android_sdk_path: String,
    /// User-controlled final segment; the stable publisher prefix stays in Gradle.
    android_runtime_package_suffix: String,
    jolt_physics_path: String,
    emsdk_path: String,
    desktop_icon_path: String,
    desktop_start_fullscreen: bool,
    android_gradle_project: String,
    android_keystore_path: String,
    android_key_alias: String,
}

impl Default for PackageConfig {
    fn default() -> Self {
        Self {
            android_ndk_path: std::env::var("ANDROID_NDK_HOME")
                .or_else(|_| std::env::var("ANDROID_NDK_ROOT"))
                .unwrap_or_default(),
            android_sdk_path: std::env::var("ANDROID_HOME")
                .or_else(|_| std::env::var("ANDROID_SDK_ROOT"))
                .unwrap_or_default(),
            android_runtime_package_suffix: "mygame".into(),
            jolt_physics_path: std::env::var("JOLT_PHYSICS_DIR").unwrap_or_default(),
            emsdk_path: std::env::var("EMSDK").unwrap_or_default(),
            desktop_icon_path: String::new(),
            desktop_start_fullscreen: false,
            android_gradle_project: package_workspace_root()
                .join("packages")
                .join("android")
                .to_string_lossy()
                .into_owned(),
            android_keystore_path: String::new(),
            android_key_alias: String::new(),
        }
    }
}

impl PackageConfig {
    fn load() -> Self {
        let path = package_workspace_root().join("voodoo.package.config.json");
        let mut config: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        if config.android_gradle_project.trim().is_empty() {
            config.android_gradle_project = package_workspace_root()
                .join("packages")
                .join("android")
                .to_string_lossy()
                .into_owned();
        }
        config
    }

    fn save(&self) -> Result<(), String> {
        let path = package_workspace_root().join("voodoo.package.config.json");
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Config serialization failed: {e}"))?;
        std::fs::write(&path, json)
            .map_err(|e| format!("Could not save {}: {e}", path.display()))
    }

    fn validate_ndk(&self) -> Result<PathBuf, String> {
        let path = PathBuf::from(self.android_ndk_path.trim());
        if !path.is_absolute() {
            return Err("Enter an absolute NDK path".into());
        }
        if !path.join("source.properties").is_file()
            || !path.join("toolchains/llvm/prebuilt").is_dir()
        {
            return Err("Not a valid Android NDK root (source.properties / LLVM toolchain missing)".into());
        }
        Ok(path)
    }

    fn validate_android_sdk(&self) -> Result<PathBuf, String> {
        let path = PathBuf::from(self.android_sdk_path.trim());
        if !path.is_absolute() {
            return Err("Enter an absolute Android SDK path".into());
        }
        if !path.join("platform-tools").is_dir()
            || !path.join("platforms").is_dir()
            || !path.join("build-tools").is_dir()
        {
            return Err("Not a valid Android SDK root (platform-tools, platforms and build-tools are required)".into());
        }
        Ok(path)
    }

    fn validate_android_runtime_application_id(&self) -> Result<String, String> {
        let suffix = self.android_runtime_package_suffix.trim();
        // The publisher prefix is fixed by Voodoo; accept exactly one safe package segment.
        let mut chars = suffix.chars();
        let valid_first = chars.next().is_some_and(|c| c.is_ascii_lowercase());
        if !valid_first || !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            return Err("Package suffix must start with a lowercase letter and contain only lowercase letters, digits or underscores (example: mygame).".into());
        }
        if suffix.len() > 40 {
            return Err("Package suffix must be 40 characters or fewer.".into());
        }
        Ok(format!("voodoo.editor.{suffix}"))
    }

    fn validate_desktop_icon(&self) -> Result<Option<PathBuf>, String> {
        if self.desktop_icon_path.trim().is_empty() {
            return Ok(None);
        }
        let path = PathBuf::from(self.desktop_icon_path.trim());
        if !path.is_absolute() || !path.is_file() {
            return Err("Choose an existing icon file using an absolute path".into());
        }
        let ext = path.extension().and_then(|value| value.to_str()).unwrap_or("").to_ascii_lowercase();
        if !["ico", "png", "icns"].contains(&ext.as_str()) {
            return Err("Icon must be .ico, .png or .icns".into());
        }
        Ok(Some(path))
    }

    fn validate_jolt(&self) -> Result<PathBuf, String> {
        let path = PathBuf::from(self.jolt_physics_path.trim());
        if !path.is_absolute() {
            return Err("Enter an absolute Jolt repository path".into());
        }
        if !path.join("Build/CMakeLists.txt").is_file()
            || !path.join("Jolt/Jolt.h").is_file()
        {
            return Err("Jolt root must contain Build/CMakeLists.txt and Jolt/Jolt.h".into());
        }
        Ok(path)
    }

    fn validate_emsdk(&self) -> Result<PathBuf, String> {
        let configured = self.emsdk_path.trim().trim_matches('"').trim_matches('\'');
        let path = PathBuf::from(configured);
        if !path.is_absolute() {
            return Err("Enter an absolute Emscripten SDK path".into());
        }

        // Accept either the SDK root (…/emsdk) or its Emscripten binary
        // directory (…/emsdk/upstream/emscripten).
        // Emscripten 6.x on Windows ships emcc.exe; older SDKs may
        // still expose emcc.bat or the Python launcher.
        let has_emcc = |dir: &Path| {
            ["emcc.exe", "emcc.bat", "emcc"]
                .iter()
                .any(|name| dir.join(name).is_file())
        };
        let (sdk_root, emscripten_bin) = if has_emcc(&path) {
            let root = path
                .parent()
                .and_then(Path::parent)
                .ok_or_else(|| format!("Could not determine the Emscripten SDK root from {}", path.display()))?;
            (root.to_path_buf(), path)
        } else {
            let bin = path.join("upstream").join("emscripten");
            if !has_emcc(&bin) {
                return Err(format!(
                    "Emscripten compiler not found. Checked {} and {} (enter the SDK root or upstream/emscripten folder)",
                    path.display(),
                    bin.display()
                ));
            }
            (path, bin)
        };

        if !emscripten_bin.is_dir() {
            return Err(format!("Emscripten compiler directory is missing: {}", emscripten_bin.display()));
        }
        Ok(sdk_root)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PackageTarget {
    Windows,
    Linux,
    MacOS,
    Android,
    AndroidRuntime,
    AndroidTv,
    Web,
    WebEditor,
    SteamDeck,
    RaspberryPi,
}

#[derive(Debug, Clone)]
struct AdbDevice {
    serial: String,
    state: String,
    model: Option<String>,
}

enum AdbTaskResult {
    Devices(Result<Vec<AdbDevice>, String>),
    Deploy(Result<String, String>),
}


fn android_adb_path(config: &PackageConfig) -> Result<PathBuf, String> {
    let sdk = config.validate_android_sdk()?;
    let executable = if cfg!(windows) { "adb.exe" } else { "adb" };
    let adb = sdk.join("platform-tools").join(executable);
    if !adb.is_file() {
        return Err(format!("Android platform-tools adb executable not found: {}", adb.display()));
    }
    Ok(adb)
}

fn scan_android_devices(config: &PackageConfig) -> Result<Vec<AdbDevice>, String> {
    let adb = android_adb_path(config)?;
    let output = Command::new(&adb)
        .arg("devices")
        .arg("-l")
        .output()
        .map_err(|error| format!("Could not start adb ({}): {error}", adb.display()))?;
    if !output.status.success() {
        return Err(format!(
            "adb devices failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let devices = stdout
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let serial = fields.next()?.to_owned();
            let state = fields.next()?.to_owned();
            if serial.is_empty() {
                return None;
            }
            let model = fields
                .filter_map(|field| field.strip_prefix("model:"))
                .next()
                .map(|value| value.replace('_', " "));
            Some(AdbDevice { serial, state, model })
        })
        .collect();
    Ok(devices)
}

fn android_apk_package_name(sdk: &Path, apk: &Path) -> Option<String> {
    let tools_dir = sdk.join("build-tools");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(tools_dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    versions.sort();
    versions.reverse();

    let aapt_name = if cfg!(windows) { "aapt.exe" } else { "aapt" };
    for version in versions {
        let aapt = version.join(aapt_name);
        if !aapt.is_file() {
            continue;
        }
        let output = Command::new(aapt).arg("dump").arg("badging").arg(apk).output().ok()?;
        if !output.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        if let Some(package) = text.lines().find_map(|line| {
            let rest = line.strip_prefix("package: name='")?;
            rest.split('\'').next()
        }) {
            return Some(package.to_owned());
        }
    }
    None
}

fn deploy_android_apk(
    config: &PackageConfig,
    output_dir: &str,
    apk_file_name: &str,
    serial: &str,
) -> Result<String, String> {
    let adb = android_adb_path(config)?;
    let output_path = PathBuf::from(output_dir.trim());
    let output_path = if output_path.is_absolute() {
        output_path
    } else {
        package_workspace_root().join(output_path)
    };
    let apk = output_path.join(apk_file_name);
    if !apk.is_file() {
        return Err(format!("Android debug APK is missing: {}", apk.display()));
    }

    let install = Command::new(&adb)
        .arg("-s")
        .arg(serial)
        .arg("install")
        .arg("-r")
        .arg(&apk)
        .output()
        .map_err(|error| format!("Could not start adb install: {error}"))?;
    if !install.status.success() {
        return Err(format!(
            "APK installation failed on {serial}: {}{}",
            String::from_utf8_lossy(&install.stdout).trim(),
            String::from_utf8_lossy(&install.stderr).trim()
        ));
    }

    let package_name = android_apk_package_name(
        &PathBuf::from(config.android_sdk_path.trim()),
        &apk,
    )
    .unwrap_or_else(|| {
        match apk_file_name {
            "voodoo-runtime-debug.apk" => "com.voodoo.rust.runtime".to_owned(),
            "voodoo-android-tv-debug.apk" => "com.voodoo.rust.androidtv".to_owned(),
            _ => "com.voodoo.rust.editor".to_owned(),
        }
    });
    let launch = Command::new(&adb)
        .arg("-s")
        .arg(serial)
        .args(["shell", "monkey", "-p", &package_name, "1"])
        .output()
        .map_err(|error| format!("APK installed, but app launch command failed: {error}"))?;
    if launch.status.success() {
        Ok(format!("Installed and launched {package_name} on {serial}."))
    } else {
        Ok(format!(
            "APK installed on {serial}, but automatic launch failed: {}",
            String::from_utf8_lossy(&launch.stderr).trim()
        ))
    }
}

fn package_command_available(cmd: &str) -> bool {
    Command::new(cmd)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

fn linux_package_toolchain_status() -> Result<(), String> {
    // A native Linux host already has the correct linker ABI for this target.
    if cfg!(target_os = "linux") {
        return Ok(());
    }

    const LINUX_LINKER: &str = "x86_64-linux-gnu-gcc";
    const LINUX_RUST_TARGET: &str = "x86_64-unknown-linux-gnu";

    if !package_command_available(LINUX_LINKER) {
        return Err(format!(
            "Missing Linux cross-linker: {LINUX_LINKER}. Install an x86_64 Linux GNU cross-toolchain and add its bin directory to PATH."
        ));
    }

    let linker_target = Command::new(LINUX_LINKER)
        .arg("-dumpmachine")
        .output()
        .map_err(|error| format!("Could not run {LINUX_LINKER}: {error}"))?;
    if !linker_target.status.success() {
        return Err(format!(
            "{LINUX_LINKER} could not report its target architecture. Check the cross-toolchain installation."
        ));
    }
    let linker_triple = String::from_utf8_lossy(&linker_target.stdout)
        .trim()
        .to_owned();
    if !linker_triple.starts_with("x86_64-linux-gnu") {
        return Err(format!(
            "Wrong Linux linker target: {LINUX_LINKER} reports '{linker_triple}', expected x86_64-linux-gnu."
        ));
    }

    let installed_targets = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()
        .map_err(|error| format!(
            "Could not run rustup to check the Rust target: {error}. Install rustup and run: rustup target add {LINUX_RUST_TARGET}"
        ))?;
    if !installed_targets.status.success() {
        return Err(format!(
            "rustup target check failed. Run: rustup target add {LINUX_RUST_TARGET}"
        ));
    }
    let targets = String::from_utf8_lossy(&installed_targets.stdout);
    if !targets.lines().any(|target| target.trim() == LINUX_RUST_TARGET) {
        return Err(format!(
            "Missing Rust target: {LINUX_RUST_TARGET}. Install it with: rustup target add {LINUX_RUST_TARGET}"
        ));
    }

    Ok(())
}

impl PackageTarget {
    fn is_supported_on_host(self) -> bool {
        match self {
            Self::Linux => linux_package_toolchain_status().is_ok(),
            Self::MacOS => cfg!(target_os = "macos"),
            _ => true,
        }
    }
}

#[derive(Debug, Clone)]
struct PackageBuildOptions {
    output_dir: String,
    web_project_json: Option<String>,
    windows_project_json: Option<String>,
    android_runtime_project_json: Option<String>,
    android_runtime_assets: Vec<(String, Vec<u8>)>,
    windows_app_name: String,
    use_jolt: bool,
    run_web_worker: bool,
    android_arm64: bool,
    android_armv7: bool,
    android_x86_64: bool,
    // 0 = both ARM ABIs, 1 = 32-bit only, 2 = 64-bit only.
    android_tv_abi_selection: u8,
    android_signing: bool,
    android_keystore_password: String,
}

pub fn desktop_start_fullscreen() -> bool {
    let packaged_setting = std::env::current_exe().ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("voodoo.desktop.config.json")))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .and_then(|value| value.get("desktop_start_fullscreen").and_then(serde_json::Value::as_bool));
    packaged_setting.unwrap_or_else(|| PackageConfig::load().desktop_start_fullscreen)
}

fn package_workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Remove one known generated directory without following symlinks.
fn clear_generated_directory(path: &Path, label: &str) -> Result<String, String> {
    if !path.exists() {
        return Ok(format!("{label} is already clear."));
    }
    let canonical_root = std::fs::canonicalize(package_workspace_root())
        .map_err(|error| format!("Could not resolve workspace: {error}"))?;
    let canonical_path = std::fs::canonicalize(path)
        .map_err(|error| format!("Could not resolve {}: {error}", path.display()))?;
    if !canonical_path.starts_with(&canonical_root) || canonical_path == canonical_root {
        return Err(format!("Refusing to clear an unsafe path: {}", path.display()));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Ok(exe) = std::fs::canonicalize(exe) {
            if exe.starts_with(&canonical_path) {
                return Err(format!("Cannot clear {label}: it contains the running Editor."));
            }
        }
    }
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?;
    if metadata.file_type().is_symlink() {
        std::fs::remove_file(path)
            .map_err(|error| format!("Could not remove {}: {error}", path.display()))?;
    } else if metadata.is_dir() {
        std::fs::remove_dir_all(path)
            .map_err(|error| format!("Could not clear {}: {error}", path.display()))?;
    } else {
        std::fs::remove_file(path)
            .map_err(|error| format!("Could not remove {}: {error}", path.display()))?;
    }
    Ok(format!("{label} cleared."))
}

fn clear_package_output(folder: &str, label: &str) -> Result<String, String> {
    clear_generated_directory(&package_workspace_root().join("packages").join(folder), label)
}

fn clear_target_subcache(folder: &str, label: &str) -> Result<String, String> {
    // The isolated target directories are deliberately allow-listed by callers.
    clear_generated_directory(&package_workspace_root().join("target").join(folder), label)
}

/// Clear generated target caches while protecting the running Editor's
/// build directory on every host OS. Keep target/release intact.
fn clear_target_cache() -> Result<String, String> {
    let target_root = package_workspace_root().join("target");
    if !target_root.exists() {
        return Ok("Target cache is already empty.".into());
    }
    let canonical_target = std::fs::canonicalize(&target_root)
        .map_err(|error| format!("Could not resolve target cache {}: {error}", target_root.display()))?;
    let running_exe = std::env::current_exe().ok()
        .and_then(|path| std::fs::canonicalize(path).ok());
    let running_target_entry = running_exe.as_ref()
        .filter(|exe| exe.starts_with(&canonical_target))
        .and_then(|exe| exe.strip_prefix(&canonical_target).ok())
        .and_then(|relative| relative.components().next())
        .map(|component| component.as_os_str().to_owned());
    let mut removed = Vec::new();
    let mut preserved = Vec::new();
    for entry in std::fs::read_dir(&target_root)
        .map_err(|error| format!("Could not read {}: {error}", target_root.display()))?
    {
        let entry = entry.map_err(|error| format!("Could not inspect target cache: {error}"))?;
        let path = entry.path();
        let name = entry.file_name();
        if name == "release" || running_target_entry.as_ref() == Some(&name) {
            preserved.push(name.to_string_lossy().into_owned());
            continue;
        }
        let file_type = entry.file_type()
            .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?;
        if file_type.is_dir() {
            std::fs::remove_dir_all(&path)
                .map_err(|error| format!("Could not clear {}: {error}", path.display()))?;
        } else if file_type.is_file() || file_type.is_symlink() {
            std::fs::remove_file(&path)
                .map_err(|error| format!("Could not clear {}: {error}", path.display()))?;
        }
        removed.push(name.to_string_lossy().into_owned());
    }
    Ok(if removed.is_empty() {
        format!("Target cache is already clear. Preserved: {}.", preserved.join(", "))
    } else {
        format!("Target cache cleared: {}. Preserved: {}.",
            removed.join(", "), if preserved.is_empty() { "nothing".to_owned() } else { preserved.join(", ") })
    })
}

fn windows_package_file_stem(name: &str) -> String {
    let normalized: String = name.trim().chars().map(|ch| {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '-' }
    }).collect();
    let normalized = normalized.trim_matches('-').trim_matches('_');
    if normalized.is_empty() { "voodoo-game".into() } else { normalized.to_owned() }
}

fn package_path_status(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("Choose an output folder".into());
    }
    let candidate = PathBuf::from(path.trim());
    let mut existing = candidate.as_path();
    while !existing.exists() {
        existing = existing.parent().ok_or_else(|| "Invalid output path".to_string())?;
    }
    if !existing.is_dir() {
        return Err("The output path parent is not a directory".into());
    }
    Ok(())
}

fn copy_package_directory(source: &Path, destination: &Path) -> Result<(), String> {
    std::fs::create_dir_all(destination)
        .map_err(|e| format!("Could not create {}: {e}", destination.display()))?;
    for entry in std::fs::read_dir(source)
        .map_err(|e| format!("Could not read {}: {e}", source.display()))?
    {
        let entry = entry.map_err(|e| e.to_string())?;
        let src = entry.path();
        let dst = destination.join(entry.file_name());
        if src.is_dir() {
            copy_package_directory(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)
                .map_err(|e| format!("Could not copy {}: {e}", src.display()))?;
        }
    }
    Ok(())
}

fn capture_emscripten_environment(emsdk_root: &Path) -> Result<Vec<(String, String)>, String> {
    #[cfg(windows)]
    let output = {
        let activation_script = emsdk_root.join("emsdk_env.bat");
        if !activation_script.is_file() {
            return Err(format!(
                "emsdk_env.bat was not found under configured SDK root: {}",
                emsdk_root.display()
            ));
        }
        use std::os::windows::process::CommandExt;

        // cmd.exe applies special quote stripping to /c. Passing this through
        // Command::arg() escapes nested quotes and can make CMD execute a
        // literal escaped path. Supply the complete /c command line verbatim.
        let command = format!(
            r#""call "{}" >nul && set""#,
            activation_script.display()
        );
        Command::new("cmd.exe")
            .args(["/d", "/c"])
            .raw_arg(command)
            .output()
            .map_err(|error| format!("Could not activate Emscripten SDK: {error}"))?
    };

    #[cfg(not(windows))]
    let output = {
        let activation_script = emsdk_root.join("emsdk_env.sh");
        if !activation_script.is_file() {
            return Err(format!(
                "emsdk_env.sh was not found under configured SDK root: {}",
                emsdk_root.display()
            ));
        }
        Command::new("bash")
            .args(["-c", "source \"$1\" >/dev/null && env", "voodoo-emsdk"])
            .arg(&activation_script)
            .output()
            .map_err(|error| format!("Could not activate Emscripten SDK: {error}"))?
    };

    if !output.status.success() {
        return Err(format!(
            "Emscripten environment activation failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut variables = Vec::new();
    for line in stdout.lines() {
        if let Some((key, value)) = line.split_once('=') {
            // CMD may emit pseudo variables such as '=C:'. They are not valid
            // process environment names and are not needed by the toolchain.
            if !key.is_empty() && !key.starts_with('=') {
                variables.push((key.to_owned(), value.to_owned()));
            }
        }
    }
    Ok(variables)
}

/// Native Windows builds must not inherit Emscripten compiler overrides from the
/// shell that launched the editor. Web/WebEditor builds deliberately keep their
/// target-specific Emscripten environment and do not call this helper.
fn isolate_native_msvc_environment(command: &mut Command) {
    const INHERITED_TOOLCHAIN_VARS: &[&str] = &[
        "CC", "CXX", "AR", "RANLIB",
        "CFLAGS", "CXXFLAGS", "CPPFLAGS", "ARFLAGS",
        "EMCC", "EMXX", "EMAR", "EMSDK",
        "EMCC_CFLAGS",
        "CC_x86_64-pc-windows-msvc", "CXX_x86_64-pc-windows-msvc",
        "AR_x86_64-pc-windows-msvc",
        "CC_x86_64_pc_windows_msvc", "CXX_x86_64_pc_windows_msvc",
        "AR_x86_64_pc_windows_msvc",
        "CFLAGS_x86_64-pc-windows-msvc", "CXXFLAGS_x86_64-pc-windows-msvc",
        "CFLAGS_x86_64_pc_windows_msvc", "CXXFLAGS_x86_64_pc_windows_msvc",
        "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER",
    ];
    for name in INHERITED_TOOLCHAIN_VARS {
        command.env_remove(name);
    }
}

fn run_package_command(command: &mut Command, label: &str) -> Result<(), String> {
    let output = command.output().map_err(|e| format!("{label}: could not start command: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("{label} failed ({}).\n{}\n{}", output.status, stdout, stderr))
    }
}

/// Recreate the default Android Gradle project when users clear generated
/// Android output or accidentally remove packages/android. The template bytes
/// are embedded in the Editor executable at compile time, so recovery does not
/// depend on the deleted directory still existing at runtime.
fn ensure_android_gradle_project(gradle_root: &Path) -> Result<(), String> {
    const TEMPLATE_FILES: &[(&str, &[u8])] = &[
        ("README.md", include_bytes!("../../../packages/android/README.md")),
        ("build.gradle.kts", include_bytes!("../../../packages/android/build.gradle.kts")),
        ("gradle.properties", include_bytes!("../../../packages/android/gradle.properties")),
        ("settings.gradle.kts", include_bytes!("../../../packages/android/settings.gradle.kts")),
        ("gradlew", include_bytes!("../../../packages/android/gradlew")),
        ("gradlew.bat", include_bytes!("../../../packages/android/gradlew.bat")),
        ("gradle/wrapper/gradle-wrapper.jar", include_bytes!("../../../packages/android/gradle/wrapper/gradle-wrapper.jar")),
        ("gradle/wrapper/gradle-wrapper.properties", include_bytes!("../../../packages/android/gradle/wrapper/gradle-wrapper.properties")),
        ("app/build.gradle.kts", include_bytes!("../../../packages/android/app/build.gradle.kts")),
        ("app/src/main/AndroidManifest.xml", include_bytes!("../../../packages/android/app/src/main/AndroidManifest.xml")),
        ("app/src/main/java/com/voodoo/rust/editor/MainActivity.java", include_bytes!("../../../packages/android/app/src/main/java/com/voodoo/rust/editor/MainActivity.java")),
        ("app/src/main/res/values/strings.xml", include_bytes!("../../../packages/android/app/src/main/res/values/strings.xml")),
        ("app/src/main/res/values/styles.xml", include_bytes!("../../../packages/android/app/src/main/res/values/styles.xml")),
    ];

    for (relative, contents) in TEMPLATE_FILES {
        let destination = gradle_root.join(*relative);
        if destination.is_file() {
            continue;
        }
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create Android project folder {}: {error}", parent.display()))?;
        }
        std::fs::write(&destination, *contents)
            .map_err(|error| format!("Could not restore Android project file {}: {error}", destination.display()))?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let wrapper = gradle_root.join("gradlew");
        if wrapper.is_file() {
            let mut permissions = std::fs::metadata(&wrapper)
                .map_err(|error| format!("Could not inspect {}: {error}", wrapper.display()))?
                .permissions();
            permissions.set_mode(0o755);
            std::fs::set_permissions(&wrapper, permissions)
                .map_err(|error| format!("Could not make {} executable: {error}", wrapper.display()))?;
        }
    }

    Ok(())
}

fn ensure_android_appcompat_theme(gradle_root: &Path) -> Result<(), String> {
    let app_dir = gradle_root.join("app");
    let styles_path = app_dir.join("src/main/res/values/styles.xml");
    let gradle_path = app_dir.join("build.gradle.kts");
    let manifest_path = app_dir.join("src/main/AndroidManifest.xml");

    let mut styles = std::fs::read_to_string(&styles_path)
        .map_err(|e| format!("Could not read Android theme resource {}: {e}", styles_path.display()))?;
    let style_start = styles
        .find("<style name=\"VoodooTheme\"")
        .ok_or_else(|| format!("Android theme VoodooTheme was not found in {}", styles_path.display()))?;
    let open_end = styles[style_start..]
        .find('>')
        .map(|offset| style_start + offset)
        .ok_or_else(|| format!("VoodooTheme opening tag is incomplete in {}", styles_path.display()))?;

    let open_tag = &styles[style_start..=open_end];
    if let Some(parent_attr) = open_tag.find("parent=\"") {
        let value_start = style_start + parent_attr + "parent=\"".len();
        let value_end = styles[value_start..]
            .find('"')
            .map(|offset| value_start + offset)
            .ok_or_else(|| format!("VoodooTheme parent attribute is incomplete in {}", styles_path.display()))?;
        if &styles[value_start..value_end] != "Theme.AppCompat.NoActionBar" {
            styles.replace_range(value_start..value_end, "Theme.AppCompat.NoActionBar");
            std::fs::write(&styles_path, &styles)
                .map_err(|e| format!("Could not update Android AppCompat theme {}: {e}", styles_path.display()))?;
        }
    } else {
        styles.insert_str(open_end, " parent=\"Theme.AppCompat.NoActionBar\"");
        std::fs::write(&styles_path, &styles)
            .map_err(|e| format!("Could not add Android AppCompat theme parent {}: {e}", styles_path.display()))?;
    }

    let mut gradle = std::fs::read_to_string(&gradle_path)
        .map_err(|e| format!("Could not read Android app Gradle file {}: {e}", gradle_path.display()))?;
    if !gradle.contains("appcompat") {
        let dependencies = "dependencies {";
        let insert_at = gradle
            .find(dependencies)
            .map(|offset| offset + dependencies.len())
            .ok_or_else(|| format!("Android AppCompat dependency is missing and no dependencies block exists in {}", gradle_path.display()))?;
        gradle.insert_str(
            insert_at,
            "\n    implementation(\"androidx.appcompat:appcompat:1.7.1\")",
        );
        std::fs::write(&gradle_path, &gradle)
            .map_err(|e| format!("Could not add AndroidX AppCompat dependency {}: {e}", gradle_path.display()))?;
    }

    let mut manifest = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("Could not read Android manifest {}: {e}", manifest_path.display()))?;

    // Enforce the theme on the launcher activity itself as well as the application.
    // A dependency manifest can contribute activity-level attributes during merging.
    let activity_name = "android:name=\"com.voodoo.rust.editor.MainActivity\"";
    let activity_start = manifest.find(activity_name)
        .ok_or_else(|| format!("MainActivity was not found in {}", manifest_path.display()))?;
    let activity_open_end = manifest[activity_start..]
        .find('>')
        .map(|offset| activity_start + offset)
        .ok_or_else(|| format!("MainActivity declaration is incomplete in {}", manifest_path.display()))?;
    let activity_open = &manifest[activity_start..=activity_open_end];
    if let Some(theme_attr) = activity_open.find("android:theme=\"") {
        let value_start = activity_start + theme_attr + "android:theme=\"".len();
        let value_end = manifest[value_start..]
            .find('"')
            .map(|offset| value_start + offset)
            .ok_or_else(|| format!("MainActivity theme attribute is incomplete in {}", manifest_path.display()))?;
        if &manifest[value_start..value_end] != "@style/VoodooTheme" {
            manifest.replace_range(value_start..value_end, "@style/VoodooTheme");
        }
    } else {
        manifest.insert_str(activity_open_end, " android:theme=\"@style/VoodooTheme\"");
    }

    if !manifest.contains("android.permission.CAMERA") {
        manifest = manifest.replacen(
            "<uses-permission android:name=\"android.permission.INTERNET\" />",
            "<uses-permission android:name=\"android.permission.INTERNET\" />\n    <uses-permission android:name=\"android.permission.CAMERA\" />",
            1,
        );
    }
    if !manifest.contains("android.hardware.camera") {
        manifest = manifest.replacen(
            "    <application",
            "    <uses-feature android:name=\"android.hardware.camera\" android:required=\"false\" />

    <application",
            1,
        );
    }

    std::fs::write(&manifest_path, &manifest)
        .map_err(|e| format!("Could not update Android manifest {}: {e}", manifest_path.display()))?;

    Ok(())
}

/// Configure the standalone Android Runtime launcher theme immediately before
/// Gradle packaging. This is intentionally separate from the Android Editor
/// theme setup: the Runtime launcher is a GameActivity/AppCompatActivity and
/// must receive an AppCompat theme on its own activity declaration.
fn ensure_android_runtime_appcompat_theme(gradle_root: &Path) -> Result<(), String> {
    let app_dir = gradle_root.join("app");
    let styles_path = app_dir.join("src/main/res/values/styles.xml");
    let manifest_path = app_dir.join("src/main/AndroidManifest.xml");
    let gradle_path = app_dir.join("build.gradle.kts");

    let styles_dir = styles_path
        .parent()
        .ok_or_else(|| "Android Runtime styles path has no parent directory".to_string())?;
    std::fs::create_dir_all(styles_dir)
        .map_err(|e| format!("Could not create Android Runtime theme resources: {e}"))?;
    let styles = r#"<?xml version="1.0" encoding="utf-8"?>
<resources>
    <style name="Theme.VoodooRuntime" parent="Theme.AppCompat.Light.NoActionBar" />
</resources>
"#;
    std::fs::write(&styles_path, styles)
        .map_err(|e| format!("Could not write Android Runtime AppCompat theme {}: {e}", styles_path.display()))?;

    let mut manifest = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("Could not read Android Runtime manifest {}: {e}", manifest_path.display()))?;
    manifest = manifest.replace(
        "@android:style/Theme.Material.NoActionBar",
        "@style/Theme.VoodooRuntime",
    );

    let activity_name = "android:name=\"com.voodoo.rust.runtime.MainActivity\"";
    let activity_start = manifest
        .find(activity_name)
        .ok_or_else(|| format!("Runtime MainActivity was not found in {}", manifest_path.display()))?;
    let activity_open_end = manifest[activity_start..]
        .find('>')
        .map(|offset| activity_start + offset)
        .ok_or_else(|| format!("Runtime MainActivity declaration is incomplete in {}", manifest_path.display()))?;
    let activity_open = &manifest[activity_start..=activity_open_end];
    if let Some(theme_attr) = activity_open.find("android:theme=\"") {
        let value_start = activity_start + theme_attr + "android:theme=\"".len();
        let value_end = manifest[value_start..]
            .find('"')
            .map(|offset| value_start + offset)
            .ok_or_else(|| "Runtime MainActivity theme attribute is incomplete".to_string())?;
        manifest.replace_range(value_start..value_end, "@style/Theme.VoodooRuntime");
    } else {
        manifest.insert_str(activity_open_end, " android:theme=\"@style/Theme.VoodooRuntime\"");
    }
    std::fs::write(&manifest_path, manifest)
        .map_err(|e| format!("Could not apply Android Runtime AppCompat theme {}: {e}", manifest_path.display()))?;

    let mut gradle = std::fs::read_to_string(&gradle_path)
        .map_err(|e| format!("Could not read Android Runtime Gradle file {}: {e}", gradle_path.display()))?;
    if !gradle.contains("androidx.appcompat:appcompat") {
        let dependencies = "dependencies {";
        let insert_at = gradle
            .find(dependencies)
            .map(|offset| offset + dependencies.len())
            .ok_or_else(|| format!("Android Runtime dependencies block is missing in {}", gradle_path.display()))?;
        gradle.insert_str(
            insert_at,
            "\n    implementation(\"androidx.appcompat:appcompat:1.7.1\")",
        );
        std::fs::write(&gradle_path, gradle)
            .map_err(|e| format!("Could not add Android Runtime AppCompat dependency {}: {e}", gradle_path.display()))?;
    }

    Ok(())
}

fn cmake_version_from_dir(path: &Path) -> (u32, u32, u32) {
    let version = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
    let mut parts = version.split('.').map(|part| {
        part.chars()
            .take_while(|character| character.is_ascii_digit())
            .collect::<String>()
            .parse::<u32>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn resolve_android_cmake_ninja(sdk_root: Option<&Path>) -> Result<(PathBuf, PathBuf), String> {
    let cmake_name = if cfg!(windows) { "cmake.exe" } else { "cmake" };
    let ninja_name = if cfg!(windows) { "ninja.exe" } else { "ninja" };

    if let Some(sdk) = sdk_root {
        let cmake_root = sdk.join("cmake");
        let mut installations = std::fs::read_dir(&cmake_root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir() && cmake_version_from_dir(path) >= (3, 20, 0))
            .collect::<Vec<_>>();
        // Compare numeric version components: lexical sorting incorrectly ranks
        // 3.10.2 above 3.22.1, which can select a CMake too old for Jolt.
        installations.sort_by_key(|path| cmake_version_from_dir(path));
        installations.reverse();
        for installation in installations {
            let bin = installation.join("bin");
            let cmake = bin.join(cmake_name);
            let ninja = bin.join(ninja_name);
            if cmake.is_file() && ninja.is_file() {
                return Ok((cmake, ninja));
            }
        }
    }

    if package_command_available("cmake") && package_command_available("ninja") {
        return Ok((PathBuf::from("cmake"), PathBuf::from("ninja")));
    }

    Err(
        "Android Jolt requires CMake 3.20+ and Ninja. Install a recent CMake from Android SDK Manager (SDK Tools → CMake) or add both cmake and ninja to PATH."
            .into(),
    )
}

fn apply_android_build_env(
    command: &mut Command,
    ndk_root: &Path,
    sdk_root: Option<&Path>,
) {
    command
        .env("ANDROID_NDK_HOME", ndk_root)
        .env("ANDROID_NDK_ROOT", ndk_root)
        .env("NDK_HOME", ndk_root);

    if let Some(sdk) = sdk_root {
        command
            .env("ANDROID_HOME", sdk)
            .env("ANDROID_SDK_ROOT", sdk);
    }
}

fn build_android_jolt(
    jolt_root: &Path,
    ndk_root: &Path,
    sdk_root: Option<&Path>,
    abi: &str,
) -> Result<PathBuf, String> {
    let (cmake, ninja) = resolve_android_cmake_ninja(sdk_root)?;
    // Keep Android Jolt artifacts separate from upstream's default Build/Android tree.
    // The same path is consumed by voodoo-physics/build.rs when Cargo links each ABI.
    let build_dir = jolt_root
        .join("Build")
        .join("Voodoo")
        .join("Android")
        .join(abi);
    let toolchain = ndk_root.join("build").join("cmake").join("android.toolchain.cmake");
    if !toolchain.is_file() {
        return Err(format!("Android NDK CMake toolchain is missing: {}", toolchain.display()));
    }

    let mut configure = Command::new(&cmake);
    apply_android_build_env(&mut configure, ndk_root, sdk_root);
    configure
        .current_dir(jolt_root)
        .arg("-S")
        .arg(jolt_root.join("Build"))
        .arg("-B")
        .arg(&build_dir)
        .arg("-G")
        .arg("Ninja");
    if ninja.is_absolute() {
        configure.arg(format!("-DCMAKE_MAKE_PROGRAM={}", ninja.display()));
    }
    configure
        .arg("-DCROSS_PLATFORM_DETERMINISTIC=ON")
        .arg(format!("-DCMAKE_TOOLCHAIN_FILE={}", toolchain.display()))
        .arg("-DANDROID_PLATFORM=android-26")
        .arg(format!("-DANDROID_ABI={abi}"))
        .arg("-DCMAKE_BUILD_TYPE=Release")
        // Voodoo does not use Jolt debug rendering. Keep the Jolt library ABI
        // aligned with the bridge, which intentionally does not define JPH_DEBUG_RENDERER.
        .arg("-DDEBUG_RENDERER_IN_DEBUG_AND_RELEASE=OFF")
        .arg("-DTARGET_HELLO_WORLD=OFF")
        .arg("-DTARGET_SAMPLES=OFF")
        .arg("-DTARGET_VIEWER=OFF");
    if let Err(error) = run_package_command(&mut configure, &format!("Jolt Android CMake configure ({abi})")) {
        return Err(format!(
            "{error}\nCheck that Android SDK CMake and Ninja are installed. Jolt build directory: {}",
            build_dir.display()
        ));
    }

    let mut build = Command::new(&cmake);
    apply_android_build_env(&mut build, ndk_root, sdk_root);
    build
        .current_dir(jolt_root)
        .arg("--build")
        .arg(&build_dir)
        .arg("--config")
        .arg("Release")
        .arg("--target")
        .arg("Jolt");
    run_package_command(&mut build, &format!("Jolt Android native build ({abi})"))?;

    let archive = build_dir.join("libJolt.a");
    if !archive.is_file() {
        return Err(format!(
            "Jolt build reported success but the expected Android archive is missing: {}",
            archive.display()
        ));
    }
    Ok(archive)
}

fn find_package_artifact(root: &Path, file_name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && path.file_name().and_then(|name| name.to_str()) == Some(file_name) {
            return Some(path);
        }
        if path.is_dir() {
            if let Some(found) = find_package_artifact(&path, file_name) {
                return Some(found);
            }
        }
    }
    None
}

fn find_newest_package_artifact(root: &Path, file_name: &str) -> Option<PathBuf> {
    fn visit(
        root: &Path,
        file_name: &str,
        newest: &mut Option<(std::time::SystemTime, PathBuf)>,
    ) {
        let Ok(entries) = std::fs::read_dir(root) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path.file_name().and_then(|name| name.to_str()) == Some(file_name)
            {
                if let Ok(modified) = entry.metadata().and_then(|metadata| metadata.modified()) {
                    let should_replace = newest
                        .as_ref()
                        .map(|(current, _)| modified > *current)
                        .unwrap_or(true);
                    if should_replace {
                        *newest = Some((modified, path));
                    }
                }
            } else if path.is_dir() {
                visit(&path, file_name, newest);
            }
        }
    }

    let mut newest = None;
    visit(root, file_name, &mut newest);
    newest.map(|(_, path)| path)
}

fn runtime_project_fingerprint(bytes: &[u8]) -> String {
    // Stable across Editor and Android Runtime processes; used only to verify package identity.
    let hash = bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}")
}

/// Ensure every selected Android ABI has its Rust standard library installed.
///
/// Rust targets are per-toolchain dependencies, so the Editor installs only the
/// missing targets for the toolchain active in this workspace before invoking Cargo.
fn ensure_android_rust_targets(workspace: &Path, android_abis: &[&str]) -> Result<(), String> {
    let mut installed = Command::new("rustup");
    installed.current_dir(workspace).args(["target", "list", "--installed"]);
    let output = installed.output().map_err(|error| {
        format!(
            "Could not run rustup to inspect Android Rust targets: {error}. Install Rust with rustup and ensure rustup is available on PATH."
        )
    })?;
    if !output.status.success() {
        return Err(format!(
            "Could not inspect installed Rust targets (rustup exited with {}).\\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let installed_targets = String::from_utf8_lossy(&output.stdout);
    for abi in android_abis {
        let rust_target = match *abi {
            "armeabi-v7a" => "armv7-linux-androideabi",
            "arm64-v8a" => "aarch64-linux-android",
            other => return Err(format!("Unsupported Android ABI selected for Rust target setup: {other}")),
        };
        if installed_targets.lines().any(|line| line.trim() == rust_target) {
            continue;
        }

        // First-time packaging may need to download the Rust standard library.
        // Keep this in the Editor build flow so users never need a manual terminal step.
        let mut install = Command::new("rustup");
        install.current_dir(workspace).args(["target", "add", rust_target]);
        run_package_command(&mut install, &format!("Install Rust Android target ({rust_target})"))?;
    }
    Ok(())
}

fn build_android_runtime_apk(
    target: PackageTarget,
    workspace: &Path,
    output_dir: &Path,
    options: &PackageBuildOptions,
    config: &PackageConfig,
) -> String {
    let is_android_tv = target == PackageTarget::AndroidTv;
    let platform_label = if is_android_tv { "Android TV Runtime" } else { "Android Runtime" };
    let Some(project_json) = options.android_runtime_project_json.as_deref() else {
        return format!("{platform_label} packaging requires an open project snapshot.");
    };
    let application_id = if is_android_tv {
        // TV has a stable, independent app identity; it must never overwrite the mobile Runtime.
        "com.voodoo.rust.androidtv".to_owned()
    } else {
        match config.validate_android_runtime_application_id() {
            Ok(value) => value,
            Err(error) => return format!("Android application ID validation failed: {error}"),
        }
    };
    let ndk = match config.validate_ndk() {
        Ok(path) => path,
        Err(error) => return format!("Android NDK validation failed: {error}"),
    };
    let sdk = match config.validate_android_sdk() {
        Ok(path) => path,
        Err(error) => return format!("Android SDK validation failed: {error}"),
    };
    let gradle_root = workspace.join("packages").join(if is_android_tv {
        "android-tv-runtime"
    } else {
        "android-runtime"
    });
    if !gradle_root.join("settings.gradle.kts").is_file()
        || !gradle_root.join("app").join("build.gradle.kts").is_file()
    {
        return format!("{platform_label} Gradle project is incomplete: {}", gradle_root.display());
    }
    // The TV project owns its theme and manifest. Keep the mobile recovery helper
    // scoped to the existing Android Runtime project so its working package is untouched.
    if !is_android_tv {
        if let Err(error) = ensure_android_runtime_appcompat_theme(&gradle_root) {
            return format!("Could not configure Android Runtime AppCompat theme: {error}");
        }
    }

    let staged_root = gradle_root.join("app/src/main/assets/voodoo-runtime");
    if staged_root.exists() {
        if let Err(error) = std::fs::remove_dir_all(&staged_root) {
            return format!("Could not clear previous Android Runtime content staging: {error}");
        }
    }
    let projects_dir = staged_root.join("projects");
    if let Err(error) = std::fs::create_dir_all(&projects_dir) {
        return format!("Could not create Android Runtime project staging directory: {error}");
    }
    let project_path = projects_dir.join("voodoo-runtime-project.json");
    if let Err(error) = std::fs::write(&project_path, project_json) {
        return format!("Could not stage the open project for Android Runtime: {error}");
    }
    let project_bytes = match std::fs::read(&project_path) {
        Ok(bytes) => bytes,
        Err(error) => return format!("Could not verify staged Android Runtime project: {error}"),
    };
    if project_bytes != project_json.as_bytes() {
        return "Android Runtime project staging verification failed: staged JSON differs from the open Editor snapshot.".into();
    }
    let project_value: serde_json::Value = match serde_json::from_slice(&project_bytes) {
        Ok(value) => value,
        Err(error) => return format!("Could not inspect staged Android Runtime project identity: {error}"),
    };
    let project_name = project_value.get("project_name").and_then(serde_json::Value::as_str).unwrap_or("<unnamed>");
    let entity_count = project_value.get("entities").and_then(serde_json::Value::as_array).map_or(0, Vec::len);
    let project_hash = runtime_project_fingerprint(&project_bytes);
    eprintln!(
        "[AndroidRuntimeBuild] source=open-editor-snapshot project='{}' entities={} bytes={} fnv1a64={} staged={}",
        project_name, entity_count, project_bytes.len(), project_hash, project_path.display()
    );
    let assets_root = staged_root.join("assets");
    if let Err(error) = std::fs::create_dir_all(&assets_root) {
        return format!("Could not create Android Runtime assets directory: {error}");
    }
    // Keep the directory present in APKs even when the project has no external assets.
    if let Err(error) = std::fs::write(assets_root.join(".voodoo-assets"), b"Voodoo Runtime assets") {
        return format!("Could not initialize Android Runtime assets directory: {error}");
    }
    for (relative, bytes) in &options.android_runtime_assets {
        let relative_path = Path::new(relative);
        if relative_path.as_os_str().is_empty()
            || relative_path.components().any(|component| !matches!(component, std::path::Component::Normal(_)))
        {
            return format!("Refusing unsafe Android Runtime asset path: {relative}");
        }
        let destination = assets_root.join(relative_path);
        if let Some(parent) = destination.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                return format!("Could not create Android Runtime asset directory: {error}");
            }
        }
        if let Err(error) = std::fs::write(&destination, bytes) {
            return format!("Could not stage Android Runtime asset '{}': {error}", relative_path.display());
        }
    }

    // A single TV APK may carry both ARM variants. Android chooses the
    // compatible jniLibs/<abi> directory when installing on each device.
    let android_abis: Vec<&str> = if is_android_tv {
        match options.android_tv_abi_selection {
            1 => vec!["armeabi-v7a"],
            2 => vec!["arm64-v8a"],
            _ => vec!["armeabi-v7a", "arm64-v8a"],
        }
    } else {
        vec!["arm64-v8a"]
    };
    if let Err(error) = ensure_android_rust_targets(workspace, &android_abis) {
        return format!("Android Rust target preparation failed: {error}");
    }
    let native_output = gradle_root.join("jniLibs");
    // Remove stale libraries for ABIs excluded by the current GUI selection;
    // otherwise Gradle would silently keep packaging them from an earlier build.
    for known_abi in ["armeabi-v7a", "arm64-v8a"] {
        if !android_abis.contains(&known_abi) {
            let stale_library = native_output.join(known_abi).join("libvoodoo_runtime.so");
            if stale_library.is_file() {
                if let Err(error) = std::fs::remove_file(&stale_library) {
                    return format!("Could not remove unselected Android TV ABI library {}: {error}", stale_library.display());
                }
            }
        }
    }
    let target_dir = workspace.join("target").join(if is_android_tv { "android-tv-runtime" } else { "android-runtime" });
    let jolt_root = if options.use_jolt {
        Some(match config.validate_jolt() {
            Ok(path) => path,
            Err(error) => return format!("Jolt path validation failed: {error}"),
        })
    } else { None };
    for android_abi in &android_abis {
        let abi_dir = native_output.join(android_abi);
        if let Err(error) = std::fs::create_dir_all(&abi_dir) {
            return format!("Could not create Android Runtime native library directory: {error}");
        }
        let runtime_library = abi_dir.join("libvoodoo_runtime.so");
        if runtime_library.exists() {
            if let Err(error) = std::fs::remove_file(&runtime_library) {
                return format!("Could not remove stale Android Runtime library: {error}");
            }
        }
        if let Some(jolt) = jolt_root.as_deref() {
            match build_android_jolt(jolt, &ndk, Some(&sdk), android_abi) {
                Ok(archive) => eprintln!("Android Jolt ready for {android_abi}: {}", archive.display()),
                Err(error) => return error,
            }
        }
        let mut cargo_ndk = Command::new("cargo");
        cargo_ndk.current_dir(workspace)
            .env("CARGO_TARGET_DIR", &target_dir)
            .env("ANDROID_NDK_HOME", &ndk)
            .env("ANDROID_NDK_ROOT", &ndk)
            .env("NDK_HOME", &ndk)
            .env("ANDROID_HOME", &sdk)
            .env("ANDROID_SDK_ROOT", &sdk)
            .args(["ndk", "-t", android_abi, "-o"])
            .arg(&native_output)
            .args(["build", "-p", "voodoo-runtime", "--lib", "--release"]);
        if let Some(jolt) = jolt_root.as_deref() { cargo_ndk.env("JOLT_PHYSICS_DIR", jolt); }
        let runtime_features = if options.use_jolt { "android-standalone,voodoo-physics/jolt-cpp" } else { "android-standalone" };
        cargo_ndk.args(["--features", runtime_features]);
        if let Err(error) = run_package_command(&mut cargo_ndk, &format!("Android Runtime native library build ({android_abi})")) { return error; }
        if !runtime_library.is_file() {
            return format!("Cargo completed, but Android Runtime library was not found: {}", runtime_library.display());
        }
    }

    let wrapper = if cfg!(windows) { "gradlew.bat" } else { "gradlew" };
    // Reuse the Editor Android project's checked-in Gradle wrapper when the
    // standalone Runtime project does not carry its own wrapper distribution.
    let wrapper_path = if gradle_root.join(wrapper).is_file() {
        gradle_root.join(wrapper)
    } else {
        workspace.join("packages").join("android").join(wrapper)
    };
    let mut gradle = if wrapper_path.is_file() {
        if cfg!(windows) {
            let mut command = Command::new("cmd");
            command.arg("/C").arg(&wrapper_path).arg("-p").arg(&gradle_root).arg(":app:assembleDebug");
            command
        } else {
            let mut command = Command::new(&wrapper_path);
            command.arg("-p").arg(&gradle_root).arg(":app:assembleDebug");
            command
        }
    } else if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "gradle", ":app:assembleDebug"]);
        command
    } else {
        let mut command = Command::new("gradle");
        command.arg(":app:assembleDebug");
        command
    };
    gradle.arg(format!("-PVOODOO_APPLICATION_ID={application_id}"));
    gradle.current_dir(&gradle_root)
        .env("ANDROID_HOME", &sdk)
        .env("ANDROID_SDK_ROOT", &sdk)
        .env("ANDROID_NDK_HOME", &ndk)
        .env("ANDROID_NDK_ROOT", &ndk);
    if let Err(error) = run_package_command(&mut gradle, "Android Runtime Gradle assembleDebug") {
        return error;
    }
    let apk = gradle_root.join("app/build/outputs/apk/debug/app-debug.apk");
    if !apk.is_file() {
        return format!("Gradle completed, but Android Runtime APK was not found: {}", apk.display());
    }
    let apk_name = if is_android_tv {
        "voodoo-android-tv-debug.apk"
    } else {
        "voodoo-runtime-debug.apk"
    };
    let destination = output_dir.join(apk_name);
    if let Err(error) = std::fs::copy(&apk, &destination) {
        return format!("Could not copy {platform_label} APK to {}: {error}", destination.display());
    }
    format!("{platform_label} APK ready: {}\nNative ABIs: {}. Project '{}' ({} entities, FNV-1a {}) and {} assets packaged. Package id: {application_id}.", destination.display(), android_abis.join(", "), project_name, entity_count, project_hash, options.android_runtime_assets.len())
}

fn run_platform_package_build(
    target: PackageTarget,
    options: PackageBuildOptions,
    config: PackageConfig,
) -> String {
    let workspace = package_workspace_root();
    let output_dir = {
        let p = PathBuf::from(options.output_dir.trim());
        if p.is_absolute() { p } else { workspace.join(p) }
    };
    if let Err(e) = package_path_status(&output_dir.to_string_lossy()) {
        return format!("Invalid output folder: {e}");
    }
    if let Err(e) = std::fs::create_dir_all(&output_dir) {
        return format!("Could not create output folder: {e}");
    }
    if matches!(target, PackageTarget::AndroidRuntime | PackageTarget::AndroidTv) {
        return build_android_runtime_apk(target, &workspace, &output_dir, &options, &config);
    }
    if matches!(
        target,
        PackageTarget::Windows
            | PackageTarget::Linux
            | PackageTarget::MacOS
            | PackageTarget::SteamDeck
            | PackageTarget::RaspberryPi
    ) {
        let desktop_settings = serde_json::json!({
            "desktop_start_fullscreen": config.desktop_start_fullscreen
        });
        if let Ok(json) = serde_json::to_string_pretty(&desktop_settings) {
            if let Err(e) = std::fs::write(output_dir.join("voodoo.desktop.config.json"), json) {
                return format!("Could not write desktop startup settings: {e}");
            }
        }
        match config.validate_desktop_icon() {
            Ok(Some(icon_path)) => {
                let extension = icon_path.extension().and_then(|value| value.to_str()).unwrap_or("ico").to_ascii_lowercase();
                if let Err(e) = std::fs::copy(&icon_path, output_dir.join(format!("desktop-icon.{extension}"))) {
                    return format!("Could not stage desktop icon {}: {e}", icon_path.display());
                }
            }
            Ok(None) => {}
            Err(e) => return format!("Desktop icon validation failed: {e}"),
        }
    }
    // Keep packaging artifacts separate from the running editor executable.
    // Windows packaging must not ask Cargo to replace target/release/voodoo-editor-app.exe,
    // because that executable may be the editor process currently running this build.
    // Web Runtime and WebEditor also keep their own isolated caches.
    let target_dir = match target {
        PackageTarget::Windows => workspace.join("target").join("windows-package"),
        PackageTarget::Web => workspace.join("target").join("web-runtime"),
        PackageTarget::WebEditor => workspace.join("target").join("web-editor"),
        _ => workspace.join("target"),
    };
    // The standalone runtime must receive the exact project currently open in the editor.
    // Emscripten embeds this file in its virtual filesystem through config-web-runtime.toml.
    if target == PackageTarget::Web {
        let Some(project_json) = options.web_project_json.as_deref() else {
            return "Web Runtime packaging requires an open project snapshot.".into();
        };
        let project_dir = workspace.join("projects");
        if let Err(error) = std::fs::create_dir_all(&project_dir) {
            return format!("Could not create runtime project staging directory: {error}");
        }
        let staged_project = project_dir.join("voodoo-runtime-project.json");
        if let Err(error) = std::fs::write(&staged_project, project_json) {
            return format!("Could not stage the open project for Web Runtime: {error}");
        }
    }
    if target == PackageTarget::Windows {
        let Some(json)=options.windows_project_json.as_deref() else{return "Windows Runtime packaging requires an open project snapshot.".into()};
        let dir=output_dir.join("projects");if let Err(e)=std::fs::create_dir_all(&dir){return format!("Could not create Windows Runtime project directory: {e}")}
        if let Err(e)=std::fs::write(dir.join("voodoo-runtime-project.json"),json){return format!("Could not stage Windows Runtime project: {e}")}
    }

    let mut command = Command::new("cargo");
    command.current_dir(&workspace);
    command.env("CARGO_TARGET_DIR", &target_dir);

    if options.use_jolt {
        let jolt = match config.validate_jolt() {
            Ok(path) => path,
            Err(e) => return format!("Jolt path validation failed: {e}"),
        };
        command.env("JOLT_PHYSICS_DIR", jolt);
    }

    match target {
        PackageTarget::Windows => {
            if cfg!(windows) {
                isolate_native_msvc_environment(&mut command);
            }
            if !cfg!(windows) {
                return "Windows packaging currently requires running the editor on Windows (native MSVC build).".into();
            }
            command.args(["build", "-p", "voodoo-runtime", "--bin", "voodoo-runtime", "--release"]);
            if options.use_jolt {
                command.args(["--features", "voodoo-physics/jolt-cpp"]);
            }
            if let Err(e) = run_package_command(&mut command, "Windows release build") {
                return e;
            }
            let exe = target_dir.join("release").join("voodoo-runtime.exe");
            if !exe.is_file() {
                return format!("Build succeeded, but executable was not found: {}", exe.display());
            }
            let app_name = if options.windows_app_name.trim().is_empty() {
                "Voodoo Rust Runtime"
            } else {
                options.windows_app_name.trim()
            };
            let app_stem = windows_package_file_stem(app_name);
            let destination = output_dir.join(format!("{app_stem}.exe"));
            if let Err(e) = std::fs::copy(&exe, &destination) {
                return format!("Could not copy executable: {e}");
            }
            let runtime_settings = serde_json::json!({ "app_name": app_name });
            if let Err(e) = std::fs::write(output_dir.join("voodoo.runtime.json"), runtime_settings.to_string()) {
                return format!("Could not write runtime application settings: {e}");
            }
            #[cfg(windows)]
            {
                let shortcut = output_dir.join(format!("{app_stem}.lnk"));
                let icon = config.validate_desktop_icon().ok().flatten()
                    .filter(|path| path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.eq_ignore_ascii_case("ico")).unwrap_or(false))
                    .map(|_| output_dir.join("desktop-icon.ico"))
                    .unwrap_or_else(|| destination.clone());
                let quote = |path: &Path| format!("'{}'", path.to_string_lossy().replace("'", "''"));
                let script = format!(
                    "$s=(New-Object -ComObject WScript.Shell).CreateShortcut({});$s.TargetPath={};$s.WorkingDirectory={};$s.IconLocation={};$s.Save()",
                    quote(&shortcut), quote(&destination), quote(&output_dir), quote(&icon)
                );
                if let Ok(status) = Command::new("powershell").args(["-NoProfile", "-Command", &script]).status() {
                    if !status.success() { log::warn!("Could not create Windows desktop shortcut (exit {status})"); }
                }
            }
            let assets = workspace.join("assets");
            if assets.is_dir() {
                if let Err(e) = copy_package_directory(&assets, &output_dir.join("assets")) {
                    return e;
                }
            }
            format!("Windows build completed: {}", destination.display())
        }
        PackageTarget::AndroidRuntime | PackageTarget::AndroidTv => unreachable!("Standalone Android Runtime packaging is handled before the shared package builder"),
        PackageTarget::Android => {
            let ndk = match config.validate_ndk() {
                Ok(path) => path,
                Err(e) => return format!("Android NDK validation failed: {e}"),
            };
            if !options.android_arm64 && !options.android_armv7 {
                return "Select at least one Android ABI".into();
            }
            let sdk = if !config.android_sdk_path.trim().is_empty() {
                match config.validate_android_sdk() {
                    Ok(path) => Some(path),
                    Err(error) => return format!("Android SDK validation failed: {error}"),
                }
            } else {
                None
            };
            if options.use_jolt {
                let jolt_root = match config.validate_jolt() {
                    Ok(path) => path,
                    Err(error) => return format!("Jolt path validation failed: {error}"),
                };
                let mut required_abis = Vec::new();
                if options.android_arm64 {
                    required_abis.push("arm64-v8a");
                }
                if options.android_armv7 {
                    required_abis.push("armeabi-v7a");
                }
                for abi in required_abis {
                    match build_android_jolt(&jolt_root, &ndk, sdk.as_deref(), abi) {
                        Ok(archive) => {
                            eprintln!("Android Jolt ready for {abi}: {}", archive.display());
                        }
                        Err(error) => return error,
                    }
                }
            }
            command.env("ANDROID_NDK_HOME", &ndk);
            command.env("ANDROID_NDK_ROOT", &ndk);
            command.env("NDK_HOME", &ndk);
            let mut ndk_command = Command::new("cargo");
            ndk_command.arg("ndk");
            ndk_command.current_dir(&workspace);
            ndk_command.env("CARGO_TARGET_DIR", &target_dir);
            if let Some(sdk) = sdk.as_deref() {
                ndk_command.env("ANDROID_HOME", sdk);
                ndk_command.env("ANDROID_SDK_ROOT", sdk);
            }
            ndk_command.env("ANDROID_NDK_HOME", &ndk);
            ndk_command.env("ANDROID_NDK_ROOT", &ndk);
            ndk_command.env("NDK_HOME", &ndk);
            if options.use_jolt {
                let jolt = match config.validate_jolt() {
                    Ok(path) => path,
                    Err(e) => return format!("Jolt path validation failed: {e}"),
                };
                ndk_command.env("JOLT_PHYSICS_DIR", jolt);
            }
            let mut args: Vec<String> = Vec::new();
            if options.android_arm64 {
                args.extend(["-t".into(), "arm64-v8a".into()]);
            }
            if options.android_armv7 {
                args.extend(["-t".into(), "armeabi-v7a".into()]);
            }
            args.extend([
                "-o".into(),
                output_dir.join("jniLibs").to_string_lossy().into_owned(),
                "build".into(),
                "-p".into(),
                "voodoo-editor".into(),
                "--lib".into(),
                "--release".into(),
            ]);
            if options.use_jolt {
                args.extend(["--features".into(), "voodoo-physics/jolt-cpp".into()]);
            }
            ndk_command.args(args);
            if let Err(e) = run_package_command(&mut ndk_command, "Android native library build (cargo-ndk)") {
                return e;
            }

            let gradle_root = PathBuf::from(config.android_gradle_project.trim());
            if !gradle_root.is_absolute() {
                return "Android Gradle project path must be absolute.".into();
            }
            let default_gradle_root = workspace.join("packages").join("android");
            if gradle_root == default_gradle_root {
                if let Err(error) = ensure_android_gradle_project(&gradle_root) {
                    return format!("Android Gradle project recovery failed: {error}");
                }
            }
            if !gradle_root.join("app").is_dir() {
                return format!(
                    "Android Gradle project is incomplete: {}. The default packages/android project can be restored from the Editor template; custom Gradle paths must be restored manually.",
                    gradle_root.display()
                );
            }
            if let Err(error) = ensure_android_appcompat_theme(&gradle_root) {
                return format!("Android AppCompat theme setup failed: {error}");
            }
            eprintln!(
                "Android AppCompat theme verified in {}",
                gradle_root.join("app/src/main/res/values/styles.xml").display()
            );
            if options.android_signing
                && (config.android_keystore_path.trim().is_empty()
                    || !Path::new(config.android_keystore_path.trim()).is_file()
                    || config.android_key_alias.trim().is_empty()
                    || options.android_keystore_password.is_empty())
            {
                return "Signing requires an existing keystore file, key alias, and keystore password.".into();
            }
            let native_libs_output = output_dir.join("jniLibs");
            let gradle_native_libs = gradle_root.join("jniLibs");
            let same_native_libs_dir = native_libs_output == gradle_native_libs
                || matches!(
                    (native_libs_output.canonicalize(), gradle_native_libs.canonicalize()),
                    (Ok(source), Ok(destination)) if source == destination
                );
            if !same_native_libs_dir {
                if let Err(e) = copy_package_directory(&native_libs_output, &gradle_native_libs) {
                    return e;
                }
            }

            let gradle = if cfg!(windows) { "gradlew.bat" } else { "gradlew" };
            let gradle_task = if options.android_signing {
                "bundleRelease"
            } else {
                "assembleDebug"
            };
            let mut gradle_cmd = if cfg!(windows) {
                let mut c = Command::new("cmd");
                c.args(["/C", gradle, gradle_task]);
                c
            } else {
                let mut c = Command::new("./gradlew");
                c.arg(gradle_task);
                c
            };
            gradle_cmd.current_dir(&gradle_root);
            if !config.android_sdk_path.trim().is_empty() {
                let sdk = match config.validate_android_sdk() {
                    Ok(path) => path,
                    Err(e) => return format!("Android SDK validation failed: {e}"),
                };
                gradle_cmd.env("ANDROID_HOME", &sdk);
                gradle_cmd.env("ANDROID_SDK_ROOT", &sdk);
            }
            let gradle_stage = if options.android_signing {
                "Android Gradle bundleRelease"
            } else {
                "Android Gradle assembleDebug"
            };
            if let Err(e) = run_package_command(&mut gradle_cmd, gradle_stage) {
                return e;
            }

            if !options.android_signing {
                let debug_apk = gradle_root.join("app/build/outputs/apk/debug/app-debug.apk");
                if !debug_apk.is_file() {
                    return format!("Gradle completed, but debug APK was not found at {}", debug_apk.display());
                }
                let packaged_apk = output_dir.join("voodoo-debug.apk");
                if debug_apk != packaged_apk {
                    if let Err(error) = std::fs::copy(&debug_apk, &packaged_apk) {
                        return format!("Could not copy debug APK to {}: {error}", packaged_apk.display());
                    }
                }
                return format!("Android debug APK ready: {}", packaged_apk.display());
            }
            let unsigned_aab = gradle_root.join("app/build/outputs/bundle/release/app-release.aab");
            if !unsigned_aab.is_file() {
                return format!("Gradle completed, but AAB was not found at {}", unsigned_aab.display());
            }
            let signed_aab = output_dir.join("voodoo-release.aab");
            let mut signer = Command::new("jarsigner");
            signer
                .arg("-keystore")
                .arg(config.android_keystore_path.trim())
                .arg("-storepass:env")
                .arg("VOODOO_KEYSTORE_PASSWORD")
                .arg("-keypass:env")
                .arg("VOODOO_KEYSTORE_PASSWORD")
                .arg("-signedjar")
                .arg(&signed_aab)
                .arg(&unsigned_aab)
                .arg(config.android_key_alias.trim())
                .env("VOODOO_KEYSTORE_PASSWORD", &options.android_keystore_password);
            if let Err(e) = run_package_command(&mut signer, "Google Play AAB signing") {
                return e;
            }
            let mut verify = Command::new("jarsigner");
            verify.arg("-verify").arg(&signed_aab);
            if let Err(e) = run_package_command(&mut verify, "AAB signature verification") {
                return e;
            }
            format!("Signed Android App Bundle ready for Play Console: {}", signed_aab.display())
        }
        PackageTarget::Web | PackageTarget::WebEditor => {
            let emsdk = match config.validate_emsdk() {
                Ok(path) => path,
                Err(e) => return format!("Emscripten SDK validation failed: {e}"),
            };
            let emscripten_environment = match capture_emscripten_environment(&emsdk) {
                Ok(environment) => environment,
                Err(error) => return format!("Emscripten environment setup failed: {error}"),
            };
            // Import every variable exported by emsdk_env so build scripts such
            // as meshopt see the same SDK environment as an activated terminal.
            for (key, value) in &emscripten_environment {
                command.env(key, value);
            }
            command.env("EMSDK", &emsdk);
            let emscripten_bin = emsdk.join("upstream/emscripten");
            // Emscripten 6.0+ ships native .exe launchers on Windows instead
            // of the older .bat wrappers. Support both SDK layouts.
            let find_compiler = |name: &str| {
                let candidates: &[&str] = if cfg!(windows) {
                    &[".exe", ".bat", ""]
                } else {
                    &[""]
                };
                candidates
                    .iter()
                    .map(|suffix| emscripten_bin.join(format!("{name}{suffix}")))
                    .find(|path| path.is_file())
            };
            let Some(emcc) = find_compiler("emcc") else {
                return format!(
                    "Emscripten C compiler not found in {} (checked emcc.exe, emcc.bat and emcc)",
                    emscripten_bin.display()
                );
            };
            let Some(emxx) = find_compiler("em++") else {
                return format!(
                    "Emscripten C++ compiler not found in {} (checked em++.exe, em++.bat and em++)",
                    emscripten_bin.display()
                );
            };
            let emar = find_compiler("emar").or_else(|| {
                let llvm_ar = emsdk.join("upstream").join("bin").join(if cfg!(windows) {
                    "llvm-ar.exe"
                } else {
                    "llvm-ar"
                });
                llvm_ar.is_file().then_some(llvm_ar)
            });
            let Some(emar) = emar else {
                return format!(
                    "Emscripten archiver not found. Checked emar.exe/emar.bat/emar in {} and llvm-ar in {}",
                    emscripten_bin.display(),
                    emsdk.join("upstream").join("bin").display()
                );
            };
            // Prefer the native Emscripten 6.x .exe launchers. Explicit EMCC
            // variables are also required by build scripts that bypass cc-rs.
            command.env("EMCC", &emcc);
            command.env("EMXX", &emxx);
            command.env("EMAR", &emar);
            command.env("CC", &emcc);
            command.env("CXX", &emxx);
            command.env("AR", &emar);
            for target in ["wasm32-unknown-emscripten", "wasm32_unknown_emscripten"] {
                command.env(format!("CC_{target}"), &emcc);
                command.env(format!("CXX_{target}"), &emxx);
                command.env(format!("AR_{target}"), &emar);
            }
            command.env("CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER", &emxx);
            let activated_path = emscripten_environment
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case("PATH"))
                .map(|(_, value)| value.clone())
                .or_else(|| std::env::var("PATH").ok())
                .unwrap_or_default();
            let mut paths = vec![emscripten_bin, emsdk.join("upstream").join("bin")];
            if let Some(node_bin) = std::fs::read_dir(emsdk.join("node"))
                .ok()
                .and_then(|entries| entries.filter_map(Result::ok).map(|entry| entry.path())
                    .map(|version| version.join("bin")).find(|bin| bin.is_dir()))
            {
                paths.push(node_bin);
            }
            paths.extend(std::env::split_paths(std::ffi::OsStr::new(&activated_path)));
            if let Ok(joined) = std::env::join_paths(paths) {
                command.env("PATH", joined);
            }
            let (package_name, binary_name, config_path, build_label, artifacts) =
                if target == PackageTarget::Web {
                    (
                        "voodoo-runtime",
                        "voodoo-runtime-web",
                        ".cargo/config-web-runtime.toml",
                        "Standalone Web Runtime WebAssembly release build",
                        [
                            ("voodoo-runtime-web.js", "voodoo-runtime-web.js"),
                            ("voodoo_runtime_web.wasm", "voodoo_runtime_web.wasm"),
                            ("voodoo_runtime_web.data", "voodoo_runtime_web.data"),
                        ],
                    )
                } else {
                    (
                        "voodoo-editor",
                        "voodoo-editor-app",
                        ".cargo/config-web-editor.toml",
                        "WebEditor WebAssembly release build",
                        [
                            ("voodoo-editor-app.js", "voodoo-editor-app.js"),
                            ("voodoo_editor_app.wasm", "voodoo_editor_app.wasm"),
                            ("voodoo_editor_app.data", "voodoo_editor_app.data"),
                        ],
                    )
                };

            // The per-target config is essential: it supplies the matching
            // Emscripten shell and links the emdawnwebgpu port. Without it,
            // emdawn_bridge.cpp compiles but its wgpu* symbols remain unresolved.
            command.args([
                "build",
                "-p",
                package_name,
                "--bin",
                binary_name,
                "--target",
                "wasm32-unknown-emscripten",
                "--profile",
                "wasm-release",
                "--config",
                config_path,
            ]);
            // The Web Runtime binary is gated by the web-runtime Cargo feature.
            // Keep this feature enabled for every standalone Web build, and add
            // the Jolt bridge only when the Editor's Web Runtime Jolt option is set.
            if target == PackageTarget::Web {
                if options.run_web_worker && !options.use_jolt {
                    return "Run in WebWorker requires Compile Web Runtime with Jolt Physics.".into();
                }
                let features = if options.run_web_worker {
                    "web-runtime,web-physics-worker"
                } else if options.use_jolt {
                    "web-runtime,voodoo-physics/jolt-cpp"
                } else {
                    "web-runtime"
                };
                command.args(["--features", features]);
            }

            // The editor's package workflow builds Web Runtime directly rather
            // than invoking web/build-runtime.ps1, so propagate the same opt-in
            // Jolt feature and its configured source path here.
            if target == PackageTarget::Web && options.use_jolt {
                let jolt_root = match config.validate_jolt() {
                    Ok(path) => path,
                    Err(error) => return format!("Web Jolt configuration invalid: {error}"),
                };
                command.env("JOLT_PHYSICS_DIR", &jolt_root);

                // Build the Jolt WebAssembly archive from the paths already
                // configured in the Editor. The helper initializes EMSDK itself;
                // users do not need to activate an Emscripten shell manually.
                let helper = workspace.join("web").join("build-jolt-wasm.ps1");
                if !helper.is_file() {
                    return format!("Jolt WebAssembly build helper is missing: {}", helper.display());
                }
                let mut jolt_build = Command::new(if cfg!(windows) { "powershell.exe" } else { "pwsh" });
                jolt_build
                    .current_dir(&workspace)
                    .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                    .arg(&helper)
                    .arg("-EmsdkPath")
                    .arg(&emsdk)
                    .arg("-JoltPath")
                    .arg(&jolt_root);
                if let Err(error) = run_package_command(&mut jolt_build, "Jolt WebAssembly build") {
                    return error;
                }

                let jolt_build_dir = jolt_root.join("Build").join("WASM_Distribution");
                let Some(jolt_archive) = find_package_artifact(&jolt_build_dir, "libJolt.a") else {
                    return format!(
                        "Jolt build completed but libJolt.a was not found under {}",
                        jolt_build_dir.display()
                    );
                };
                let Some(jolt_library_dir) = jolt_archive.parent() else {
                    return format!("Jolt archive has no parent directory: {}", jolt_archive.display());
                };
                command.env("JOLT_WASM_LIBRARY_DIR", jolt_library_dir);
                if options.run_web_worker {
                    let worker_helper = workspace.join("web").join("build-physics-worker.ps1");
                    if !worker_helper.is_file() {
                        return format!("Physics worker build helper is missing: {}", worker_helper.display());
                    }
                    let mut worker_build = Command::new(if cfg!(windows) { "powershell.exe" } else { "pwsh" });
                    worker_build.current_dir(&workspace)
                        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                        .arg(&worker_helper)
                        .arg("-EmsdkPath").arg(&emsdk)
                        .arg("-JoltPath").arg(&jolt_root)
                        .arg("-JoltLibraryDir").arg(jolt_library_dir);
                    if let Err(error) = run_package_command(&mut worker_build, "Jolt physics worker build") {
                        return error;
                    }
                }
            }
            if let Err(e) = run_package_command(&mut command, build_label) {
                return e;
            }
            // Resolve the complete artifact set before touching the previous package.
            // Cargo/Emscripten can leave multiple build-script output directories behind;
            // always select the newest generated copy instead of the first directory entry.
            let mut resolved_artifacts = Vec::with_capacity(artifacts.len());
            for (source_name, output_name) in artifacts {
                let Some(src) = find_newest_package_artifact(&target_dir, source_name) else {
                    return format!(
                        "Build completed, but required Web artifact '{}' was not found under {}",
                        source_name,
                        target_dir.display()
                    );
                };
                resolved_artifacts.push((src, output_name));
            }

            // Remove old package files only after every new source has been found. This
            // prevents a failed/incomplete build from silently leaving a mixed JS/WASM/DATA set.
            for (_, output_name) in &resolved_artifacts {
                let destination = output_dir.join(output_name);
                if destination.exists() {
                    if let Err(e) = std::fs::remove_file(&destination) {
                        return format!(
                            "Could not remove stale Web artifact {}: {e}",
                            destination.display()
                        );
                    }
                }
            }
            for (src, output_name) in resolved_artifacts {
                let destination = output_dir.join(output_name);
                if let Err(e) = std::fs::copy(&src, &destination) {
                    return format!(
                        "Could not copy fresh Web artifact {} to {}: {e}",
                        src.display(),
                        destination.display()
                    );
                }
            }

            let (shell_name, js_name) = if target == PackageTarget::Web {
                ("shell-runtime.html", "voodoo-runtime-web.js")
            } else {
                ("shell-editor.html", "voodoo-editor-app.js")
            };
            let shell_path = workspace.join("web").join(shell_name);
            let shell = match std::fs::read_to_string(&shell_path) {
                Ok(shell) => shell,
                Err(e) => return format!("Could not read Web shell {}: {e}", shell_path.display()),
            };
            let script_tag = format!(r#"<script src="./{js_name}"></script>"#);
            if !shell.contains("{{{ SCRIPT }}}") {
                return "Web shell is missing the Emscripten script placeholder.".into();
            }
            let shell = shell.replace("{{{ SCRIPT }}}", &script_tag);
            if let Err(e) = std::fs::write(output_dir.join("shell.html"), shell) {
                return format!("Could not write Web shell: {e}");
            }

            // Apache hosting needs the WASM MIME type. Keep this alongside the
            // standalone HTML5 runtime package, not the full WebEditor package.
            if target == PackageTarget::Web {
                let worker_source = workspace.join("web").join("physics-worker");
                let worker_output = output_dir.join("physics-worker");
                if let Err(error) = std::fs::create_dir_all(&worker_output) {
                    return format!("Could not create physics worker package directory: {error}");
                }
                for file in ["protocol.mjs", "host.mjs", "bridge.mjs"] {
                    if let Err(error) = std::fs::copy(worker_source.join(file), worker_output.join(file)) {
                        return format!("Could not stage physics worker transport {file}: {error}");
                    }
                }
                if options.run_web_worker {
                    for file in ["worker.mjs", "smoke-test.html", "jolt-physics-worker.mjs", "jolt-physics-worker.wasm"] {
                        if let Err(error) = std::fs::copy(worker_source.join(file), worker_output.join(file)) {
                            return format!("Could not stage physics worker artifact {file}: {error}");
                        }
                    }
                }
                let htaccess_source = workspace.join("web").join(".htaccess");
                if let Err(error) = std::fs::copy(&htaccess_source, output_dir.join(".htaccess")) {
                    return format!(
                        "Could not copy Web server configuration {}: {error}",
                        htaccess_source.display()
                    );
                }
            }

            let package_label = if target == PackageTarget::WebEditor {
                "WebEditor build completed"
            } else {
                "Web build completed"
            };
            format!("{package_label}: shell.html and {js_name}/matching WASM+DATA copied to {}", output_dir.display())
        }
        PackageTarget::Linux => {
            if let Err(error) = linux_package_toolchain_status() {
                return format!("Linux packaging toolchain validation failed: {error}");
            }
            command.args(["build", "-p", "voodoo-editor", "--release"]);
            if !cfg!(target_os = "linux") {
                command.env("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", "x86_64-linux-gnu-gcc");
                command.args(["--target", "x86_64-unknown-linux-gnu"]);
            }
            if options.use_jolt {
                command.args(["--features", "voodoo-physics/jolt-cpp"]);
            }
            if let Err(e) = run_package_command(&mut command, "Linux x86_64 release build") {
                return e;
            }
            let exe = target_dir
                .join(if cfg!(target_os = "linux") { "release" } else { "x86_64-unknown-linux-gnu/release" })
                .join("voodoo-editor-app");
            let exe = if exe.is_file() {
                exe
            } else if let Some(found) = find_package_artifact(&target_dir, "voodoo-editor-app") {
                found
            } else {
                return format!("Build completed, but Linux executable was not found under {}", target_dir.display());
            };
            let destination = output_dir.join("voodoo-editor");
            if let Err(e) = std::fs::copy(&exe, &destination) {
                return format!("Could not copy Linux executable: {e}");
            }
            let assets = workspace.join("assets");
            if assets.is_dir() {
                if let Err(e) = copy_package_directory(&assets, &output_dir.join("assets")) {
                    return e;
                }
            }
            format!("Linux package ready: {}", destination.display())
        }
        PackageTarget::MacOS => {
            if !cfg!(target_os = "macos") {
                return "macOS packaging requires running the editor on macOS (Xcode / Apple SDK linker required).".into();
            }
            command.args(["build", "-p", "voodoo-editor", "--release"]);
            if options.use_jolt {
                command.args(["--features", "voodoo-physics/jolt-cpp"]);
            }
            if let Err(e) = run_package_command(&mut command, "macOS release build") {
                return e;
            }
            let exe = target_dir.join("release").join("voodoo-editor-app");
            let exe = if exe.is_file() {
                exe
            } else if let Some(found) = find_package_artifact(&target_dir, "voodoo-editor-app") {
                found
            } else {
                return format!("Build completed, but macOS executable was not found under {}", target_dir.display());
            };
            let app_bundle = output_dir.join("VoodooRust.app");
            let contents_dir = app_bundle.join("Contents");
            let macos_dir = contents_dir.join("MacOS");
            let resources_dir = contents_dir.join("Resources");
            if let Err(e) = std::fs::create_dir_all(&macos_dir) {
                return format!("Could not create macOS app bundle directory: {e}");
            }
            if let Err(e) = std::fs::create_dir_all(&resources_dir) {
                return format!("Could not create macOS Resources directory: {e}");
            }
            let bundle_exe = macos_dir.join("voodoo-editor");
            if let Err(e) = std::fs::copy(&exe, &bundle_exe) {
                return format!("Could not copy macOS executable: {e}");
            }
            let desktop_cfg = output_dir.join("voodoo.desktop.config.json");
            if desktop_cfg.is_file() {
                let _ = std::fs::copy(&desktop_cfg, macos_dir.join("voodoo.desktop.config.json"));
            }
            let info_plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>voodoo-editor</string>
    <key>CFBundleIdentifier</key>
    <string>com.voodoorust.editor</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Voodoo Rust</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
"#;
            if let Err(e) = std::fs::write(contents_dir.join("Info.plist"), info_plist) {
                return format!("Could not write macOS Info.plist: {e}");
            }
            let assets = workspace.join("assets");
            if assets.is_dir() {
                if let Err(e) = copy_package_directory(&assets, &resources_dir.join("assets")) {
                    return e;
                }
            }
            format!("macOS app bundle ready: {}", app_bundle.display())
        }
        PackageTarget::SteamDeck => {
            command.args(["build", "-p", "voodoo-editor", "--release"]);
            if !cfg!(target_os = "linux") {
                command.args(["--target", "x86_64-unknown-linux-gnu"]);
            }
            if options.use_jolt {
                command.args(["--features", "voodoo-physics/jolt-cpp"]);
            }
            if let Err(e) = run_package_command(&mut command, "Steam Deck / Linux release build") {
                return e;
            }
            let exe = target_dir
                .join(if cfg!(target_os = "linux") { "release" } else { "x86_64-unknown-linux-gnu/release" })
                .join("voodoo-editor-app");
            let exe = if exe.is_file() {
                exe
            } else if let Some(found) = find_package_artifact(&target_dir, "voodoo-editor-app") {
                found
            } else {
                return format!("Build completed, but Linux executable was not found under {}", target_dir.display());
            };
            let destination = output_dir.join("voodoo-editor");
            if let Err(e) = std::fs::copy(&exe, &destination) {
                return format!("Could not copy executable: {e}");
            }
            let assets = workspace.join("assets");
            if assets.is_dir() {
                if let Err(e) = copy_package_directory(&assets, &output_dir.join("assets")) {
                    return e;
                }
            }
            format!("Steam Deck / Linux package ready: {}", destination.display())
        }
        PackageTarget::RaspberryPi => {
            if !cfg!(target_os = "linux") && !cfg!(target_os = "windows") {
                return "Raspberry Pi packaging requires a Linux or Windows build host.".into();
            }
            let target = "aarch64-unknown-linux-gnu";
            let linker = if cfg!(target_arch = "aarch64") {
                "cc"
            } else {
                "aarch64-linux-gnu-gcc"
            };
            if Command::new(linker).arg("--version").output().is_err() {
                return format!(
                    "Raspberry Pi cross-compiler not found. Install {linker} and the Rust target with: rustup target add {target}"
                );
            }
            command.env("CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER", linker);
            command.args(["build", "-p", "voodoo-editor", "--release", "--target", target]);
            if options.use_jolt {
                command.args(["--features", "voodoo-physics/jolt-cpp"]);
            }
            if let Err(e) = run_package_command(&mut command, "Raspberry Pi ARM64 release build") {
                return e;
            }
            let exe = target_dir.join(target).join("release").join("voodoo-editor-app");
            if !exe.is_file() {
                return format!("Build completed, but Raspberry Pi executable was not found: {}", exe.display());
            }
            let destination = output_dir.join("voodoo-editor");
            if let Err(e) = std::fs::copy(&exe, &destination) {
                return format!("Could not copy Raspberry Pi executable: {e}");
            }
            let assets = workspace.join("assets");
            if assets.is_dir() {
                if let Err(e) = copy_package_directory(&assets, &output_dir.join("assets")) {
                    return e;
                }
            }
            format!("Raspberry Pi 4/5 ARM64 package ready: {}", destination.display())
        }
    }
}

fn asset_reference_path(raw: &str) -> String {
    let normalized = raw.trim().replace('\\', "/");
    normalized
        .strip_prefix("./assets/")
        .or_else(|| normalized.strip_prefix("/assets/"))
        .or_else(|| normalized.strip_prefix("assets/"))
        .or_else(|| normalized.strip_prefix("./"))
        .unwrap_or(&normalized)
        .to_string()
}

fn has_usable_convex_hull(points: &[[f32; 3]]) -> bool {
    if points.len() < 4 {
        return false;
    }
    let origin = Vec3::from_array(points[0]);
    let mut first_axis: Option<Vec3> = None;
    let mut normal = None;
    for point in points.iter().skip(1) {
        let axis = Vec3::from_array(*point) - origin;
        if axis.length_squared() > 1.0e-10 {
            if let Some(existing) = first_axis {
                let cross = existing.cross(axis);
                if cross.length_squared() > 1.0e-10 {
                    normal = Some(cross);
                    break;
                }
            } else {
                first_axis = Some(axis);
            }
        }
    }
    let Some(normal) = normal else { return false; };
    points.iter().skip(1).any(|point| {
        normal.dot(Vec3::from_array(*point) - origin).abs() > 1.0e-6
    })
}

fn decode_model_bytes(asset_path: &str, bytes: &[u8]) -> Result<SceneImport, GltfError> {
    let lower = asset_path.trim().to_ascii_lowercase();
    if lower.ends_with(".obj") {
        load_obj_bytes(bytes)
    } else if lower.ends_with(".ply") {
        load_ply_bytes(bytes)
    } else {
        load_glb_bytes(bytes)
    }
}

struct CachedModelAsset {
    imported: SceneImport,
    mesh_ids: Vec<MeshId>,
    splat_ids: Vec<SplatId>,
    mat_ids: Vec<MaterialId>,
}

struct AppScriptHost<'a> {
    scene: &'a mut Scene,
    physics: &'a mut PhysicsWorld,
    renderer: &'a mut VoodooRenderer,
    rhi: &'a mut dyn RhiDevice,
    entity_fluid_settings: &'a mut HashMap<EntityId, voodoo_runtime::fluid::FluidSettings>,
    fluid_runtime: &'a mut voodoo_runtime::FluidRuntimeSystem,
    projectiles: &'a mut ProjectileRuntime,
    projectile_launchers: &'a mut HashMap<EntityId, SavedProjectileLauncher>,
    imported_animations: &'a mut Vec<(AnimationClip, Vec<EntityId>, bool, f32, f32, f32, bool)>,
    cinematic_paths: &'a [SavedCinematicPath],
    hierarchy_hidden_entities: &'a mut HashSet<EntityId>,
    imported_asset_cache: &'a mut HashMap<String, CachedModelAsset>,
    mesh_hull_points: &'a mut HashMap<MeshId, Vec<[f32; 3]>>,
    mesh_buckets: &'a mut HashMap<MeshId, GeometryBucket>,
    destruction_meshes: &'a mut HashMap<EntityId, crate::project::SavedDestructionMesh>,
    fracture_runtime: &'a mut FractureRuntimeSystem,
    fracture_debris: &'a mut FractureDebrisSystem,
    mesh_asset_refs: &'a mut HashMap<MeshId, SavedGeometryRef>,
    assets: &'a AssetRegistry,
    net: &'a mut NetworkSession,
    http_response: Arc<Mutex<HttpResponseState>>,
    controller_entity: Option<EntityId>,
    active_script_entity: Option<EntityId>,
    controllers: &'a mut ControllerRuntime,
    ui_canvas: &'a mut UiCanvas,
    last_ui_event_name: &'a str,
    last_ui_event_checked: bool,
    last_ui_event_value: f32,
    last_ui_event_kind: u8,
    pointer_entity_slot: usize,
    pointer_world_position: Vec3,
    pointer_distance: f32,
    pointer_is_enter: bool,
    dt: f32,
}

#[derive(Default)]
struct HttpResponseState {
    status: u16,
    body: String,
    success: bool,
    completed: bool,
}

#[cfg(target_os = "emscripten")]
#[unsafe(no_mangle)]
pub extern "C" fn voodoo_http_complete(
    request_id: usize,
    status: i32,
    body: *const c_char,
    success: i32,
) {
    if request_id == 0 {
        return;
    }

    // SAFETY: the browser bridge receives this pointer from Box::into_raw and
    // calls back exactly once when fetch resolves or rejects.
    let response_state = unsafe {
        Box::from_raw(request_id as *mut Arc<Mutex<HttpResponseState>>)
    };
    let body = if body.is_null() {
        String::new()
    } else {
        // SAFETY: the C bridge passes a live, NUL-terminated UTF-8 string for
        // the duration of this callback.
        unsafe { CStr::from_ptr(body) }.to_string_lossy().into_owned()
    };
    if let Ok(mut response) = response_state.lock() {
        response.status = status.clamp(0, u16::MAX as i32) as u16;
        response.body = body;
        response.success = success != 0;
        response.completed = true;
    }
}

impl<'a> AppScriptHost<'a> {
    #[cfg(target_os = "emscripten")]
    fn complete_http_error(
        response_state: &Arc<Mutex<HttpResponseState>>,
        message: &str,
    ) {
        if let Ok(mut response) = response_state.lock() {
            response.status = 0;
            response.body = message.to_owned();
            response.success = false;
            response.completed = true;
        }
    }

    fn spawn_glb_internal(
        &mut self,
        asset_path: &str,
        name: &str,
        pos: Vec3,
        rot_deg: Vec3,
        scale: Vec3,
    ) -> usize {
        let cache_key = asset_path.trim().to_ascii_lowercase();
        if !self.imported_asset_cache.contains_key(&cache_key) {
            let Some(bytes) = self.assets.read_bytes(asset_path) else {
                log::warn!("[VisualScript] Asset not found in assets/: {asset_path}");
                return 0;
            };
            let Ok(imported) = decode_model_bytes(asset_path, &bytes) else {
                log::warn!("[VisualScript] Failed to decode model asset: {asset_path}");
                return 0;
            };

            let mat_ids: Vec<_> = imported
                .materials
                .iter()
                .map(|m| self.renderer.push_material(self.rhi, m))
                .collect();
            let mesh_ids: Vec<_> = imported
                .meshes
                .iter()
                .map(|m| {
                    let id = self.renderer.geometry.push_geometry(&m.geometry);
                    let pts: Vec<[f32; 3]> =
                        m.geometry.vertices.iter().map(|v| v.position).collect();
                    self.mesh_hull_points.insert(id, pts);
                    self.mesh_buckets.insert(id, m.geometry.clone());
                    id
                })
                .collect();
            let splat_ids: Vec<_> = imported
                .splats
                .iter()
                .map(|s| self.renderer.splats.push_cloud(&s.splats, s.bounds))
                .collect();
            self.imported_asset_cache.insert(
                cache_key.clone(),
                CachedModelAsset {
                    imported,
                    mesh_ids,
                    splat_ids,
                    mat_ids,
                },
            );
        }
        let Some(cached) = self.imported_asset_cache.get(&cache_key) else {
            return 0;
        };
        for (mesh_index, mesh_id) in cached.mesh_ids.iter().enumerate() {
            self.mesh_asset_refs.insert(*mesh_id, SavedGeometryRef {
                asset: asset_reference_path(asset_path),
                mesh_index: Some(mesh_index),
            });
        }

        let root_rot = Quat::from_euler(
            EulerRot::XYZ,
            rot_deg.x.to_radians(),
            rot_deg.y.to_radians(),
            rot_deg.z.to_radians(),
        );
        let mut node_entities: Vec<Option<EntityId>> = vec![None; cached.imported.nodes.len()];
        let mut root_eid: Option<EntityId> = None;

        for (idx, node) in cached.imported.nodes.iter().enumerate() {
            let parent_eid = node
                .parent
                .and_then(|p| node_entities.get(p).copied().flatten());
            let mut tr = node.transform;
            let entity_name = if parent_eid.is_none() && !name.is_empty() {
                tr.translation += pos;
                tr.rotation = (root_rot * tr.rotation).normalize();
                tr.scale *= scale;
                name.to_string()
            } else {
                node.name.clone()
            };

            let eid = self.scene.spawn_entity(entity_name, tr, parent_eid);
            if root_eid.is_none() {
                root_eid = Some(eid);
            }
            node_entities[idx] = Some(eid);
            for &mi in &node.mesh_indices {
                let mesh_id = cached.mesh_ids[mi];
                let mat_id = cached.mat_ids
                    [cached.imported.meshes[mi].material_index.min(cached.mat_ids.len() - 1)];
                let bounds = cached.imported.meshes[mi].geometry.bounds;
                self.scene.attach_mesh(eid, mesh_id, mat_id, bounds);
            }
            for &si in &node.splat_indices {
                let splat_id = cached.splat_ids[si];
                let bounds = cached.imported.splats[si].bounds;
                self.scene.attach_splat(eid, splat_id, bounds);
            }
        }

        for (idx, node) in cached.imported.nodes.iter().enumerate() {
            if node.parent.is_some() {
                if let Some(Some(eid)) = node_entities.get(idx) {
                    self.hierarchy_hidden_entities.insert(*eid);
                }
            }
        }
        let resolved_entities: Vec<EntityId> = node_entities
            .into_iter()
            .map(|e| e.unwrap_or_default())
            .collect();
        for l in &cached.imported.lights {
            self.scene.lights.insert(*l);
        }
        for clip in &cached.imported.animations {
            self.imported_animations
                .push((clip.clone(), resolved_entities.clone(), true, 0.0, 1.0, 0.0, true));
        }

        root_eid
            .and_then(|eid| self.scene.transforms.slot_of(eid))
            .unwrap_or(0)
    }
}

impl AppScriptHost<'_> {
    /// Apply script-authored transforms to physics and the active scene controller.
    fn sync_physics_body_transform(&mut self, entity: EntityId) {
        self.scene.transforms.propagate();
        let Some(world) = self.scene.transforms.world(entity) else {
            return;
        };
        let (scale, rotation, position) = world.to_scale_rotation_translation();
        if self.physics.has_body(entity) {
            self.physics.sync_body_transform(entity, Transform { translation: position, rotation, scale });
        }
        if self.controller_entity == Some(entity) {
            match self.controllers.active {
                ControllerKind::FirstPerson | ControllerKind::FlyMachine => {
                    self.controllers.fps.feet_pos = position;
                    self.controllers.fps.vel = Vec3::ZERO;
                    self.controllers.fps.grounded = false;
                    self.controllers.fps.bob_phase = 0.0;
                    if self.controllers.active == ControllerKind::FirstPerson {
                        self.physics.teleport_character(position);
                    }
                }
                _ => {}
            }
        }
    }
}

impl<'a> EngineScriptHost for AppScriptHost<'a> {
    fn set_script_entity_context(&mut self, entity: Option<EntityId>) {
        self.active_script_entity = entity;
    }

    fn time_sec(&self) -> f32 {
        self.scene.time_sec
    }
    fn delta_time(&self) -> f32 {
        self.dt
    }

    fn get_scene_object(&self, name: &str) -> (usize, bool) {
        let trimmed = name.trim();
        if trimmed.is_empty() || trimmed == "*" {
            if let Some(entity) = self.active_script_entity {
                if let Some(slot) = self.scene.transforms.slot_of(entity) {
                    return (slot, true);
                }
            }
            return (0, !self.scene.transforms.is_empty());
        }
        if let Some(eid) = self.scene.find_entity_by_name(trimmed) {
            if let Some(slot) = self.scene.transforms.slot_of(eid) {
                return (slot, true);
            }
        }
        (0, false)
    }

    fn get_entity_count(&self) -> usize {
        self.scene.transforms.len()
    }

    fn get_position(&self, slot: usize) -> Vec3 {
        if slot >= self.scene.transforms.len() {
            return Vec3::ZERO;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        self.scene
            .transforms
            .local(eid)
            .map(|t| t.translation)
            .unwrap_or(Vec3::ZERO)
    }

    fn get_rotation_euler(&self, slot: usize) -> (Vec3, Vec3) {
        if slot >= self.scene.transforms.len() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        let Some(tr) = self.scene.transforms.local(eid) else {
            return (Vec3::ZERO, Vec3::ZERO);
        };
        let (rx, ry, rz) = tr.rotation.to_euler(EulerRot::XYZ);
        let rad = Vec3::new(rx, ry, rz);
        let deg = Vec3::new(rx.to_degrees(), ry.to_degrees(), rz.to_degrees());
        (deg, rad)
    }

    fn get_scale(&self, slot: usize) -> Vec3 {
        if slot >= self.scene.transforms.len() {
            return Vec3::ONE;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        self.scene
            .transforms
            .local(eid)
            .map(|t| t.scale)
            .unwrap_or(Vec3::ONE)
    }

    fn get_camera_position(&self) -> Vec3 {
        self.scene.camera.position
    }

    fn get_sun_intensity(&self) -> f32 {
        self.scene
            .lights
            .iter()
            .next()
            .map(|(_, l)| l.intensity)
            .unwrap_or(4.5)
    }

    fn get_pointer_hit(&self) -> (usize, Vec3, f32, bool) {
        (
            self.pointer_entity_slot,
            self.pointer_world_position,
            self.pointer_distance,
            self.pointer_is_enter,
        )
    }

    fn set_position(&mut self, slot: usize, pos: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.translation = pos;
            self.scene.transforms.set_local(eid, tr);
            self.sync_physics_body_transform(eid);
        }
    }

    fn translate_entity(&mut self, slot: usize, delta: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.translation += delta;
            self.scene.transforms.set_local(eid, tr);
            self.sync_physics_body_transform(eid);
        }
    }

    fn rotate_entity(&mut self, slot: usize, axis: Vec3, angle_rad: f32) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            let n = axis.normalize_or_zero();
            if n.length_squared() > 1e-6 {
                tr.rotation = (Quat::from_axis_angle(n, angle_rad) * tr.rotation).normalize();
                self.scene.transforms.set_local(eid, tr);
                self.sync_physics_body_transform(eid);
            }
        }
    }

    fn set_rotation_euler(&mut self, slot: usize, deg: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.rotation = Quat::from_euler(
                EulerRot::XYZ,
                deg.x.to_radians(),
                deg.y.to_radians(),
                deg.z.to_radians(),
            );
            self.scene.transforms.set_local(eid, tr);
            self.sync_physics_body_transform(eid);
        }
    }

    fn rotate_euler(&mut self, slot: usize, delta_deg: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            let dq = Quat::from_euler(
                EulerRot::XYZ,
                delta_deg.x.to_radians(),
                delta_deg.y.to_radians(),
                delta_deg.z.to_radians(),
            );
            tr.rotation = (dq * tr.rotation).normalize();
            self.scene.transforms.set_local(eid, tr);
            self.sync_physics_body_transform(eid);
        }
    }

    fn look_at(&mut self, slot: usize, target: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            let forward = (target - tr.translation).normalize_or_zero();
            if forward.length_squared() > 1e-6 {
                let mat = Mat4::look_to_rh(Vec3::ZERO, forward, Vec3::Y).inverse();
                let (_, rot, _) = mat.to_scale_rotation_translation();
                tr.rotation = rot.normalize();
                self.scene.transforms.set_local(eid, tr);
                self.sync_physics_body_transform(eid);
            }
        }
    }

    fn set_scale(&mut self, slot: usize, scale: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.scale = scale;
            self.scene.transforms.set_local(eid, tr);
            self.sync_physics_body_transform(eid);
        }
    }

    fn scale_entity(&mut self, slot: usize, factor: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.scale *= factor;
            self.scene.transforms.set_local(eid, tr);
            self.sync_physics_body_transform(eid);
        }
    }

    fn add_scale(&mut self, slot: usize, delta: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.scale = (tr.scale + delta).max(Vec3::splat(0.01));
            self.scene.transforms.set_local(eid, tr);
            self.sync_physics_body_transform(eid);
        }
    }

    fn despawn_entity(&mut self, slot: usize) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(fluid_key) = self.scene.transforms.slot_of(eid).map(|slot| slot as u64) {
            self.fluid_runtime.remove(self.rhi, self.renderer, fluid_key);
        }
        self.entity_fluid_settings.remove(&eid);
        self.physics.remove_entity(eid);
        self.scene.despawn_entity(eid);
    }

    /// Convert both rendered slice fragments into convex physics bodies before
    /// allowing the fracture runtime to retire the source body.
    fn replace_sliced_physics_body(
        &mut self,
        source: EntityId,
        fragments: &voodoo_runtime::FractureFragments,
    ) -> bool {
        self.scene.transforms.propagate();
        let Some(source_world) = self.scene.transforms.world(source) else { return false; };
        let source_position = source_world.w_axis.truncate();
        let Some(positive_world) = self.scene.transforms.world(fragments.positive) else { return false; };
        let Some(negative_world) = self.scene.transforms.world(fragments.negative) else { return false; };
        let to_transform = |matrix: glam::Mat4| {
            let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
            Transform { translation, rotation, scale }
        };
        let replaced = self.physics.replace_body_with_convex_fragments(
            source,
            [
                (fragments.positive, to_transform(positive_world), fragments.positive_convex_points.clone()),
                (fragments.negative, to_transform(negative_world), fragments.negative_convex_points.clone()),
            ],
            source_position,
            0.02,
            [fragments.positive_volume, fragments.negative_volume],
        );
        if replaced {
            self.scene.kinematic.remove_by_entity(source);
        }
        replaced
    }

    fn slice_mesh(&mut self, slot: usize) -> bool {
        if slot >= self.scene.transforms.len() {
            return false;
        }
        let entity = self.scene.transforms.entity_at_slot(slot);
        let Some(settings) = self.destruction_meshes.get(&entity).cloned() else {
            return false;
        };
        if !settings.enabled {
            return false;
        }
        let Some(instance) = self.scene.instances.iter()
            .find(|instance| instance.entity == entity)
            .copied()
        else {
            return false;
        };
        let Some(geometry) = self.mesh_buckets.get(&instance.mesh) else {
            return false;
        };

        // VM and inspector slicing share the same runtime owner and Play cleanup path.
        let Ok(fragments) = self.fracture_runtime.split_entity_by_plane(
            self.scene,
            self.renderer,
            entity,
            instance.mesh,
            geometry,
            Vec3::from_array(settings.slice_normal),
            settings.slice_distance,
            settings.separation,
        ) else {
            return false;
        };

        if self.physics.has_body(entity) {
            let replaced = self.replace_sliced_physics_body(entity, &fragments);
            if !replaced {
                self.fracture_runtime.restore_source(self.scene, entity);
            }
            return replaced;
        }

        // KinematicCustom uses the same sliced geometry but its lightweight mover adapter.
        self.scene.kinematic.remove_by_entity(entity);
        self.fracture_debris.attach_pair_dormant(
            self.scene,
            fragments,
            FractureDebrisSettings::default(),
        )
    }

    fn explode_debris(&mut self, origin: Vec3, radius: f32, strength: f32, upward_bias: f32) -> usize {
        let field = voodoo_physics::ForceFieldSettings {
            radius,
            strength,
            upward_bias,
            ..voodoo_physics::ForceFieldSettings::default()
        };
        // One evaluation/settings object drives both full rigid bodies and cheap
        // KinematicCustom debris, keeping explosion behavior consistent.
        let rigid_affected = self.physics.apply_force_field(
            field,
            origin,
            &self.scene.transforms,
        );
        let custom_affected = self.fracture_debris.apply_force_field(
            self.scene,
            origin,
            field,
        );
        rigid_affected + custom_affected
    }

    fn fire_projectile(&mut self, slot: usize) -> bool {
        // Entity-attached scripts fire from their own launcher; the main graph uses its slot input.
        let entity = self.active_script_entity.or_else(|| {
            (slot < self.scene.transforms.len()).then(|| self.scene.transforms.entity_at_slot(slot))
        });
        let Some(entity) = entity else { return false; };
        let fired = self.projectiles.fire(entity, self.scene, self.physics, self.renderer, self.rhi);
        let _ = self.projectiles.take_pending_worker_registrations();
        fired
    }

    fn attach_projectile_launcher(&mut self, slot: usize, asset_id: u64, interval_sec: f32, muzzle_offset: Vec3) -> bool {
        let entity = self.active_script_entity.or_else(|| (slot < self.scene.transforms.len()).then(|| self.scene.transforms.entity_at_slot(slot)));
        let Some(entity) = entity else { return false; };
        let launcher = SavedProjectileLauncher {
            projectile_asset_id: asset_id,
            muzzle_offset: muzzle_offset.to_array(),
            fire_interval_sec: interval_sec,
            ..SavedProjectileLauncher::default()
        };
        if !self.projectiles.attach_launcher(entity, launcher.clone()) { return false; }
        self.projectile_launchers.insert(entity, launcher);
        true
    }

    fn detach_projectile_launcher(&mut self, slot: usize) -> bool {
        let entity = self.active_script_entity.or_else(|| (slot < self.scene.transforms.len()).then(|| self.scene.transforms.entity_at_slot(slot)));
        let Some(entity) = entity else { return false; };
        self.projectile_launchers.remove(&entity);
        self.projectiles.detach_launcher(entity)
    }

    fn add_mesh(
        &mut self,
        name: &str,
        source: &str,
        pos: Vec3,
        rot_deg: Vec3,
        scale: Vec3,
        color: Vec3,
        metallic: f32,
        roughness: f32,
    ) -> usize {
        let lower = source.trim().to_ascii_lowercase();
        if lower.ends_with(".glb")
            || lower.ends_with(".gltf")
            || lower.ends_with(".obj")
            || lower.ends_with(".ply")
        {
            return self.spawn_glb_internal(source, name, pos, rot_deg, scale);
        }
        if lower.ends_with(".json") {
            return self.add_json_terrain(source, pos, true);
        }

        let bucket = match lower.as_str() {
            "sphere" | "pbr_sphere" => create_pbr_sphere(1.0, 24, 36),
            "plane" | "quad" => create_plane(10.0, 8),
            "sprite_quad" | "sprite" => create_sprite_quad(1.5, 1.5),
            "torus" | "ring" => create_torus(1.15, 0.36, 32, 18),
            "torus_knot" | "knot" => create_torus_knot(3, 5, 0.45, 0.22, 64, 16),
            "cylinder" => create_cylinder(0.65, 0.65, 2.0, 28),
            "cone" => create_cone(0.85, 2.0, 28),
            "capsule" => create_capsule(0.55, 0.85, 14, 24),
            "icosphere" | "ico" => create_icosphere(1.0, 2),
            "terrain" | "terrain_grid" => create_terrain_grid(14.0, 24, 2.5, 1.0),
            _ => create_box(Vec3::splat(0.75)),
        };

        let bounds = bucket.bounds;
        let hull_pts: Vec<[f32; 3]> = bucket.vertices.iter().map(|v| v.position).collect();
        let mesh_id = self.renderer.geometry.push_geometry(&bucket);
        self.mesh_hull_points.insert(mesh_id, hull_pts);
        self.mesh_buckets.insert(mesh_id, bucket);

        let mat_id = self.renderer.push_material(
            self.rhi,
            &PbrMaterialAsset {
                name: format!("{name}_Mat"),
                base_color: [color.x, color.y, color.z, 1.0],
                metallic: metallic.clamp(0.0, 1.0),
                roughness: roughness.clamp(0.04, 1.0),
                emissive: [0.0; 3],
                ior: 1.5,
                transmission: 0.0,
            },
        );

        let entity_name = if name.trim().is_empty() {
            format!("Mesh_{}", self.scene.entities.len())
        } else {
            name.trim().to_string()
        };
        let tr = Transform {
            translation: pos,
            rotation: Quat::from_euler(
                EulerRot::XYZ,
                rot_deg.x.to_radians(),
                rot_deg.y.to_radians(),
                rot_deg.z.to_radians(),
            ),
            scale,
        };
        let eid = self.scene.spawn_entity(entity_name, tr, None);
        self.scene.attach_mesh(eid, mesh_id, mat_id, bounds);
        self.scene.transforms.slot_of(eid).unwrap_or(0)
    }

    fn add_glb(
        &mut self,
        asset_path: &str,
        name: &str,
        pos: Vec3,
        rot_deg: Vec3,
        scale: Vec3,
    ) -> usize {
        self.spawn_glb_internal(asset_path, name, pos, rot_deg, scale)
    }

    fn add_ply_splat(
        &mut self,
        asset_path: &str,
        name: &str,
        pos: Vec3,
        rot_deg: Vec3,
        scale: Vec3,
        splat_scale: f32,
    ) -> usize {
        let slot = self.spawn_glb_internal(asset_path, name, pos, rot_deg, scale);
        if slot < self.scene.transforms.len() {
            let eid = self.scene.transforms.entity_at_slot(slot);
            for inst in &mut self.scene.splat_instances {
                if inst.entity == eid {
                    inst.splat_scale = splat_scale.max(0.01);
                }
            }
        }
        slot
    }

    fn set_splat_scale(&mut self, slot: usize, splat_scale: f32, opacity_scale: f32) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        for inst in &mut self.scene.splat_instances {
            if inst.entity == eid {
                inst.splat_scale = splat_scale.max(0.01);
                inst.opacity_scale = opacity_scale.clamp(0.0, 2.0);
            }
        }
    }

    fn add_json_terrain(
        &mut self,
        asset_path: &str,
        pos: Vec3,
        convex_hull_collider: bool,
    ) -> usize {
        let Some(json_str) = self.assets.read_text(asset_path) else {
            log::warn!("[VisualScript] Terrain JSON not found in assets/: {asset_path}");
            return 0;
        };
        let Ok(mut doc) = import_blocking_volumes_json(&json_str) else {
            log::warn!("[VisualScript] Invalid blocking-volumes-v1 JSON: {asset_path}");
            return 0;
        };
        for t in &mut doc.terrains {
            t.position[0] += pos.x;
            t.position[1] += pos.y;
            t.position[2] += pos.z;
        }
        for v in &mut doc.volumes {
            v.position[0] += pos.x;
            v.position[1] += pos.y;
            v.position[2] += pos.z;
            if convex_hull_collider {
                v.physics.enabled = true;
            }
        }
        spawn_blocking_volumes_document(
            self.rhi,
            self.renderer,
            self.scene,
            self.physics,
            self.mesh_hull_points,
            self.mesh_buckets,
            &doc,
        )
    }

    fn add_volumetric_light(
        &mut self,
        kind: u32,
        pos: Vec3,
        dir: Vec3,
        color: Vec3,
        intensity: f32,
        range: f32,
        scattering: f32,
        casts_shadows: bool,
    ) {
        let parsed_kind = match kind {
            0 => LightKind::Directional,
            1 => LightKind::Point,
            _ => LightKind::Spot,
        };
        self.scene.lights.insert(LightData {
            kind: parsed_kind,
            position: pos,
            direction: dir.normalize_or_zero(),
            color,
            intensity: intensity.max(0.0),
            range: range.max(0.5),
            inner_cone_cos: 0.92,
            outer_cone_cos: 0.78,
            casts_shadows,
            volumetric_scattering: scattering.max(0.0),
        });
    }

    fn add_reflection_probe(
        &mut self,
        pos: Vec3,
        extents: Vec3,
        intensity: f32,
        parallax_corrected: bool,
    ) {
        self.scene.probes.insert(ReflectionProbeData {
            position: pos,
            box_extents: extents.max(Vec3::splat(1.0)),
            intensity: intensity.max(0.0),
            parallax_corrected,
        });
    }

    fn set_vertex_anim(&mut self, slot: usize, mode: u32, speed: f32, amp: f32, freq: f32) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        let parsed = match mode {
            1 => VertexAnimMode::Wave,
            2 => VertexAnimMode::Tornado,
            3 => VertexAnimMode::Pulse,
            4 => VertexAnimMode::FlagFlutter,
            5 => VertexAnimMode::MorphTarget,
            _ => VertexAnimMode::None,
        };
        for inst in &mut self.scene.instances {
            if inst.entity == eid {
                inst.vertex_anim.mode = parsed;
                inst.vertex_anim.speed = speed;
                inst.vertex_anim.amplitude = amp;
                inst.vertex_anim.frequency = freq;
            }
        }
    }

    fn set_morph_weight(&mut self, slot: usize, weight: f32) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        for inst in &mut self.scene.instances {
            if inst.entity == eid {
                inst.vertex_anim.morph_weight = weight.clamp(0.0, 1.0);
                if inst.vertex_anim.morph_base_vertex >= 0 {
                    inst.vertex_anim.mode = VertexAnimMode::MorphTarget;
                }
            }
        }
    }

    fn apply_impulse(&mut self, slot: usize, impulse: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        self.physics.apply_impulse(eid, impulse);
    }

    fn add_convex_hull_collider(
        &mut self,
        slot: usize,
        motion: u32,
        mass: f32,
        restitution: f32,
    ) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        let tr = self.scene.transforms.local(eid).unwrap_or_default();
        let points = self
            .scene
            .instances
            .iter()
            .find(|i| i.entity == eid)
            .and_then(|i| self.mesh_hull_points.get(&i.mesh))
            .cloned()
            .unwrap_or_else(|| {
                vec![
                    [-0.5, -0.5, -0.5],
                    [0.5, -0.5, -0.5],
                    [0.5, 0.5, -0.5],
                    [-0.5, 0.5, -0.5],
                    [-0.5, -0.5, 0.5],
                    [0.5, -0.5, 0.5],
                    [0.5, 0.5, 0.5],
                    [-0.5, 0.5, 0.5],
                ]
            });
        let motion_ty = match motion {
            0 => MotionType::Static,
            1 => MotionType::Kinematic,
            _ => MotionType::Dynamic,
        };
        self.physics.add_body(
            eid,
            tr,
            BodyDesc {
                shape: BodyShape::ConvexHull {
                    points,
                    max_convex_radius: 0.05,
                },
                motion: motion_ty,
                mass,
                restitution: restitution.clamp(0.0, 1.0),
            },
        );
    }

    fn physics_switch_to_kinematic(&mut self, slot: usize) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        self.physics.switch_to_kinematic(eid);
    }

    fn physics_switch_to_rigidbody(&mut self, slot: usize) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(tr) = self.scene.transforms.local(eid) {
            self.physics
                .set_body_transform(eid, tr.translation, tr.rotation);
        }
        self.physics.switch_to_rigidbody(eid);
    }

    fn physics_switch_to_static(&mut self, slot: usize) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(tr) = self.scene.transforms.local(eid) {
            self.physics
                .set_body_transform(eid, tr.translation, tr.rotation);
        }
        self.physics.switch_to_static(eid);
    }

    fn physics_move_kinematic(&mut self, slot: usize, pos: Vec3, euler_deg: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        let rot = Quat::from_euler(
            EulerRot::XYZ,
            euler_deg.x.to_radians(),
            euler_deg.y.to_radians(),
            euler_deg.z.to_radians(),
        );
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.translation = pos;
            tr.rotation = rot;
            self.scene.transforms.set_local(eid, tr);
        }
        self.physics.move_kinematic(eid, pos, rot, self.dt);
    }

    fn physics_get_motion(&self, slot: usize) -> (u32, bool, bool) {
        if slot >= self.scene.transforms.len() {
            return (0, false, false);
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        match self.physics.motion_type(eid) {
            Some(MotionType::Kinematic) => (1, true, false),
            Some(MotionType::Dynamic) => (2, false, true),
            _ => (0, false, false),
        }
    }

    fn fluid_get_float(&self, slot: usize, property: &str) -> f32 {
        self.fluid_runtime.get_float_property(slot as u64, property).unwrap_or(0.0)
    }

    fn fluid_set_float(&mut self, slot: usize, property: &str, value: f32) {
        if let Err(error) = self.fluid_runtime.set_float_property(slot as u64, property, value) {
            log::warn!("[Fluid] Could not set '{property}' on entity slot {slot}: {error:?}");
        }
    }

    fn fluid_get_vec3(&self, slot: usize, property: &str) -> Vec3 {
        self.fluid_runtime.get_vec3_property(slot as u64, property)
            .map(Vec3::from_array)
            .unwrap_or(Vec3::ZERO)
    }

    fn fluid_set_vec3(&mut self, slot: usize, property: &str, value: Vec3) {
        if let Err(error) = self.fluid_runtime.set_vec3_property(slot as u64, property, value.to_array()) {
            log::warn!("[Fluid] Could not set '{property}' on entity slot {slot}: {error:?}");
        }
    }

    fn fluid_set_enabled(&mut self, slot: usize, enabled: bool) {
        if let Err(error) = self.fluid_runtime.set_enabled(self.rhi, self.renderer, slot as u64, enabled) {
            log::warn!("[Fluid] Could not change enabled state for entity slot {slot}: {error:?}");
        }
    }

    fn fluid_reset(&mut self, slot: usize) {
        if let Err(error) = self.fluid_runtime.reset(self.rhi, self.renderer, slot as u64) {
            log::warn!("[Fluid] Could not reset simulation for entity slot {slot}: {error:?}");
        }
    }

    fn add_kinematic_box(&mut self, slot: usize, role: u32, half_extents: Vec3) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        let tr = self.scene.transforms.local(eid).unwrap_or_default();
        let tag = self
            .scene
            .entities
            .get(eid)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| format!("Kinematic_{slot}"));
        let role_enum = match role {
            1 => KinematicRole::TriggerZone,
            2 => KinematicRole::Mover,
            _ => KinematicRole::StaticBlocker,
        };
        let layer = match role_enum {
            KinematicRole::StaticBlocker => 0x1,
            KinematicRole::Mover => 0x2,
            KinematicRole::TriggerZone => 0x4,
        };
        self.scene.kinematic.remove_by_entity(eid);
        self.scene.kinematic.register(KinematicCollider {
            entity: Some(eid),
            tag,
            center: tr.translation,
            half_extents: half_extents.abs().max(Vec3::splat(0.01)),
            role: role_enum,
            layer,
            mask: u32::MAX,
            enabled: true,
            grounded: false,
            step_height: if role_enum == KinematicRole::Mover {
                0.35
            } else {
                0.0
            },
            last_hit_normal: Vec3::ZERO,
        });
    }

    fn kinematic_move_and_slide(&mut self, slot: usize, delta: Vec3) -> (bool, bool) {
        if slot >= self.scene.transforms.len() {
            return (false, false);
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        let Some(kid) = self.scene.kinematic.find_by_entity(eid) else {
            return (false, false);
        };
        let res = self.scene.kinematic.move_and_slide_fast(kid, delta);
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.translation = res.new_center;
            self.scene.transforms.set_local(eid, tr);
        }
        (res.grounded, res.hit_wall)
    }

    fn kinematic_raycast(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> (bool, f32, Vec3) {
        if let Some(hit) = self
            .scene
            .kinematic
            .raycast_aabb(origin, dir, max_dist, u32::MAX, None)
        {
            (true, hit.distance, hit.point)
        } else {
            (false, max_dist, Vec3::ZERO)
        }
    }

    fn kinematic_overlap_check(
        &self,
        center: Vec3,
        half_extents: Vec3,
        mask: u32,
    ) -> (bool, usize) {
        let query = Aabb::from_center_half_extents(
            center,
            half_extents.abs().max(Vec3::splat(0.01)),
        );
        let effective_mask = if mask == 0 { u32::MAX } else { mask };
        let hit_count = self.scene.kinematic.overlap_aabb_count(query, effective_mask, None);
        (hit_count > 0, hit_count)
    }

    fn set_material(
        &mut self,
        slot: usize,
        color: Vec3,
        alpha: f32,
        metallic: f32,
        roughness: f32,
        emissive: Vec3,
    ) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        if let Some(mat_id) = self
            .scene
            .instances
            .iter()
            .find(|i| i.entity == eid)
            .map(|i| i.material)
        {
            self.renderer.update_material(
                self.rhi,
                mat_id,
                [
                    color.x.clamp(0.0, 1.0),
                    color.y.clamp(0.0, 1.0),
                    color.z.clamp(0.0, 1.0),
                    alpha.clamp(0.0, 1.0),
                ],
                metallic,
                roughness,
                [
                    emissive.x.max(0.0),
                    emissive.y.max(0.0),
                    emissive.z.max(0.0),
                ],
            );
        }
    }

    fn attach_morph_target(&mut self, slot: usize, target_shape: &str) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        let Some(mesh_id) = self
            .scene
            .instances
            .iter()
            .find(|i| i.entity == eid)
            .map(|i| i.mesh)
        else {
            return;
        };
        let lower = target_shape.trim().to_ascii_lowercase();
        let target_bucket = match lower.as_str() {
            "sphere" | "pbr_sphere" => create_pbr_sphere(1.0, 24, 36),
            "box" | "cube" => create_box(Vec3::splat(0.85)),
            "torus" | "ring" => create_torus(1.15, 0.36, 32, 18),
            "cylinder" => create_cylinder(0.65, 0.65, 2.0, 28),
            "cone" => create_cone(0.85, 2.0, 28),
            "capsule" => create_capsule(0.55, 0.85, 14, 24),
            "icosphere" | "ico" => create_icosphere(1.0, 2),
            _ => create_torus_knot(3, 5, 0.45, 0.22, 64, 16),
        };
        let fallback_src = create_pbr_sphere(1.0, 20, 28);
        let src = self.mesh_buckets.get(&mesh_id).unwrap_or(&fallback_src);
        let morphed = build_morph_to_target(src, &target_bucket);
        let morph_base = self.renderer.geometry.push_morph_target(&morphed);
        for inst in &mut self.scene.instances {
            if inst.entity == eid {
                inst.vertex_anim.morph_base_vertex = morph_base;
                inst.vertex_anim.mode = VertexAnimMode::MorphTarget;
            }
        }
    }

    fn set_camera_mode(&mut self, mode: u32, ortho_height: f32) {
        let next = match mode {
            1 => ControllerKind::FirstPerson,
            2 => ControllerKind::Ortho2D,
            3 => ControllerKind::ThirdPerson,
            4 => ControllerKind::FlyMachine,
            5 => ControllerKind::Platformer2D,
            6 => ControllerKind::Cinematic,
            _ => ControllerKind::Orbit,
        };
        if next == ControllerKind::Cinematic {
            self.controllers.cinematic.play();
            if !self.controllers.cinematic.playing {
                return;
            }
        } else {
            self.controllers.cinematic.stop();
        }
        if next == ControllerKind::FirstPerson && self.controllers.active != ControllerKind::FirstPerson {
            // Diagnostic spawn: start the FPS character high above the scene.
            self.physics.destroy_character();
            self.controllers.fps.feet_pos = Vec3::new(
                self.scene.camera.position.x,
                100.0,
                self.scene.camera.position.z,
            );
            self.controllers.fps.vel = Vec3::ZERO;
            self.controllers.fps.grounded = false;
            self.controllers.fps.bob_phase = 0.0;
        }
        self.controllers.active = next;
        self.controllers.ortho_height = ortho_height.max(1.0);
    }

    fn switch_controller(&mut self, name: &str) {
        let next = ControllerKind::from_name(name);
        if next == ControllerKind::Cinematic {
            self.controllers.cinematic.play();
            if !self.controllers.cinematic.playing {
                return;
            }
        } else {
            self.controllers.cinematic.stop();
        }

        // Start FPS at a known elevated world position for the ground-collision test.
        if next == ControllerKind::FirstPerson && self.controllers.active != ControllerKind::FirstPerson {
            self.physics.destroy_character();
            self.controllers.fps.feet_pos = Vec3::new(
                self.scene.camera.position.x,
                100.0,
                self.scene.camera.position.z,
            );
            self.controllers.fps.vel = Vec3::ZERO;
            self.controllers.fps.grounded = false;
            self.controllers.fps.bob_phase = 0.0;
        } else if next == ControllerKind::FlyMachine {
            self.controllers.fps.feet_pos =
                self.scene.camera.position - Vec3::Y * self.controllers.fps.eye_height;
            self.controllers.fps.vel = Vec3::ZERO;
            self.controllers.fps.grounded = false;
            self.controllers.fps.bob_phase = 0.0;
        }
        self.controllers.active = next;
    }

    fn set_sprite_anim(
        &mut self,
        slot: usize,
        enabled: bool,
        cols: u32,
        rows: u32,
        start_frame: u32,
        frame_count: u32,
        fps: f32,
        flip_x: bool,
        billboard_y: bool,
    ) {
        if slot >= self.scene.transforms.len() {
            return;
        }
        let eid = self.scene.transforms.entity_at_slot(slot);
        for inst in &mut self.scene.instances {
            if inst.entity == eid {
                inst.sprite.enabled = enabled;
                inst.sprite.cols = cols.max(1);
                inst.sprite.rows = rows.max(1);
                inst.sprite.start_frame = start_frame;
                inst.sprite.frame_count = frame_count.max(1);
                inst.sprite.fps = fps.max(0.0);
                inst.sprite.flip_x = flip_x;
                inst.sprite.billboard_y = billboard_y;
            }
        }
    }

    fn set_texture(&mut self, slot: usize, asset_path: &str, cols: u32, rows: u32) {
        let Some(bytes) = self.assets.read_bytes(asset_path) else {
            log::warn!("[VisualScript] Texture not found in assets/: {asset_path}");
            return;
        };
        let Ok(decoded) = image::load_from_memory(&bytes) else {
            log::warn!(
                "[VisualScript] Failed decoding texture assets/{asset_path} (supported: PNG/WebP)"
            );
            return;
        };
        let rgba = decoded.to_rgba8();
        self.renderer
            .upload_sprite_atlas(self.rhi, rgba.width(), rgba.height(), rgba.as_raw());
        if slot < self.scene.transforms.len() {
            let eid = self.scene.transforms.entity_at_slot(slot);
            for inst in &mut self.scene.instances {
                if inst.entity == eid {
                    inst.sprite.enabled = true;
                    inst.sprite.cols = cols.max(1);
                    inst.sprite.rows = rows.max(1);
                }
            }
        }
    }

    fn load_bvh_anim(
        &mut self,
        slot: usize,
        asset_path: &str,
        speed: f32,
        looping: bool,
    ) -> f32 {
        let Some(bvh_text) = self.assets.read_text(asset_path) else {
            log::warn!("[VisualScript] BVH asset not found in assets/: {asset_path}");
            return 0.0;
        };
        let Some((joint_names, clip)) = parse_bvh_animation(asset_path, &bvh_text, speed) else {
            log::warn!("[VisualScript] Failed decoding BVH animation: {asset_path}");
            return 0.0;
        };
        let duration = clip.duration_sec;
        if slot >= self.scene.transforms.len() {
            return duration;
        }
        let root_eid = self.scene.transforms.entity_at_slot(slot);
        let mut subtree = vec![root_eid];
        let mut cursor = 0;
        while cursor < subtree.len() {
            let parent = subtree[cursor];
            subtree.extend(self.scene.children_of(parent));
            cursor += 1;
        }
        let resolved_entities: Vec<EntityId> = joint_names
            .iter()
            .enumerate()
            .map(|(idx, jname)| {
                let lower = jname.to_ascii_lowercase();
                subtree
                    .iter()
                    .copied()
                    .find(|eid| {
                        self.scene
                            .entities
                            .get(*eid)
                            .map(|meta| meta.name.eq_ignore_ascii_case(&lower))
                            .unwrap_or(false)
                    })
                    .unwrap_or_else(|| if idx == 0 { root_eid } else { EntityId::default() })
            })
            .collect();
        self.imported_animations.push((clip, resolved_entities, looping, self.scene.time_sec, 1.0, 0.0, true));
        duration
    }

    fn control_animation(
        &mut self,
        clip_name: &str,
        action: &str,
        speed: f32,
        looping: bool,
        start_position: f32,
    ) {
        let name_filter = clip_name.trim();
        let action = action.trim().to_ascii_lowercase();
        let now = self.scene.time_sec;
        let target = self.active_script_entity;
        let playback_speed = if speed.is_finite() { speed.abs().max(0.01) } else { 1.0 };
        for (clip, entities, clip_looping, started_at, clip_speed, paused_elapsed, playing) in
            self.imported_animations.iter_mut()
        {
            if name_filter != "*" && !name_filter.is_empty()
                && !clip.name.eq_ignore_ascii_case(name_filter)
            {
                continue;
            }
            if target.is_some_and(|entity| !entities.contains(&entity)) {
                continue;
            }
            match action.as_str() {
                "play" => {
                    if *playing {
                        *paused_elapsed += (now - *started_at).max(0.0) * *clip_speed;
                    } else {
                        *paused_elapsed = start_position.clamp(0.0, 1.0) * clip.duration_sec;
                    }
                    *clip_looping = looping;
                    *clip_speed = playback_speed;
                    *started_at = now;
                    *playing = true;
                }
                "stop" => {
                    *playing = false;
                    *paused_elapsed = 0.0;
                    *started_at = now;
                    clip.sample_with_looping(
                        0.0,
                        &mut self.scene.transforms,
                        entities,
                        *clip_looping,
                    );
                }
                "pause" => {
                    if *playing {
                        *paused_elapsed += (now - *started_at).max(0.0) * *clip_speed;
                        *playing = false;
                    }
                }
                "resume" => {
                    if !*playing {
                        *started_at = now;
                        *playing = true;
                    }
                    *clip_looping = looping;
                    *clip_speed = playback_speed;
                }
                _ => log::warn!("[VisualScript] Unknown animation action '{action}'"),
            }
        }
    }
    fn control_cinematic_path(&mut self, path_id: u64, action: &str) {
        let Some(asset) = self.cinematic_paths.iter().find(|asset| asset.id == path_id) else {
            log::warn!("[CinematicPath] Project path asset {path_id} was not found");
            return;
        };
        match action.trim().to_ascii_lowercase().as_str() {
            "play" => {
                self.controllers.cinematic.path = asset.path.clone();
                self.controllers.active = ControllerKind::Cinematic;
                self.controllers.cinematic.play();
            }
            "stop" => self.controllers.cinematic.stop(),
            "set" | "select" => {
                self.controllers.cinematic.stop();
                self.controllers.cinematic.path = asset.path.clone();
            }
            other => log::warn!("[CinematicPath] Unsupported action '{other}' (use Play, Stop, or Set)"),
        }
    }

    fn set_hiz_enabled(&mut self, enabled: bool) {
        self.renderer.settings.enable_hiz_occlusion = enabled;
    }
    fn set_ssr_enabled(&mut self, enabled: bool) {
        self.renderer.settings.enable_ssr = enabled;
    }
    fn set_contact_shadows_enabled(&mut self, enabled: bool) {
        self.renderer.settings.enable_contact_shadows = enabled;
    }
    fn set_bloom_enabled(&mut self, enabled: bool, strength: f32) {
        self.renderer.settings.enable_bloom = enabled;
        self.renderer.settings.bloom_strength = strength.clamp(0.0, 2.0);
    }
    fn set_planar_water(&mut self, enabled: bool, height: f32, speed: f32) {
        self.renderer.settings.enable_planar_water = enabled;
        let eid = self.scene.ensure_water_plane();
        if let Some(meta) = self.scene.entities.get_mut(eid) {
            meta.active = enabled;
        }
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.translation.y = height;
            self.scene.transforms.set_local(eid, tr);
        }
        if let Some(w) = self.scene.water.as_mut() {
            w.enabled = enabled;
            w.height = height;
            w.wave_speed = speed.max(0.0);
        }
    }
    fn set_cull_meshlet64(&mut self, meshlet64: bool) {
        self.renderer.settings.cull_mode = if meshlet64 {
            CullModeKind::Meshlet64
        } else {
            CullModeKind::LodBuckets
        };
    }

    fn set_sun_intensity(&mut self, intensity: f32) {
        if let Some((_, sun)) = self.scene.lights.iter_mut().next() {
            sun.intensity = intensity;
        }
    }
    fn set_pcss_softness(&mut self, softness: f32) {
        self.renderer.settings.pcss_softness = softness.clamp(0.1, 5.0);
    }
    fn set_water_height(&mut self, height: f32) {
        let eid = self.scene.ensure_water_plane();
        if let Some(mut tr) = self.scene.transforms.local(eid) {
            tr.translation.y = height;
            self.scene.transforms.set_local(eid, tr);
        }
        if let Some(w) = self.scene.water.as_mut() {
            w.height = height;
        }
    }
    fn set_water_wave_speed(&mut self, speed: f32) {
        let _ = self.scene.ensure_water_plane();
        if let Some(w) = self.scene.water.as_mut() {
            w.wave_speed = speed.max(0.0);
        }
    }
    fn set_bloom_strength(&mut self, strength: f32) {
        self.renderer.settings.bloom_strength = strength.clamp(0.0, 2.0);
    }
    fn set_exposure(&mut self, exposure: f32) {
        self.renderer.settings.exposure = exposure.clamp(0.1, 4.0);
    }
    fn set_post_processing_enabled(&mut self, enabled: bool) {
        self.renderer.settings.enable_postfx = enabled;
    }
    fn set_fxaa_enabled(&mut self, enabled: bool) {
        self.renderer.settings.enable_fxaa = enabled;
    }
    fn set_motion_blur_enabled(&mut self, enabled: bool, strength: f32) {
        self.renderer.settings.enable_motion_blur = enabled;
        self.renderer.settings.motion_blur_strength = strength.clamp(0.0, 2.0);
    }
    fn set_motion_blur_strength(&mut self, strength: f32) {
        self.renderer.settings.motion_blur_strength = strength.clamp(0.0, 2.0);
    }
    fn configure_post_processing(
        &mut self,
        enabled: bool,
        bloom: bool,
        fxaa: bool,
        motion_blur: bool,
    ) {
        self.renderer.settings.enable_postfx = enabled;
        self.renderer.settings.enable_bloom = bloom;
        self.renderer.settings.enable_fxaa = fxaa;
        self.renderer.settings.enable_motion_blur = motion_blur;
    }
    fn set_camera_fov(&mut self, fov_deg: f32) {
        self.scene.camera.fov_y_rad = fov_deg.clamp(25.0, 115.0).to_radians();
    }
    fn send_impulse_rpc(&mut self, slot: usize, impulse: Vec3) {
        self.net.send_packet(&ReplicationPacket::ApplyImpulseRpc {
            entity_slot: slot as u32,
            impulse: impulse.to_array(),
        });
    }

    fn net_connect(&mut self, url: &str, room: &str) {
        self.net.connect(url, room);
    }

    fn fetch_url(&mut self, method: &str, url: &str, body: &str, content_type: &str) {
        let method_name = method.trim().to_ascii_uppercase();
        if method_name.is_empty()
            || !method_name.chars().all(|ch| {
                ch.is_ascii_alphanumeric() || "!#$%&'*+-.^`|~".contains(ch)
            })
        {
            if let Ok(mut response) = self.http_response.lock() {
                response.status = 0;
                response.body = "Invalid HTTP method".into();
                response.success = false;
                response.completed = true;
            }
            return;
        }
        if url.trim().is_empty() {
            if let Ok(mut response) = self.http_response.lock() {
                response.status = 0;
                response.body = "URL cannot be empty".into();
                response.success = false;
                response.completed = true;
            }
            return;
        }
        if let Ok(mut response) = self.http_response.lock() {
            response.status = 0;
            response.body.clear();
            response.success = false;
            response.completed = false;
        }

        let response_state = Arc::clone(&self.http_response);

        #[cfg(not(target_os = "emscripten"))]
        {
            let method = match ehttp::Method::parse(&method_name) {
                Ok(method) => method,
                Err(error) => {
                    if let Ok(mut response) = response_state.lock() {
                        response.status = 0;
                        response.body = format!("Invalid HTTP method: {error}");
                        response.success = false;
                        response.completed = true;
                    }
                    return;
                }
            };
            let include_body = method.contains_body();
            let mut request = ehttp::Request::new(method, url, ehttp::Headers::default())
                .with_timeout(Some(std::time::Duration::from_secs(15)));
            if include_body {
                request = request
                    .with_body(body.as_bytes().to_vec())
                    .with_header("Content-Type", content_type);
            }
            ehttp::fetch(request, move |result| {
                if let Ok(mut response) = response_state.lock() {
                    match result {
                        Ok(result) => {
                            response.status = result.status;
                            response.body = result
                                .text()
                                .map(str::to_owned)
                                .unwrap_or_else(|| String::from_utf8_lossy(&result.bytes).into_owned());
                            response.success = result.ok;
                        }
                        Err(error) => {
                            response.status = 0;
                            response.body = error.to_string();
                            response.success = false;
                        }
                    }
                    response.completed = true;
                }
            });
        }

        #[cfg(target_os = "emscripten")]
        {
            use std::ffi::CString;

            let c_method = match CString::new(method_name) {
                Ok(value) => value,
                Err(_) => {
                    Self::complete_http_error(&response_state, "HTTP method contains a null byte");
                    return;
                }
            };
            let c_url = match CString::new(url) {
                Ok(value) => value,
                Err(_) => {
                    Self::complete_http_error(&response_state, "URL contains a null byte");
                    return;
                }
            };
            let c_body = match CString::new(body) {
                Ok(value) => value,
                Err(_) => {
                    Self::complete_http_error(&response_state, "HTTP body contains a null byte");
                    return;
                }
            };
            let c_content_type = match CString::new(content_type) {
                Ok(value) => value,
                Err(_) => {
                    Self::complete_http_error(&response_state, "Content-Type contains a null byte");
                    return;
                }
            };

            // The callback owns this Arc until the browser fetch settles. It remains
            // valid even if the editor state that initiated the request is dropped.
            let request_id = Box::into_raw(Box::new(response_state)) as usize;
            voodoo_net::emscripten_http_fetch(
                &c_method,
                &c_url,
                &c_body,
                &c_content_type,
                request_id,
                15_000,
            );
        }
    }

    fn get_http_response(&self) -> (u16, String, bool, bool) {
        self.http_response
            .lock()
            .map(|response| {
                (
                    response.status,
                    response.body.clone(),
                    response.success,
                    response.completed,
                )
            })
            .unwrap_or_default()
    }

    fn net_get_peers(&self) -> (usize, bool) {
        (self.net.connected_peers(), self.net.is_connected())
    }

    fn net_activate_full_pos_rot(&mut self, slot: usize, enabled: bool, rate_hz: f32) {
        let mask = if enabled {
            NetEmitMask::POS_AND_ROT
        } else {
            NetEmitMask::NONE
        };
        self.net.set_entity_sync(slot as u32, mask, rate_hz);
    }

    fn net_set_entity_sync(
        &mut self,
        slot: usize,
        pos: bool,
        rot: bool,
        scale: bool,
        anim: bool,
        sprite: bool,
        material: bool,
        rate_hz: f32,
    ) {
        self.net.set_entity_sync_flags(
            slot as u32,
            pos,
            rot,
            scale,
            anim,
            sprite,
            material,
            rate_hz,
        );
    }

    fn net_emit_position(&mut self, slot: usize, pos: Vec3) {
        self.net.emit_position(slot as u32, pos.to_array());
    }

    fn net_emit_rotation(&mut self, slot: usize, euler_deg: Vec3) {
        let q = Quat::from_euler(
            EulerRot::XYZ,
            euler_deg.x.to_radians(),
            euler_deg.y.to_radians(),
            euler_deg.z.to_radians(),
        );
        self.net.emit_rotation(slot as u32, q.to_array());
    }

    fn net_emit_scale(&mut self, slot: usize, scale: Vec3) {
        self.net.emit_scale(slot as u32, scale.to_array());
    }

    fn net_emit_transform(&mut self, slot: usize, pos: Vec3, euler_deg: Vec3) {
        let q = Quat::from_euler(
            EulerRot::XYZ,
            euler_deg.x.to_radians(),
            euler_deg.y.to_radians(),
            euler_deg.z.to_radians(),
        );
        self.net
            .emit_transform(slot as u32, pos.to_array(), q.to_array());
    }

    fn net_emit_vertex_anim(
        &mut self,
        slot: usize,
        mode: u32,
        speed: f32,
        amp: f32,
        freq: f32,
        morph_weight: f32,
    ) {
        self.net
            .emit_vertex_anim(slot as u32, mode, speed, amp, freq, morph_weight);
    }

    fn net_emit_sprite_anim(
        &mut self,
        slot: usize,
        enabled: bool,
        start_frame: u32,
        frame_count: u32,
        fps: f32,
        flip_x: bool,
    ) {
        self.net
            .emit_sprite_anim(slot as u32, enabled, start_frame, frame_count, fps, flip_x);
    }

    fn net_emit_material(
        &mut self,
        slot: usize,
        color: Vec3,
        alpha: f32,
        metallic: f32,
        roughness: f32,
        emissive: Vec3,
    ) {
        self.net.emit_material(
            slot as u32,
            [
                color.x.clamp(0.0, 1.0),
                color.y.clamp(0.0, 1.0),
                color.z.clamp(0.0, 1.0),
                alpha.clamp(0.0, 1.0),
            ],
            metallic,
            roughness,
            [
                emissive.x.max(0.0),
                emissive.y.max(0.0),
                emissive.z.max(0.0),
            ],
        );
    }

    fn get_last_ui_event(&self) -> (String, bool) {
        (self.last_ui_event_name.to_string(), self.last_ui_event_checked)
    }

    fn get_last_ui_event_ex(&self) -> (String, bool, f32, u8) {
        (
            self.last_ui_event_name.to_string(),
            self.last_ui_event_checked,
            self.last_ui_event_value,
            self.last_ui_event_kind,
        )
    }

    fn ui_get_text(&self, name: &str) -> String {
        self.ui_canvas
            .find_by_name(name)
            .map(|e| e.text.clone())
            .unwrap_or_default()
    }

    fn ui_set_text(&mut self, name: &str, text: &str) {
        if let Some(elem) = self.ui_canvas.find_by_name_mut(name) {
            elem.text = text.to_string();
        }
    }

    fn ui_get_switch(&self, name: &str) -> bool {
        self.ui_canvas
            .find_by_name(name)
            .map(|e| e.is_on)
            .unwrap_or(false)
    }

    fn ui_set_switch(&mut self, name: &str, val: bool) {
        if let Some(elem) = self.ui_canvas.find_by_name_mut(name) {
            elem.is_on = val;
        }
    }

    fn ui_get_slider(&self, name: &str) -> f32 {
        self.ui_canvas
            .find_by_name(name)
            .map(|e| e.value)
            .unwrap_or(0.0)
    }

    fn ui_set_slider(&mut self, name: &str, val: f32) {
        if let Some(elem) = self.ui_canvas.find_by_name_mut(name) {
            elem.value = val.clamp(elem.min_val, elem.max_val.max(elem.min_val));
        }
    }

    fn ui_get_visible(&self, name: &str) -> bool {
        self.ui_canvas
            .find_by_name(name)
            .map(|e| e.visible)
            .unwrap_or(false)
    }

    fn ui_set_visible(&mut self, name: &str, visible: bool) {
        if let Some(elem) = self.ui_canvas.find_by_name_mut(name) {
            elem.visible = visible;
        }
    }

    fn ui_get_position(&self, name: &str) -> (f32, f32, f32, f32) {
        self.ui_canvas
            .find_by_name(name)
            .map(|e| (e.x, e.y, e.w, e.h))
            .unwrap_or((0.0, 0.0, 100.0, 40.0))
    }

    fn ui_set_position(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        if let Some(elem) = self.ui_canvas.find_by_name_mut(name) {
            elem.x = x;
            elem.y = y;
            elem.w = w.max(8.0);
            elem.h = h.max(8.0);
        }
    }

    fn ui_get_font(&self, name: &str) -> (f32, Vec3) {
        self.ui_canvas
            .find_by_name(name)
            .map(|e| (e.font_size, Vec3::new(e.text_color[0], e.text_color[1], e.text_color[2])))
            .unwrap_or((14.0, Vec3::ONE))
    }

    fn ui_set_font(&mut self, name: &str, font_size: f32, color: Vec3) {
        if let Some(elem) = self.ui_canvas.find_by_name_mut(name) {
            elem.font_size = font_size.clamp(6.0, 96.0);
            elem.text_color[0] = color.x.clamp(0.0, 1.0);
            elem.text_color[1] = color.y.clamp(0.0, 1.0);
            elem.text_color[2] = color.z.clamp(0.0, 1.0);
        }
    }

    fn ui_set_color(&mut self, name: &str, bg_color: Vec3, border_color: Vec3) {
        if let Some(elem) = self.ui_canvas.find_by_name_mut(name) {
            elem.bg_color[0] = bg_color.x.clamp(0.0, 1.0);
            elem.bg_color[1] = bg_color.y.clamp(0.0, 1.0);
            elem.bg_color[2] = bg_color.z.clamp(0.0, 1.0);
            elem.border_color[0] = border_color.x.clamp(0.0, 1.0);
            elem.border_color[1] = border_color.y.clamp(0.0, 1.0);
            elem.border_color[2] = border_color.z.clamp(0.0, 1.0);
        }
    }

    fn log_message(&mut self, label: &str, val: &str) {
        log::info!("[VisualScript] {label}: {val}");
    }
}

fn pick_scene_mesh(
    scene: &Scene,
    pointer: egui::Pos2,
    screen_rect: egui::Rect,
) -> Option<(EntityId, usize, Vec3, f32)> {
    let width = screen_rect.width();
    let height = screen_rect.height();
    if width <= 0.0 || height <= 0.0 {
        return None;
    }

    let camera = scene.camera;
    let ndc_x = ((pointer.x - screen_rect.left()) / width) * 2.0 - 1.0;
    let ndc_y = 1.0 - ((pointer.y - screen_rect.top()) / height) * 2.0;
    let forward = camera.forward.normalize_or_zero();
    let right = forward.cross(camera.up).normalize_or_zero();
    let up = right.cross(forward).normalize_or_zero();
    if forward.length_squared() < 1e-6 || right.length_squared() < 1e-6 {
        return None;
    }

    let (origin, direction) = match camera.projection {
        ProjectionMode::Perspective => {
            let tan_half_fov = (camera.fov_y_rad * 0.5).tan();
            let direction = (forward
                + right * (ndc_x * tan_half_fov * camera.aspect.max(0.01))
                + up * (ndc_y * tan_half_fov))
                .normalize_or_zero();
            (camera.position, direction)
        }
        ProjectionMode::Orthographic => {
            let half_height = (camera.ortho_height * 0.5).max(0.1);
            let origin = camera.position
                + right * (ndc_x * half_height * camera.aspect.max(0.01))
                + up * (ndc_y * half_height);
            (origin, forward)
        }
    };
    if direction.length_squared() < 1e-6 {
        return None;
    }

    let mut closest: Option<(EntityId, usize, Vec3, f32)> = None;
    let mut closest_distance = f32::INFINITY;
    for instance in &scene.instances {
        if !instance.visible
            || !scene.entities.get(instance.entity).map(|meta| meta.active).unwrap_or(false)
        {
            continue;
        }
        let Some(slot) = scene.transforms.slot_of(instance.entity) else {
            continue;
        };
        let Some(world) = scene.transforms.world(instance.entity) else {
            continue;
        };
        let sphere = instance.local_bounds.transformed(world);
        let radius = sphere.radius.max(0.001);
        let offset = origin - sphere.center;
        let b = offset.dot(direction);
        let c = offset.length_squared() - radius * radius;
        let discriminant = b * b - c;
        if discriminant < 0.0 {
            continue;
        }
        let root = discriminant.sqrt();
        let mut distance = -b - root;
        if distance < 0.0 {
            distance = -b + root;
        }
        if distance < 0.0 || distance >= closest_distance {
            continue;
        }
        closest_distance = distance;
        closest = Some((
            instance.entity,
            slot,
            origin + direction * distance,
            distance,
        ));
    }
    for splat_inst in &scene.splat_instances {
        if !splat_inst.visible
            || !scene.entities.get(splat_inst.entity).map(|meta| meta.active).unwrap_or(false)
        {
            continue;
        }
        let Some(slot) = scene.transforms.slot_of(splat_inst.entity) else {
            continue;
        };
        let Some(world) = scene.transforms.world(splat_inst.entity) else {
            continue;
        };
        let sphere = splat_inst.local_bounds.transformed(world);
        let radius = sphere.radius.max(0.001);
        let offset = origin - sphere.center;
        let b = offset.dot(direction);
        let c = offset.length_squared() - radius * radius;
        let discriminant = b * b - c;
        if discriminant < 0.0 {
            continue;
        }
        let root = discriminant.sqrt();
        let mut distance = -b - root;
        if distance < 0.0 {
            distance = -b + root;
        }
        if distance < 0.0 || distance >= closest_distance {
            continue;
        }
        closest_distance = distance;
        closest = Some((
            splat_inst.entity,
            slot,
            origin + direction * distance,
            distance,
        ));
    }
    closest
}

fn spawn_blocking_volumes_document(
    rhi: &mut dyn RhiDevice,
    renderer: &mut VoodooRenderer,
    scene: &mut Scene,
    physics: &mut PhysicsWorld,
    mesh_hull_points: &mut HashMap<MeshId, Vec<[f32; 3]>>,
    mesh_buckets: &mut HashMap<MeshId, GeometryBucket>,
    doc: &BlockingVolumesDocument,
) -> usize {
    let mut first_slot = 0usize;
    let mut first_set = false;

    for t in &doc.terrains {
        if let Some(old_t) = scene.find_entity_by_name(&t.name) {
            physics.remove_entity(old_t);
            scene.despawn_entity(old_t);
        }
        let bucket = terrain_entry_to_geometry(t);
        let bounds = bucket.bounds;
        let pts: Vec<[f32; 3]> = bucket.vertices.iter().map(|v| v.position).collect();
        let mesh = renderer.geometry.push_geometry(&bucket);
        mesh_hull_points.insert(mesh, pts);
        mesh_buckets.insert(mesh, bucket);

        let mat = renderer.push_material(
            rhi,
            &PbrMaterialAsset {
                name: t.name.clone(),
                base_color: [0.18, 0.24, 0.22, 1.0],
                metallic: 0.08,
                roughness: 0.44,
                emissive: [0.0; 3],
                ior: 1.5,
                transmission: 0.0,
            },
        );
        let tr = Transform {
            translation: Vec3::from_array(t.position),
            rotation: Quat::from_euler(
                EulerRot::XYZ,
                t.rotation_rad[0],
                t.rotation_rad[1],
                t.rotation_rad[2],
            ),
            scale: Vec3::ONE,
        };
        let eid = scene.spawn_entity(&t.name, tr, None);
        scene.attach_mesh(eid, mesh, mat, bounds);
        if !first_set {
            first_slot = scene.transforms.slot_of(eid).unwrap_or(0);
            first_set = true;
        }
    }

    for vol in &doc.volumes {
        if let Some(old_v) = scene.find_entity_by_name(&vol.name) {
            physics.remove_entity(old_v);
            scene.despawn_entity(old_v);
        }
        let half = Vec3::from_array(vol.half_extents);
        let is_sphere = vol.physics.mesh_type.eq_ignore_ascii_case("Sphere");
        let bucket = if is_sphere {
            create_pbr_sphere(half.x.max(0.1), 20, 28)
        } else {
            create_box(half)
        };
        let bounds = bucket.bounds;
        let pts: Vec<[f32; 3]> = bucket.vertices.iter().map(|v| v.position).collect();
        let mesh = renderer.geometry.push_geometry(&bucket);
        mesh_hull_points.insert(mesh, pts);
        mesh_buckets.insert(mesh, bucket);

        let alpha = if vol.is_blend { vol.blend_alpha } else { 1.0 };
        let mat = renderer.push_material(
            rhi,
            &PbrMaterialAsset {
                name: vol.name.clone(),
                base_color: [
                    vol.ambient_color.r,
                    vol.ambient_color.g,
                    vol.ambient_color.b,
                    alpha,
                ],
                metallic: 0.18,
                roughness: 0.35,
                emissive: [0.0; 3],
                ior: 1.5,
                transmission: if vol.is_blend { 1.0 - alpha } else { 0.0 },
            },
        );
        let tr = Transform {
            translation: Vec3::from_array(vol.position),
            rotation: Quat::from_euler(
                EulerRot::XYZ,
                vol.rotation_rad[0],
                vol.rotation_rad[1],
                vol.rotation_rad[2],
            ),
            scale: Vec3::from_array(vol.scale),
        };
        let eid = scene.spawn_entity(&vol.name, tr, None);
        scene.attach_mesh(eid, mesh, mat, bounds);

        if vol.physics.enabled {
            let shape = if is_sphere {
                BodyShape::Sphere {
                    radius: half.x.max(0.1),
                }
            } else {
                BodyShape::Box {
                    half_extents: half * Vec3::from_array(vol.scale),
                }
            };
            physics.add_body(
                eid,
                tr,
                BodyDesc {
                    shape,
                    motion: if vol.physics.mass > 0.0 {
                        MotionType::Dynamic
                    } else {
                        MotionType::Static
                    },
                    mass: vol.physics.mass,
                    restitution: 0.35,
                },
            );
        }
    }

    scene.update_transforms(0.0);
    first_slot
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct EditorAppearanceConfig {
    theme: String,
    font: String,
    font_size: f32,
    accent_rgb: [u8; 3],
}

impl Default for EditorAppearanceConfig {
    fn default() -> Self {
        Self { theme: "Dark".into(), font: "Proportional".into(), font_size: 14.0, accent_rgb: [90, 125, 185] }
    }
}

fn editor_appearance_config_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let root = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let root = std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"));
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos"), not(target_arch = "wasm32")))]
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    #[cfg(target_arch = "wasm32")]
    let root: Option<PathBuf> = None;

    root.map(|path| path.join("voodoo-rust").join("editor-appearance.json"))
}

fn load_editor_appearance() -> EditorAppearanceConfig {
    editor_appearance_config_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

fn save_editor_appearance(config: &EditorAppearanceConfig) {
    let Some(path) = editor_appearance_config_path() else { return; };
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() { return; }
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        let _ = std::fs::write(path, json);
    }
}

fn apply_editor_appearance(
    ctx: &egui::Context,
    theme: &str,
    font: &str,
    font_size: f32,
    accent_rgb: [u8; 3],
) {
    let mut visuals = match theme {
        "Light" => egui::Visuals::light(),
        _ => egui::Visuals::dark(),
    };
    let accent = egui::Color32::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
    let hover = egui::Color32::from_rgb(
        accent_rgb[0].saturating_mul(3) / 4,
        accent_rgb[1].saturating_mul(3) / 4,
        accent_rgb[2].saturating_mul(3) / 4,
    );
    let (panel, window, extreme, faint, text) = match theme {
        "Light" => (
            egui::Color32::from_rgb(226, 231, 239),
            egui::Color32::from_rgb(239, 243, 249),
            egui::Color32::from_rgb(250, 251, 253),
            egui::Color32::from_rgb(215, 222, 232),
            egui::Color32::from_rgb(28, 34, 45),
        ),
        "Red" => (
            egui::Color32::from_rgb(34, 23, 28),
            egui::Color32::from_rgb(43, 27, 33),
            egui::Color32::from_rgb(17, 13, 17),
            egui::Color32::from_rgb(52, 31, 38),
            egui::Color32::from_rgb(245, 229, 232),
        ),
        "Sky Blue" => (
            egui::Color32::from_rgb(20, 34, 49),
            egui::Color32::from_rgb(25, 43, 62),
            egui::Color32::from_rgb(11, 20, 31),
            egui::Color32::from_rgb(31, 53, 74),
            egui::Color32::from_rgb(225, 240, 250),
        ),
        _ => (
            egui::Color32::from_rgb(21, 24, 31),
            egui::Color32::from_rgb(24, 27, 35),
            egui::Color32::from_rgb(14, 16, 22),
            egui::Color32::from_rgb(30, 35, 45),
            egui::Color32::from_rgb(232, 236, 244),
        ),
    };
    visuals.panel_fill = panel;
    visuals.window_fill = window;
    visuals.extreme_bg_color = extreme;
    visuals.faint_bg_color = faint;
    visuals.widgets.inactive.bg_fill = faint;
    visuals.widgets.hovered.bg_fill = hover;
    visuals.widgets.active.bg_fill = accent;
    visuals.selection.bg_fill = accent;
    visuals.override_text_color = Some(text);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    // Keep every ComboBox compact; long asset paths must not resize inspector panels.
    style.spacing.combo_width = 180.0;
    let default_style = egui::Style::default();
    let family = if font == "Monospace" { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional };
    let size_scale = font_size.clamp(9.0, 32.0) / 14.0;
    for (text_style, font_id) in style.text_styles.iter_mut() {
        font_id.family = family.clone();
        if let Some(default_font) = default_style.text_styles.get(text_style) {
            font_id.size = default_font.size * size_scale;
        }
    }
    ctx.set_style(style);
}

pub type AppTickHook = Box<dyn FnMut(&mut VoodooEditorApp, f32)>;
pub type AppGpuTickHook = Box<dyn FnMut(&mut VoodooEditorApp, &mut dyn RhiDevice, f32)>;
/// Records custom compute work into the frame's existing command encoder.
pub type AppGpuComputeHook = Box<dyn FnMut(
    &mut VoodooEditorApp,
    &mut dyn RhiDevice,
    &mut dyn voodoo_rhi::RhiCommandEncoder,
    f32,
)>;
pub type AppHudHook = Box<dyn FnMut(&mut VoodooEditorApp, &egui::Context)>;

pub struct VoodooEditorApp {
    #[cfg(target_os = "windows")]
    video_playback: Option<crate::video_playback::VideoPlayback>,
    #[cfg(target_os = "windows")]
    active_video_asset: Option<String>,
    #[cfg(target_os = "windows")]
    video_first_frame_uploaded: bool,
    #[cfg(target_os = "windows")]
    active_video_materials: Vec<MaterialId>,

    pub scene: Scene,
    pub physics: PhysicsWorld,
    pub renderer: VoodooRenderer,
    pub egui_ctx: egui::Context,
    pub egui_renderer: EguiRhiRenderer,
    pub script_vm: ScriptVm,
    http_response: Arc<Mutex<HttpResponseState>>,
    pub node_canvas: NodeCanvasState,
    pub hierarchy: HierarchyUiState,
    pub ui_canvas: UiCanvas,
    pub assets_panel: AssetsPanelState,
    pub gizmo: GizmoState,
    pub project: ProjectState,
    pub assets: AssetRegistry,
    pub mesh_hull_points: HashMap<MeshId, Vec<[f32; 3]>>,
    pub mesh_buckets: HashMap<MeshId, GeometryBucket>,
    /// Original asset source for imported mesh geometry; generated geometry is externalized on save.
    pub mesh_asset_refs: HashMap<MeshId, SavedGeometryRef>,
    pub entity_primitives: HashMap<EntityId, SavedPrimitiveKind>,
    pub entity_physics_desc: HashMap<EntityId, BodyDesc>,
    pub soft_bodies: SoftBodyRuntimeSystem,
    pub entity_fluid_settings: HashMap<EntityId, voodoo_runtime::fluid::FluidSettings>,
    pub fluid_runtime: voodoo_runtime::FluidRuntimeSystem,
    /// Owns generated fragment entities and private GPU meshes during editor Play.
    pub fracture_runtime: FractureRuntimeSystem,
    /// KinematicCustom movement for generated fracture fragments during Play.
    pub fracture_debris: FractureDebrisSystem,
    /// Shared transient projectile state used by editor Play mode and the VM.
    pub projectile_runtime: ProjectileRuntime,
    pub net: NetworkSession,
    pub imported_animations: Vec<(AnimationClip, Vec<EntityId>, bool, f32, f32, f32, bool)>,
    /// Imported GLB skeleton metadata used by the dedicated Character Editor workspace.
    pub character_rigs: Vec<CharacterRigData>,
    character_editor: CharacterEditorState,
    pub cinematic_paths: Vec<SavedCinematicPath>,
    /// Reusable projectile definitions shown in the Assets panel and referenced by launchers.
    pub projectile_assets: Vec<SavedProjectileAsset>,
    pub active_cinematic_path_id: u64,
    next_cinematic_path_id: u64,
    pub hierarchy_hidden_entities: HashSet<EntityId>,
    pub keys: KeyboardState,
    pub editor_camera: EditorCameraState,
    pub controllers: ControllerRuntime,
    show_controller_editor: bool,
    controller_editor_kind: ControllerKind,
    show_cinematic_path_popup: bool,
    ai_node_window: AiNodeWindowState,
    cinematic_preview_previous_controller: Option<ControllerKind>,
    pub show_panels: bool,
    pub show_hierarchy: bool,
    pub show_render_panel: bool,
    pub show_node_canvas: bool,
    node_canvas_fullscreen: bool,
    node_canvas_panel_height: f32,
    pub show_assets_panel: bool,
    output_panel_open: bool,
    output_search: String,
    output_level: log::LevelFilter,
    pub show_about_popup: bool,
    show_render_info_popup: bool,
    pub show_package_popup: bool,
    show_customize_editor_popup: bool,
    editor_theme: String,
    editor_font: String,
    editor_font_size: f32,
    editor_accent_rgb: [u8; 3],
    pub should_exit: bool,
    pub package_output_dir: String,
    pub package_include_assets: bool,
    pub package_status: String,
    pub dedicated_server_status: String,
    dedicated_server: Option<Child>,
    package_config: PackageConfig,
    show_package_config_popup: bool,
    package_target_popup: Option<PackageTarget>,
    package_windows_output: String,
    package_windows_app_name: String,
    package_linux_output: String,
    package_macos_output: String,
    package_android_output: String,
    package_android_runtime_output: String,
    package_web_output: String,
    package_web_editor_output: String,
    package_steamdeck_output: String,
    package_android_tv_output: String,
    package_raspberry_pi_output: String,
    can_build_linux: bool,
    linux_toolchain_status: String,
    can_build_macos: bool,
    package_icon_textures: HashMap<&'static str, egui::TextureHandle>,
    package_use_jolt: bool,
    package_run_web_worker: bool,
    package_android_arm64: bool,
    package_android_armv7: bool,
    package_android_x86_64: bool,
    // Android TV ABI selection: both, ARM32 only, or ARM64 only.
    package_android_tv_abi_selection: u8,
    package_android_signing: bool,
    package_android_password: String,
    package_build_running: bool,
    package_build_target: Option<PackageTarget>,
    package_build_rx: Option<Receiver<String>>,
    pending_package_build: Option<PackageTarget>,
    adb_devices: Vec<AdbDevice>,
    adb_selected_device: String,
    adb_status: String,
    adb_task_running: bool,
    adb_task_rx: Option<Receiver<AdbTaskResult>>,
    entity_clipboard: Option<SavedEntity>,
    entity_clipboard_paste_count: u32,
    undo_stack: Vec<SavedProjectFile>,
    redo_stack: Vec<SavedProjectFile>,
    undo_baseline: Option<SavedProjectFile>,
    has_uncommitted_edit: bool,
    pending_undo: bool,
    pending_redo: bool,
    pending_build_package: bool,
    pending_asset_action: AssetsPanelAction,
    pub on_start_dispatched: bool,
    script_runtime_baseline: Option<Vec<EntityId>>,
    /// Edit-mode local TRS and parent state captured before Play.
    script_runtime_transform_baseline: Option<Vec<(EntityId, Option<EntityId>, Transform)>>,
    script_runtime_light_baseline: Option<Vec<LightId>>,
    script_runtime_probe_baseline: Option<Vec<ProbeId>>,
    pointer_pos: Option<egui::Pos2>,
    last_hovered: Option<(EntityId, usize, Vec3, f32)>,
    pending_ui_events: Vec<UiInteractionEvent>,
    ui_abs_rects_scratch: HashMap<u32, egui::Rect>,
    last_ui_event_name: String,
    last_ui_event_checked: bool,
    last_ui_event_value: f32,
    last_ui_event_kind: u8,
    pub pending_new_project: bool,
    pub pending_save_project: bool,
    pub pending_load_path: Option<String>,
    pending_delete_project: Option<String>,
    pub subscript_window: SubScriptWindowState,
    pub entity_sub_scripts: HashMap<EntityId, SubScriptData>,
    pub entity_compiled_sub_scripts: HashMap<EntityId, voodoo_graph::CompiledProgram>,
    pub entity_sub_script_vms: HashMap<EntityId, ScriptVm>,
    sub_scripts_dispatched_loaded: std::collections::HashSet<EntityId>,
    sub_script_id_scratch: Vec<EntityId>,
    collision_events_scratch: Vec<CollisionEvent>,
    imported_asset_cache: HashMap<String, CachedModelAsset>,
    pub tick_hook: Option<AppTickHook>,
    pub gpu_tick_hook: Option<AppGpuTickHook>,
    pub gpu_compute_hook: Option<AppGpuComputeHook>,
    pub hud_hook: Option<AppHudHook>,
}

/// Applies the graph's live base-color override without replacing the renderer material.
/// Returns true only when the effective texture path actually changes.
fn set_graph_base_color_texture(
    textures: &mut voodoo_gltf::PbrMaterialTextureSet,
    graph_texture: Option<&str>,
    original_texture: Option<&str>,
) -> bool {
    let next = graph_texture.or(original_texture).map(str::to_owned);
    if textures.base_color == next {
        return false;
    }
    textures.base_color = next;
    true
}

/// Extracts the first supported live texture path from a direct
/// Texture Sample -> PBR Albedo connection. The UV input must be driven by
/// the mesh UV node because the compatibility bridge uses the standard PBR UV path.
fn shader_graph_base_color_texture(
    graph: &voodoo_graph::NodeGraph<voodoo_graph::ShaderNodeKind>,
) -> Result<Option<String>, String> {
    use voodoo_graph::{PinDefault, ShaderNodeKind};

    let outputs: Vec<_> = graph.nodes.iter()
        .filter(|node| matches!(node.kind, ShaderNodeKind::PbrOutput))
        .collect();
    if outputs.len() > 1 {
        return Err("Texture Sample bridge currently supports one PBR Output node".into());
    }
    let Some(output) = outputs.first() else {
        return Ok(None);
    };
    let Some(albedo_edge) = graph.input_source(output.id, 0) else {
        return Ok(None);
    };
    if albedo_edge.from_pin != 0 {
        return Err("Texture Sample must use its Color output".into());
    }
    let Some(sample) = graph.node(albedo_edge.from_node) else {
        return Err("PBR Albedo references a missing graph node".into());
    };
    if !matches!(sample.kind, ShaderNodeKind::TextureSample) {
        return Ok(None);
    }

    let Some(uv_edge) = graph.input_source(sample.id, 1) else {
        return Err("Connect a UV node to Texture Sample → UV".into());
    };
    let Some(uv_node) = graph.node(uv_edge.from_node) else {
        return Err("Texture Sample UV references a missing graph node".into());
    };
    if !matches!(uv_node.kind, ShaderNodeKind::Uv) || uv_edge.from_pin != 0 {
        return Err("Texture Sample currently requires the mesh UV node as its UV source".into());
    }

    let path = sample.inputs.first().and_then(|pin| match &pin.default_value {
        PinDefault::String(path) => Some(path.trim()),
        _ => None,
    }).filter(|path| !path.is_empty())
        .ok_or_else(|| "Choose a texture asset in the Texture Sample node".to_string())?;
    Ok(Some(path.to_string()))
}

fn apply_static_material_graph(
    renderer: &mut VoodooRenderer,
    rhi: &mut dyn RhiDevice,
    material_id: MaterialId,
    graph: &voodoo_graph::NodeGraph<voodoo_graph::ShaderNodeKind>,
) -> Result<(), String> {
    let surface = voodoo_graph::evaluate_static_pbr_graph(graph)?;
    let Some((base_color, _, _, _)) = renderer.material_snapshot(material_id) else {
        return Err("Renderer material slot is unavailable".into());
    };
    let alpha = base_color[3];
    renderer.update_material(
        rhi,
        material_id,
        [surface.albedo[0], surface.albedo[1], surface.albedo[2], alpha],
        surface.metallic,
        surface.roughness,
        [
            surface.albedo[0] * surface.emissive,
            surface.albedo[1] * surface.emissive,
            surface.albedo[2] * surface.emissive,
        ],
    );
    Ok(())
}

#[cfg(test)]
mod shader_graph_texture_bridge_tests {
    use super::*;
    use voodoo_graph::{add_shader_node, NodeGraph, ShaderNodeKind};

    #[test]
    fn material_atlas_update_is_requested_only_for_effective_texture_changes() {
        let mut textures = voodoo_gltf::PbrMaterialTextureSet::default();
        assert!(set_graph_base_color_texture(
            &mut textures, Some("textures/checker.png"), None
        ));
        assert!(!set_graph_base_color_texture(
            &mut textures, Some("textures/checker.png"), None
        ));
        assert!(set_graph_base_color_texture(
            &mut textures, None, Some("textures/original.png")
        ));
        assert_eq!(
            textures.base_color.as_deref(),
            Some("textures/original.png")
        );
        assert!(!set_graph_base_color_texture(
            &mut textures, None, Some("textures/original.png")
        ));
        assert!(set_graph_base_color_texture(&mut textures, None, None));
        assert!(textures.base_color.is_none());
    }

    #[test]
    fn extracts_texture_sample_connected_to_albedo_and_mesh_uv() {
        let mut graph = NodeGraph::new();
        let uv = add_shader_node(&mut graph, ShaderNodeKind::Uv, [0.0, 0.0]);
        let sample = add_shader_node(&mut graph, ShaderNodeKind::TextureSample, [100.0, 0.0]);
        let output = add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [200.0, 0.0]);
        graph.node_mut(sample).unwrap().inputs[0].default_value =
            voodoo_graph::PinDefault::String("textures/checker.png".into());
        graph.connect(uv, 0, sample, 1).unwrap();
        graph.connect(sample, 0, output, 0).unwrap();

        assert_eq!(
            shader_graph_base_color_texture(&graph).unwrap().as_deref(),
            Some("textures/checker.png")
        );
    }

    #[test]
    fn ignores_texture_sample_not_connected_to_albedo() {
        let mut graph = NodeGraph::new();
        add_shader_node(&mut graph, ShaderNodeKind::TextureSample, [0.0, 0.0]);
        add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [200.0, 0.0]);

        assert_eq!(shader_graph_base_color_texture(&graph).unwrap(), None);
    }

    #[test]
    fn rejects_texture_sample_without_mesh_uv_connection() {
        let mut graph = NodeGraph::new();
        let sample = add_shader_node(&mut graph, ShaderNodeKind::TextureSample, [0.0, 0.0]);
        let output = add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [200.0, 0.0]);
        graph.node_mut(sample).unwrap().inputs[0].default_value =
            voodoo_graph::PinDefault::String("textures/checker.png".into());
        graph.connect(sample, 0, output, 0).unwrap();

        assert!(shader_graph_base_color_texture(&graph).is_err());
    }
}

impl VoodooEditorApp {
    fn switch_controller(&mut self, name: &str) {
        let next = ControllerKind::from_name(name);
        if next == ControllerKind::Cinematic {
            self.controllers.cinematic.play();
            if !self.controllers.cinematic.playing {
                return;
            }
        } else {
            self.controllers.cinematic.stop();
        }

        // Preserve the current view when entering a movement controller.
        if matches!(next, ControllerKind::FirstPerson | ControllerKind::FlyMachine) {
            self.controllers.fps.feet_pos =
                self.scene.camera.position - Vec3::Y * self.controllers.fps.eye_height;
            self.controllers.fps.vel = Vec3::ZERO;
        }
        self.controllers.active = next;
    }

    fn open_controller_editor(&mut self, kind: ControllerKind) {
        self.controller_editor_kind = kind;
        self.controllers.active = kind;

        // Controller configuration belongs to the scene object's sub-editor.
        // Prefer the already assigned controller; otherwise promote the current
        // hierarchy selection into the controller scene object.
        let controller_eid = self.entity_sub_scripts
            .iter()
            .find(|(_, sub_script)| sub_script.is_controller)
            .map(|(eid, _)| *eid)
            .or(self.hierarchy.selected_entity);

        if let Some(eid) = controller_eid {
            let name = self.scene.entities.get(eid)
                .map(|meta| meta.name.clone())
                .unwrap_or_else(|| "Player Controller".to_string());
            let sub_script = self.entity_sub_scripts
                .entry(eid)
                .or_insert_with(|| SubScriptData::new(&name, true));
            sub_script.is_controller = true;
            self.subscript_window.open_for_entity(eid, sub_script);
            self.project.dirty = true;
            self.show_controller_editor = false;
        } else {
            self.show_controller_editor = false;
            self.project.status_message =
                "Select a scene object or mark one as the scene controller before editing controller settings.".into();
        }
    }


    fn copy_selected_entity(&mut self) -> bool {
        let Some(selected) = self.hierarchy.selected_entity else {
            self.project.status_message = "Select one scene entity to copy.".into();
            return false;
        };
        let Some(index) = self.scene.entities.keys().position(|entity| entity == selected) else {
            self.project.status_message = "The selected scene entity no longer exists.".into();
            return false;
        };
        match self.capture_snapshot() {
            Ok(snapshot) => {
                if let Some(entity) = snapshot.entities.get(index) {
                    self.entity_clipboard = Some(entity.clone());
                    self.entity_clipboard_paste_count = 0;
                    self.project.status_message = format!("Copied scene entity '{}'.", entity.name);
                    true
                } else {
                    self.project.status_message = "Could not capture the selected scene entity.".into();
                    false
                }
            }
            Err(error) => {
                self.project.status_message = error;
                false
            }
        }
    }

    fn paste_entity(&mut self, rhi: &mut dyn RhiDevice) {
        let Some(mut copied) = self.entity_clipboard.clone() else {
            self.project.status_message = "The scene clipboard is empty. Select an entity and press Ctrl+C.".into();
            return;
        };
        let mut snapshot = match self.capture_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.project.status_message = error;
                return;
            }
        };

        let base_name = format!("{} Copy", copied.name);
        let mut name = base_name.clone();
        let mut suffix = 2u32;
        while self.scene.entities.values().any(|meta| meta.name == name) {
            name = format!("{base_name} {suffix}");
            suffix += 1;
        }
        copied.name = name.clone();
        copied.parent_name = None;
        copied.transform.translation.x += 1.5 * (self.entity_clipboard_paste_count as f32 + 1.0);
        snapshot.entities.push(copied);

        self.restore_snapshot(rhi, &snapshot, true);
        self.hierarchy.selected_entity = self.scene.entities.iter()
            .find(|(_, meta)| meta.name == name)
            .map(|(entity, _)| entity);
        self.hierarchy.selected_ui_element = None;
        self.entity_clipboard_paste_count = self.entity_clipboard_paste_count.saturating_add(1);
        self.project.dirty = true;
        self.has_uncommitted_edit = true;
        self.project.status_message = format!("Pasted scene entity '{name}'.");
    }

    fn duplicate_selected_entity(&mut self, rhi: &mut dyn RhiDevice) {
        if self.copy_selected_entity() {
            self.paste_entity(rhi);
        }
    }

    fn despawn_entity_full(&mut self, rhi: &mut dyn RhiDevice, eid: EntityId) {
        // Restore the source mesh before cleaning per-mesh editor metadata.
        self.soft_bodies.remove(eid, &mut self.scene);
        for instance in self.scene.instances.iter().filter(|instance| instance.entity == eid) {
            let material_id = instance.material;
            self.hierarchy.material_assets.remove(&(eid, material_id));
            let material_still_used = self.scene.instances.iter().any(|other| {
                other.entity != eid && other.material == material_id
            });
            if !material_still_used {
                self.hierarchy.material_textures.remove(&material_id);
            }

            let mesh_id = instance.mesh;
            let mesh_still_used = self.scene.instances.iter().any(|other| {
                other.entity != eid && other.mesh == mesh_id
            });
            if !mesh_still_used {
                self.mesh_hull_points.remove(&mesh_id);
                self.mesh_buckets.remove(&mesh_id);
            }
        }
        if let Some(slot) = self.scene.transforms.slot_of(eid) {
            self.fluid_runtime.remove(rhi, &mut self.renderer, slot as u64);
        }
        self.physics.remove_entity(eid);
        self.hierarchy_hidden_entities.remove(&eid);
        self.entity_physics_desc.remove(&eid);
        self.hierarchy.soft_body_settings.remove(&eid);
        self.hierarchy.destruction_meshes.remove(&eid);
        self.entity_primitives.remove(&eid);
        self.entity_fluid_settings.remove(&eid);
        self.entity_sub_scripts.remove(&eid);
        self.entity_compiled_sub_scripts.remove(&eid);
        self.entity_sub_script_vms.remove(&eid);
        self.sub_scripts_dispatched_loaded.remove(&eid);
        if self.subscript_window.active_root_entity == Some(eid) {
            self.subscript_window.active_root_entity = None;
            self.subscript_window.is_open = false;
        }
        self.scene.despawn_entity(eid);
    }

    fn dispatch_pointer_script_event(
        &mut self,
        rhi: &mut dyn RhiDevice,
        dt: f32,
        event: EventKind,
        hit: (EntityId, usize, Vec3, f32),
        is_enter: bool,
    ) {
        if !self.node_canvas.script_running {
            return;
        }
        self.projectile_runtime.sync_configuration(&self.hierarchy.projectile_launchers, &self.projectile_assets);
        let mut host = AppScriptHost {
            scene: &mut self.scene,
            physics: &mut self.physics,
            renderer: &mut self.renderer,
            rhi,
            entity_fluid_settings: &mut self.entity_fluid_settings,
            fluid_runtime: &mut self.fluid_runtime,
            projectiles: &mut self.projectile_runtime,
            projectile_launchers: &mut self.hierarchy.projectile_launchers,
            imported_animations: &mut self.imported_animations,
            cinematic_paths: &self.cinematic_paths,
            hierarchy_hidden_entities: &mut self.hierarchy_hidden_entities,
            imported_asset_cache: &mut self.imported_asset_cache,
            mesh_hull_points: &mut self.mesh_hull_points,
            mesh_buckets: &mut self.mesh_buckets,
            destruction_meshes: &mut self.hierarchy.destruction_meshes,
            fracture_runtime: &mut self.fracture_runtime,
            fracture_debris: &mut self.fracture_debris,
            mesh_asset_refs: &mut self.mesh_asset_refs,
            assets: &self.assets,
            net: &mut self.net,
            http_response: Arc::clone(&self.http_response),
            controller_entity: self.entity_sub_scripts.iter()
                .find(|(_, sub_script)| sub_script.is_controller)
                .map(|(entity, _)| *entity)
                .or(self.hierarchy.selected_entity),
            active_script_entity: None,
            controllers: &mut self.controllers,
            ui_canvas: &mut self.ui_canvas,
            last_ui_event_name: &self.last_ui_event_name,
            last_ui_event_checked: self.last_ui_event_checked,
            last_ui_event_value: self.last_ui_event_value,
            last_ui_event_kind: self.last_ui_event_kind,
            pointer_entity_slot: hit.1,
            pointer_world_position: hit.2,
            pointer_distance: hit.3,
            pointer_is_enter: is_enter,
            dt,
        };
        self.script_vm
            .execute(&self.node_canvas.compiled_script, event, &mut host);

        // Pointer events belong to the hit entity, not every object-attached VM.
        let target_entities = [hit.0];
        execute_sub_script_event(
            &self.entity_compiled_sub_scripts,
            &mut self.entity_sub_script_vms,
            &target_entities,
            event,
            &mut host,
        );
    }

    fn dispatch_ui_script_event(
        &mut self,
        rhi: &mut dyn RhiDevice,
        dt: f32,
        name: String,
        checked: bool,
        value: f32,
        kind: u8,
    ) {
        if !self.node_canvas.script_running {
            return;
        }
        self.last_ui_event_name = name;
        self.last_ui_event_checked = checked;
        self.last_ui_event_value = value;
        self.last_ui_event_kind = kind;
        self.projectile_runtime.sync_configuration(&self.hierarchy.projectile_launchers, &self.projectile_assets);
        let mut host = AppScriptHost {
            scene: &mut self.scene,
            physics: &mut self.physics,
            renderer: &mut self.renderer,
            rhi,
            entity_fluid_settings: &mut self.entity_fluid_settings,
            fluid_runtime: &mut self.fluid_runtime,
            projectiles: &mut self.projectile_runtime,
            projectile_launchers: &mut self.hierarchy.projectile_launchers,
            imported_animations: &mut self.imported_animations,
            cinematic_paths: &self.cinematic_paths,
            hierarchy_hidden_entities: &mut self.hierarchy_hidden_entities,
            imported_asset_cache: &mut self.imported_asset_cache,
            mesh_hull_points: &mut self.mesh_hull_points,
            mesh_buckets: &mut self.mesh_buckets,
            destruction_meshes: &mut self.hierarchy.destruction_meshes,
            fracture_runtime: &mut self.fracture_runtime,
            fracture_debris: &mut self.fracture_debris,
            mesh_asset_refs: &mut self.mesh_asset_refs,
            assets: &self.assets,
            net: &mut self.net,
            http_response: Arc::clone(&self.http_response),
            controller_entity: self.entity_sub_scripts.iter()
                .find(|(_, sub_script)| sub_script.is_controller)
                .map(|(entity, _)| *entity)
                .or(self.hierarchy.selected_entity),
            active_script_entity: None,
            controllers: &mut self.controllers,
            ui_canvas: &mut self.ui_canvas,
            last_ui_event_name: &self.last_ui_event_name,
            last_ui_event_checked: self.last_ui_event_checked,
            last_ui_event_value: self.last_ui_event_value,
            last_ui_event_kind: self.last_ui_event_kind,
            pointer_entity_slot: 0,
            pointer_world_position: Vec3::ZERO,
            pointer_distance: 0.0,
            pointer_is_enter: false,
            dt,
        };
        self.script_vm
            .execute(&self.node_canvas.compiled_script, EventKind::OnUiClick, &mut host);

        // UI elements currently have no scene-entity owner. Until ownership is
        // explicit in the UI model, UI events are intentionally main-VM events;
        // broadcasting them to unrelated entity scripts is incorrect.
    }

    fn package_icon_id(
        &mut self,
        ctx: &egui::Context,
        key: &'static str,
        bytes: &[u8],
    ) -> Option<egui::TextureId> {
        if !self.package_icon_textures.contains_key(key) {
            let decoded = image::load_from_memory(bytes).ok()?;
            let rgba = decoded.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let texture = ctx.load_texture(
                format!("package-platform-{key}"),
                color_image,
                egui::TextureOptions::LINEAR,
            );
            self.package_icon_textures.insert(key, texture);
        }
        self.package_icon_textures.get(key).map(egui::TextureHandle::id)
    }

    fn start_platform_package_build(&mut self, target: PackageTarget) {
        if self.package_build_running {
            return;
        }
        let project_json = if matches!(target, PackageTarget::Web | PackageTarget::Windows | PackageTarget::AndroidRuntime | PackageTarget::AndroidTv) {
            let doc = match self.capture_snapshot() { Ok(doc) => doc, Err(error) => { self.package_status = format!("Could not save project geometry assets: {error}"); return; } };
            match doc.to_json() { Ok(json)=>Some(json), Err(error)=>{self.package_status=format!("Could not serialize the open project for runtime packaging: {error}");return;} }
        } else { None };
        let options = PackageBuildOptions {
            web_project_json: if target == PackageTarget::Web { project_json.clone() } else { None },
            windows_project_json: if target == PackageTarget::Windows { project_json.clone() } else { None },
            android_runtime_project_json: if matches!(target, PackageTarget::AndroidRuntime | PackageTarget::AndroidTv) { project_json } else { None },
            android_runtime_assets: if matches!(target, PackageTarget::AndroidRuntime | PackageTarget::AndroidTv) {
                self.assets.entries.iter().filter_map(|entry| {
                    self.assets.read_bytes(&entry.rel_path).map(|bytes| (entry.rel_path.clone(), bytes.to_vec()))
                }).collect()
            } else { Vec::new() },
            windows_app_name: if self.package_windows_app_name.trim().is_empty() { "Voodoo Rust Runtime".into() } else { self.package_windows_app_name.trim().to_owned() },
            output_dir: match target {
                PackageTarget::Windows => self.package_windows_output.clone(),
                PackageTarget::Linux => self.package_linux_output.clone(),
                PackageTarget::MacOS => self.package_macos_output.clone(),
                PackageTarget::Android => self.package_android_output.clone(),
                PackageTarget::AndroidRuntime => self.package_android_runtime_output.clone(),
                PackageTarget::AndroidTv => self.package_android_tv_output.clone(),
                PackageTarget::Web => self.package_web_output.clone(),
                PackageTarget::WebEditor => self.package_web_editor_output.clone(),
                PackageTarget::SteamDeck => self.package_steamdeck_output.clone(),
                PackageTarget::RaspberryPi => self.package_raspberry_pi_output.clone(),
            },
            use_jolt: self.package_use_jolt,
            run_web_worker: target == PackageTarget::Web && self.package_use_jolt && self.package_run_web_worker,
            android_arm64: self.package_android_arm64,
            android_armv7: self.package_android_armv7,
            android_x86_64: self.package_android_x86_64,
            android_tv_abi_selection: self.package_android_tv_abi_selection,
            android_signing: self.package_android_signing && target == PackageTarget::Android,
            android_keystore_password: std::mem::take(&mut self.package_android_password),
        };
        if let Err(e) = package_path_status(&options.output_dir) {
            self.package_status = format!("Output path: {e}");
            return;
        }
        if matches!(target, PackageTarget::Android | PackageTarget::AndroidRuntime | PackageTarget::AndroidTv) {
            if let Err(e) = self.package_config.validate_ndk() {
                self.package_status = format!("Android NDK: {e}");
                return;
            }
        }
        if matches!(target, PackageTarget::Web | PackageTarget::WebEditor) {
            if let Err(e) = self.package_config.validate_emsdk() {
                self.package_status = format!("Emscripten SDK: {e}");
                return;
            }
        }
        if options.use_jolt {
            if let Err(e) = self.package_config.validate_jolt() {
                self.package_status = format!("Jolt Physics: {e}");
                return;
            }
        }
        if options.android_signing {
            let gradle_root = Path::new(self.package_config.android_gradle_project.trim());
            let keystore = Path::new(self.package_config.android_keystore_path.trim());
            if !gradle_root.is_absolute() || !gradle_root.join("app").is_dir() {
                self.package_status = "Android signing needs a valid absolute Gradle project path containing app/.".into();
                return;
            }
            if !keystore.is_file()
                || self.package_config.android_key_alias.trim().is_empty()
                || options.android_keystore_password.is_empty()
            {
                self.package_status = "Android signing needs an existing keystore file, key alias and password.".into();
                return;
            }
        }
        let config = self.package_config.clone();
        let (tx, rx) = mpsc::channel();
        self.package_build_target = Some(target);
        self.package_build_running = true;
        self.package_status = format!("Building {:?} package…", target);
        self.package_build_rx = Some(rx);
        std::thread::spawn(move || {
            let result = run_platform_package_build(target, options, config);
            let _ = tx.send(result);
        });
    }

    fn poll_platform_package_build(&mut self) {
        let result = self.package_build_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(message) = result {
            self.package_status = message;
            self.package_build_running = false;
            self.package_build_target = None;
            self.package_build_rx = None;
        }
    }

    fn start_adb_device_scan(&mut self) {
        if self.adb_task_running {
            return;
        }
        let config = self.package_config.clone();
        let (tx, rx) = mpsc::channel();
        self.adb_task_running = true;
        self.adb_status = "Checking USB-connected Android devices…".into();
        self.adb_task_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(AdbTaskResult::Devices(scan_android_devices(&config)));
        });
    }

    fn start_android_apk_deploy(&mut self, target: PackageTarget) {
        if self.adb_task_running || self.adb_selected_device.is_empty() {
            return;
        }
        let config = self.package_config.clone();
        let (output_dir, apk_file_name) = match target {
            PackageTarget::AndroidRuntime => (self.package_android_runtime_output.clone(), "voodoo-runtime-debug.apk"),
            PackageTarget::AndroidTv => (self.package_android_tv_output.clone(), "voodoo-android-tv-debug.apk"),
            _ => (self.package_android_output.clone(), "voodoo-debug.apk"),
        };
        let serial = self.adb_selected_device.clone();
        let (tx, rx) = mpsc::channel();
        self.adb_task_running = true;
        self.adb_status = format!("Installing APK on {serial}…");
        self.adb_task_rx = Some(rx);
        std::thread::spawn(move || {
            let result = deploy_android_apk(&config, &output_dir, apk_file_name, &serial);
            let _ = tx.send(AdbTaskResult::Deploy(result));
        });
    }

    fn poll_adb_task(&mut self) {
        let result = self.adb_task_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = result {
            self.adb_task_running = false;
            self.adb_task_rx = None;
            match result {
                AdbTaskResult::Devices(Ok(devices)) => {
                    if !devices.iter().any(|device| device.serial == self.adb_selected_device && device.state == "device") {
                        self.adb_selected_device.clear();
                    }
                    if self.adb_selected_device.is_empty() {
                        self.adb_selected_device = devices
                            .iter()
                            .find(|device| device.state == "device")
                            .map(|device| device.serial.clone())
                            .unwrap_or_default();
                    }
                    let authorized = devices.iter().filter(|device| device.state == "device").count();
                    self.adb_status = if devices.is_empty() {
                        "No devices found. Check USB debugging and the USB cable.".into()
                    } else {
                        format!("Found {} device(s), {authorized} authorized and ready.", devices.len())
                    };
                    self.adb_devices = devices;
                }
                AdbTaskResult::Devices(Err(error)) | AdbTaskResult::Deploy(Err(error)) => {
                    self.adb_status = error;
                }
                AdbTaskResult::Deploy(Ok(message)) => {
                    self.adb_status = message;
                }
            }
        }
    }

    /// Launch the newest packaged Windows runtime as a second local multiplayer client.
    /// Missing packages/windows executables are intentionally a silent no-op.
    fn run_standalone_client(&mut self) {
        #[cfg(windows)]
        {
            let package_dir = package_workspace_root().join("packages").join("windows");
            let newest_exe = std::fs::read_dir(&package_dir)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let path = entry.path();
                    let is_exe = path.is_file()
                        && path.extension()
                            .and_then(|extension| extension.to_str())
                            .map(|extension| extension.eq_ignore_ascii_case("exe"))
                            .unwrap_or(false);
                    if !is_exe {
                        return None;
                    }
                    let modified = entry.metadata().ok()?.modified().ok()?;
                    Some((modified, path))
                })
                .max_by_key(|(modified, _)| *modified)
                .map(|(_, path)| path);

            if let Some(executable) = newest_exe {
                let _ = Command::new(&executable)
                    .current_dir(&package_dir)
                    .spawn();
            }
        }
    }

    fn start_dedicated_server(&mut self) {
        if self.dedicated_server.is_some() {
            return;
        }

        #[cfg(target_arch = "wasm32")]
        {
            self.dedicated_server_status =
                "Dedicated server is available in the desktop editor only".into();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let workspace = package_workspace_root();
            let mut command = Command::new("cargo");
            command
                .current_dir(&workspace)
                .args(["run", "-p", "voodoo-signaling", "--release"]);

            // Keep the dedicated server in its own visible terminal on Windows.
            // Cargo performs the release build and then runs voodoo-signaling.
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
                command.creation_flags(CREATE_NEW_CONSOLE);
            }
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                // Give Cargo and the signaling child a dedicated process group,
                // allowing Stop to terminate both instead of orphaning the server.
                command.process_group(0);
            }

            match command.spawn() {
                Ok(child) => {
                    self.dedicated_server = Some(child);
                    self.dedicated_server_status =
                        "Building and starting: cargo run -p voodoo-signaling --release".into();
                }
                Err(error) => {
                    self.dedicated_server_status =
                        format!("Could not start dedicated server build: {error}");
                }
            }
        }
    }

    fn stop_dedicated_server(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(mut child) = self.dedicated_server.take() {
                self.dedicated_server_status = "Stopping…".into();
                #[cfg(windows)]
                let kill_result = {
                    // cargo run owns the signaling executable; terminate the full
                    // process tree so Stop cannot leave the server orphaned.
                    let tree_status = Command::new("taskkill")
                        .args(["/PID", &child.id().to_string(), "/T", "/F"])
                        .status();
                    if tree_status.map(|status| status.success()).unwrap_or(false) {
                        Ok(())
                    } else {
                        child.kill()
                    }
                };
                #[cfg(unix)]
                let kill_result = {
                    let group_status = Command::new("kill")
                        .args(["-TERM", &format!("-{}", child.id())])
                        .status();
                    if group_status.map(|status| status.success()).unwrap_or(false) {
                        Ok(())
                    } else {
                        child.kill()
                    }
                };
                #[cfg(not(any(windows, unix)))]
                let kill_result = child.kill();

                self.dedicated_server_status = match kill_result.and_then(|()| child.wait()) {
                    Ok(status) => format!("Stopped ({status})"),
                    Err(error) => format!("Could not stop server: {error}"),
                };
            } else {
                self.dedicated_server_status = "Inactive".into();
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.dedicated_server_status = "Dedicated server is available in the desktop editor only".into();
        }
    }

    fn poll_dedicated_server(&mut self) {
        match self.dedicated_server.as_mut().map(Child::try_wait) {
            Some(Ok(Some(status))) => {
                self.dedicated_server = None;
                self.dedicated_server_status = format!("Inactive · server exited ({status})");
            }
            Some(Ok(None)) => {
                self.dedicated_server_status = "Build / server process active".into()
            },
            Some(Err(error)) => self.dedicated_server_status = format!("Status unavailable: {error}"),
            None => {}
        }
    }

    pub fn is_pointer_over_ui(&self) -> bool {
        self.egui_ctx.is_pointer_over_area()
            || self.egui_ctx.wants_pointer_input()
            || self.egui_ctx.is_using_pointer()
            || self.gizmo.is_interacting()
    }

    pub fn window_title(&self) -> String {
        self.project.window_title()
    }

    fn spawn_soft_body_entity(&mut self, rhi: &mut dyn RhiDevice, kind: SoftBodyKind) {
        let mut geometry = match kind {
            SoftBodyKind::Cloth => {
                let mut plane = create_plane(2.2, 16);
                for vertex in &mut plane.vertices {
                    let x = vertex.position[0];
                    let z = vertex.position[2];
                    vertex.position = [x, -z, 0.0];
                    vertex.normal = [0.0, 0.0, 1.0];
                }
                plane
            }
            SoftBodyKind::VolumetricGel => create_subdivided_box(Vec3::splat(0.75), 6),
        };
        geometry.bounds.radius *= 1.25;
        let mesh = self.renderer.geometry.push_geometry(&geometry);
        self.mesh_hull_points.insert(mesh, geometry.vertices.iter().map(|vertex| vertex.position).collect());
        self.mesh_buckets.insert(mesh, geometry.clone());
        let (name, color, position) = match kind {
            SoftBodyKind::Cloth => ("ClothBanner", [0.92, 0.68, 0.22, 1.0], Vec3::new(0.0, 3.2, 0.0)),
            SoftBodyKind::VolumetricGel => ("SoftBodyCube", [0.16, 0.82, 0.92, 1.0], Vec3::new(0.0, 4.0, 0.0)),
        };
        let material = self.renderer.push_material(rhi, &PbrMaterialAsset {
            name: format!("{name}_Material"),
            base_color: color,
            metallic: 0.12,
            roughness: 0.34,
            emissive: [0.0; 3],
            ior: 1.45,
            transmission: 0.12,
        });
        let entity = self.scene.spawn_entity(name, Transform::from_position(position), None);
        self.scene.attach_mesh(entity, mesh, material, geometry.bounds);
        self.entity_primitives.insert(entity, SavedPrimitiveKind::SceneEntity);
        self.hierarchy.selected_entity = Some(entity);
        let mut settings = SoftBodySettings::default();
        settings.kind = kind;
        if kind == SoftBodyKind::Cloth {
            settings.pin_top_corners = true;
            settings.corner_span_ratio = 0.8;
        } else {
            settings.volume_stiffness = 0.24;
        }
        self.attach_soft_body_to_entity(entity, settings);
    }

    fn attach_soft_body_to_entity(&mut self, entity: EntityId, settings: SoftBodySettings) {
        self.scene.transforms.propagate();
        let Some(current_mesh) = self.scene.instances.iter()
            .find(|instance| instance.entity == entity)
            .map(|instance| instance.mesh)
        else {
            self.project.status_message = "XPBD requires a mesh entity.".into();
            return;
        };
        let mesh = self.soft_bodies.source_mesh(entity).unwrap_or(current_mesh);
        let Some(geometry) = self.mesh_buckets.get(&mesh).cloned() else {
            self.project.status_message = "The selected mesh has no editable geometry data.".into();
            return;
        };
        let world = self.scene.transforms.world(entity).unwrap_or(Mat4::IDENTITY);
        match self.soft_bodies.attach(
            &mut self.scene,
            &mut self.renderer,
            entity,
            mesh,
            &geometry,
            world,
            settings.clone(),
        ) {
            Ok(dynamic_mesh) => {
                // Keep editor-side geometry metadata aligned with the private GPU mesh.
                self.mesh_buckets.insert(dynamic_mesh, geometry.clone());
                if let Some(points) = self.mesh_hull_points.get(&mesh).cloned() {
                    self.mesh_hull_points.insert(dynamic_mesh, points);
                }
                if let Some(reference) = self.mesh_asset_refs.get(&mesh).cloned() {
                    self.mesh_asset_refs.insert(dynamic_mesh, reference);
                }
                self.hierarchy.soft_body_settings.insert(entity, settings);
                self.project.dirty = true;
                self.has_uncommitted_edit = true;
                self.project.status_message = "XPBD component attached with an isolated mesh. Press Play to simulate.".into();
            }
            Err(error) => {
                self.project.status_message = format!("Could not attach XPBD component: {error}");
            }
        }
    }

    pub fn new_blank(rhi: &mut dyn RhiDevice) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let dedicated_server_status = "Inactive".to_string();
        #[cfg(target_arch = "wasm32")]
        let dedicated_server_status =
            "Dedicated server is available in the desktop editor only".to_string();

        let appearance = load_editor_appearance();
        let egui_ctx = egui::Context::default();
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = egui::Color32::from_rgb(24, 27, 35);
        visuals.panel_fill = egui::Color32::from_rgb(21, 24, 31);
        visuals.faint_bg_color = egui::Color32::from_rgb(30, 35, 45);
        visuals.extreme_bg_color = egui::Color32::from_rgb(14, 16, 22);
        visuals.window_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(68, 78, 100));
        visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(28, 32, 42);
        visuals.widgets.noninteractive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(225, 230, 240));
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(36, 42, 54);
        visuals.widgets.inactive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(225, 230, 240));
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(50, 60, 78);
        visuals.widgets.hovered.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(245, 248, 255));
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(62, 76, 102);
        visuals.widgets.active.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(255, 255, 255));
        visuals.override_text_color = Some(egui::Color32::from_rgb(232, 236, 244));
        egui_ctx.set_visuals(visuals);

        let app = Self {
            scene: Scene::new(),
            physics: PhysicsWorld::new(Vec3::new(0.0, -9.81, 0.0)),
            renderer: VoodooRenderer::new(rhi),
            #[cfg(target_os = "windows")]
            video_playback: None,
            #[cfg(target_os = "windows")]
            active_video_asset: None,
            #[cfg(target_os = "windows")]
            video_first_frame_uploaded: false,
            #[cfg(target_os = "windows")]
            active_video_materials: Vec::new(),
            egui_ctx,
            egui_renderer: EguiRhiRenderer::new(rhi),
            script_vm: ScriptVm::new(),
            http_response: Arc::new(Mutex::new(HttpResponseState::default())),
            node_canvas: NodeCanvasState::default(),
            hierarchy: HierarchyUiState::default(),
            ui_canvas: UiCanvas::default(),
            assets_panel: AssetsPanelState::default(),
            gizmo: GizmoState::default(),
            project: ProjectState::default(),
            assets: AssetRegistry::new(),
            mesh_hull_points: HashMap::new(),
            mesh_buckets: HashMap::new(),
            mesh_asset_refs: HashMap::new(),
            entity_primitives: HashMap::new(),
            entity_physics_desc: HashMap::new(),
            soft_bodies: SoftBodyRuntimeSystem::default(),
            entity_fluid_settings: HashMap::new(),
            fluid_runtime: voodoo_runtime::FluidRuntimeSystem::default(),
            fracture_runtime: FractureRuntimeSystem::default(),
            fracture_debris: FractureDebrisSystem::default(),
            projectile_runtime: ProjectileRuntime::default(),
            net: NetworkSession::new(),
            imported_animations: Vec::new(),
            character_rigs: Vec::new(),
            character_editor: CharacterEditorState::default(),
            cinematic_paths: Vec::new(),
            projectile_assets: vec![SavedProjectileAsset::default()],
            active_cinematic_path_id: 0,
            next_cinematic_path_id: 1,
            hierarchy_hidden_entities: HashSet::new(),
            keys: KeyboardState::default(),
            editor_camera: EditorCameraState::default(),
            controllers: ControllerRuntime::default(),
            show_controller_editor: false,
            controller_editor_kind: ControllerKind::Orbit,
            show_cinematic_path_popup: false,
            ai_node_window: AiNodeWindowState::default(),
            cinematic_preview_previous_controller: None,
            show_panels: true,
            show_hierarchy: true,
            show_render_panel: true,
            show_node_canvas: false,
            node_canvas_fullscreen: false,
            node_canvas_panel_height: 285.0,
            show_assets_panel: true,
            output_panel_open: true,
            output_search: String::new(),
            output_level: log::LevelFilter::Trace,
            show_about_popup: false,
            show_render_info_popup: false,
            show_package_popup: false,
            show_customize_editor_popup: false,
            editor_theme: appearance.theme.clone(),
            editor_font: appearance.font.clone(),
            editor_font_size: appearance.font_size.clamp(9.0, 32.0),
            editor_accent_rgb: appearance.accent_rgb,
            should_exit: false,
            package_output_dir: "packages".into(),
            package_include_assets: true,
            package_status: String::new(),
            dedicated_server_status,
            dedicated_server: None,
            package_config: PackageConfig::load(),
            show_package_config_popup: false,
            package_target_popup: None,
            package_windows_output: "packages/windows".into(),
            package_windows_app_name: "Voodoo Rust Runtime".into(),
            package_linux_output: "packages/linux".into(),
            package_macos_output: "packages/macos".into(),
            package_android_output: "packages/android-build".into(),
            package_android_runtime_output: "packages/android-runtime-build".into(),
            package_web_output: "packages/web".into(),
            package_web_editor_output: "packages/web-editor".into(),
            package_steamdeck_output: "packages/steamdeck".into(),
            package_android_tv_output: "packages/android-tv".into(),
            package_raspberry_pi_output: "packages/raspberry-pi".into(),
            can_build_linux: PackageTarget::Linux.is_supported_on_host(),
            linux_toolchain_status: linux_package_toolchain_status()
                .map(|()| "Linux packaging toolchain ready.".to_owned())
                .unwrap_or_else(|error| error),
            can_build_macos: PackageTarget::MacOS.is_supported_on_host(),
            package_icon_textures: HashMap::new(),
            package_use_jolt: false,
            package_run_web_worker: false,
            package_android_arm64: true,
            package_android_armv7: false,
            package_android_x86_64: true,
            package_android_tv_abi_selection: 0,
            package_android_signing: false,
            package_android_password: String::new(),
            package_build_running: false,
            package_build_target: None,
            package_build_rx: None,
            pending_package_build: None,
            adb_devices: Vec::new(),
            adb_selected_device: String::new(),
            adb_status: "Connect an Android device with USB debugging enabled, then check devices.".into(),
            adb_task_running: false,
            adb_task_rx: None,
            entity_clipboard: None,
            entity_clipboard_paste_count: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            undo_baseline: None,
            has_uncommitted_edit: false,
            pending_undo: false,
            pending_redo: false,
            pending_build_package: false,
            pending_asset_action: AssetsPanelAction::None,
            on_start_dispatched: false,
            script_runtime_baseline: None,
            script_runtime_transform_baseline: None,
            script_runtime_light_baseline: None,
            script_runtime_probe_baseline: None,
            pointer_pos: None,
            last_hovered: None,
            pending_ui_events: Vec::new(),
            ui_abs_rects_scratch: HashMap::with_capacity(16),
            last_ui_event_name: String::new(),
            last_ui_event_checked: false,
            last_ui_event_value: 0.0,
            last_ui_event_kind: 0,
            pending_new_project: false,
            pending_save_project: false,
            pending_load_path: None,
            pending_delete_project: None,
            subscript_window: SubScriptWindowState::default(),
            entity_sub_scripts: HashMap::new(),
            entity_compiled_sub_scripts: HashMap::new(),
            entity_sub_script_vms: HashMap::new(),
            sub_scripts_dispatched_loaded: std::collections::HashSet::new(),
            sub_script_id_scratch: Vec::with_capacity(16),
            collision_events_scratch: Vec::with_capacity(64),
            imported_asset_cache: HashMap::new(),
            tick_hook: None,
            gpu_tick_hook: None,
            gpu_compute_hook: None,
            hud_hook: None,
        };
        apply_editor_appearance(
            &app.egui_ctx,
            &app.editor_theme,
            &app.editor_font,
            app.editor_font_size,
            app.editor_accent_rgb,
        );
        app
    }

    pub fn new(rhi: &mut dyn RhiDevice) -> Self {
        let mut app = Self::new_blank(rhi);

        let sphere_b = create_pbr_sphere(1.25, 32, 48);
        let box_b = create_box(Vec3::splat(0.75));
        let floor_b = create_plane(28.0, 16);

        let sphere_mesh = app.renderer.geometry.push_geometry(&sphere_b);
        let box_mesh = app.renderer.geometry.push_geometry(&box_b);
        let floor_mesh = app.renderer.geometry.push_geometry(&floor_b);

        app.mesh_hull_points.insert(
            sphere_mesh,
            sphere_b.vertices.iter().map(|v| v.position).collect(),
        );
        app.mesh_hull_points.insert(
            box_mesh,
            box_b.vertices.iter().map(|v| v.position).collect(),
        );
        app.mesh_hull_points.insert(
            floor_mesh,
            floor_b.vertices.iter().map(|v| v.position).collect(),
        );
        app.mesh_buckets.insert(sphere_mesh, sphere_b.clone());
        app.mesh_buckets.insert(box_mesh, box_b.clone());
        app.mesh_buckets.insert(floor_mesh, floor_b.clone());

        let chrome_mat = app.renderer.push_material(
            rhi,
            &PbrMaterialAsset {
                name: "PolishedChrome".into(),
                base_color: [0.88, 0.92, 0.98, 1.0],
                metallic: 0.95,
                roughness: 0.12,
                emissive: [0.0; 3],
                ior: 1.5,
                transmission: 0.0,
            },
        );
        let gold_mat = app.renderer.push_material(
            rhi,
            &PbrMaterialAsset {
                name: "BrushedGold".into(),
                base_color: [0.96, 0.76, 0.34, 1.0],
                metallic: 0.9,
                roughness: 0.24,
                emissive: [0.05, 0.02, 0.0],
                ior: 1.5,
                transmission: 0.0,
            },
        );
        let stone_mat = app.renderer.push_material(
            rhi,
            &PbrMaterialAsset {
                name: "DarkBasalt".into(),
                base_color: [0.16, 0.18, 0.22, 1.0],
                metallic: 0.08,
                roughness: 0.42,
                emissive: [0.0; 3],
                ior: 1.5,
                transmission: 0.0,
            },
        );

        let hero_tr = Transform::from_position(Vec3::new(0.0, 3.2, 0.0));
        let hero = app.scene.spawn_entity("HeroSphere", hero_tr, None);
        app.scene
            .attach_mesh(hero, sphere_mesh, chrome_mat, sphere_b.bounds);
        let hero_body = BodyDesc {
            shape: BodyShape::Sphere { radius: 1.25 },
            motion: MotionType::Dynamic,
            mass: 5.0,
            restitution: 0.65,
        };
        app.physics.add_body(hero, hero_tr, hero_body.clone());
        app.entity_primitives.insert(hero, SavedPrimitiveKind::Sphere);
        app.entity_physics_desc.insert(hero, hero_body);

        for i in 0..4 {
            let angle = i as f32 * std::f32::consts::FRAC_PI_2;
            let tr = Transform::from_position(Vec3::new(
                angle.cos() * 4.5,
                2.5 + i as f32,
                angle.sin() * 4.5,
            ));
            let cube = app.scene.spawn_entity(format!("Monolith_{i}"), tr, None);
            app.scene
                .attach_mesh(cube, box_mesh, gold_mat, box_b.bounds);
            let cube_body = BodyDesc {
                shape: BodyShape::Box {
                    half_extents: Vec3::splat(0.75),
                },
                motion: MotionType::Dynamic,
                mass: 2.0,
                restitution: 0.45,
            };
            app.physics.add_body(cube, tr, cube_body.clone());
            app.entity_primitives.insert(cube, SavedPrimitiveKind::Box);
            app.entity_physics_desc.insert(cube, cube_body);
            let cube_script = SubScriptData::new(&format!("Monolith_{i}"), false);
            if let Ok(program) = compile_visual_script(&cube_script.graph) {
                app.entity_compiled_sub_scripts.insert(cube, program);
                app.entity_sub_script_vms.insert(cube, ScriptVm::new());
            }
            app.entity_sub_scripts.insert(cube, cube_script);
        }

        let ground_tr = Transform::from_position(Vec3::new(0.0, -0.2, 0.0));
        let ground = app.scene.spawn_entity("GroundStage", ground_tr, None);
        app.scene
            .attach_mesh(ground, floor_mesh, stone_mat, floor_b.bounds);
        let ground_body = BodyDesc {
            shape: BodyShape::Box {
                half_extents: Vec3::new(14.0, 0.2, 14.0),
            },
            motion: MotionType::Static,
            mass: 0.0,
            restitution: 0.0,
        };
        app.physics.add_body(ground, ground_tr, ground_body.clone());
        app.entity_physics_desc.insert(ground, ground_body);
        app.entity_primitives.insert(ground, SavedPrimitiveKind::Plane);

        let water_eid = app.scene.spawn_water_plane(WaterPlaneData::default());
        app.entity_primitives
            .insert(water_eid, SavedPrimitiveKind::PlanarWater);

        app.scene.lights.clear();
        let sun_eid = app.scene.spawn_light("SunLight", LightData::default());
        app.entity_primitives
            .insert(sun_eid, SavedPrimitiveKind::Light);

        app.hierarchy.selected_entity = Some(hero);
        app.undo_baseline = app.capture_snapshot().ok();

        #[cfg(not(target_arch = "wasm32"))]
        {
            let default_project = package_workspace_root()
                .join("projects")
                .join("voodoo_example_1.voodoo.json");
            if default_project.is_file() {
                if let Some(path) = default_project.to_str() {
                    app.load_project_from_path(rhi, path);
                }
            }
        }

        app
    }

    pub fn import_glb(&mut self, rhi: &mut dyn RhiDevice, bytes: &[u8]) {
        let Ok(imported) = load_glb_bytes(bytes) else {
            return;
        };
        self.import_scene_import(rhi, imported);
    }

    pub fn import_obj(&mut self, rhi: &mut dyn RhiDevice, bytes: &[u8]) {
        let Ok(imported) = load_obj_bytes(bytes) else {
            return;
        };
        self.import_scene_import(rhi, imported);
    }

    pub fn import_ply(&mut self, rhi: &mut dyn RhiDevice, bytes: &[u8]) {
        let Ok(imported) = load_ply_bytes(bytes) else {
            return;
        };
        self.import_scene_import(rhi, imported);
    }

    pub fn import_scene_import(&mut self, rhi: &mut dyn RhiDevice, imported: SceneImport) {
        let mat_ids: Vec<_> = imported
            .materials
            .iter()
            .map(|m| self.renderer.push_material(rhi, m))
            .collect();
        let mesh_ids: Vec<_> = imported
            .meshes
            .iter()
            .map(|m| {
                let id = self.renderer.geometry.push_geometry(&m.geometry);
                self.mesh_hull_points.insert(
                    id,
                    m.geometry.vertices.iter().map(|v| v.position).collect(),
                );
                self.mesh_buckets.insert(id, m.geometry.clone());
                id
            })
            .collect();
        let splat_ids: Vec<_> = imported
            .splats
            .iter()
            .map(|s| self.renderer.splats.push_cloud(&s.splats, s.bounds))
            .collect();

        let mut node_entities: Vec<Option<EntityId>> = vec![None; imported.nodes.len()];
        for (idx, node) in imported.nodes.iter().enumerate() {
            let parent_eid = node
                .parent
                .and_then(|p| node_entities.get(p).copied().flatten());
            let eid = self.scene.spawn_entity(&node.name, node.transform, parent_eid);
            node_entities[idx] = Some(eid);
            for &mi in &node.mesh_indices {
                let mesh_id = mesh_ids[mi];
                let mat_id = mat_ids[imported.meshes[mi].material_index.min(mat_ids.len() - 1)];
                let bounds = imported.meshes[mi].geometry.bounds;
                self.scene.attach_mesh(eid, mesh_id, mat_id, bounds);
            }
            for &si in &node.splat_indices {
                let splat_id = splat_ids[si];
                let bounds = imported.splats[si].bounds;
                self.scene.attach_splat(eid, splat_id, bounds);
            }
        }
        for (idx, node) in imported.nodes.iter().enumerate() {
            if node.parent.is_some() {
                if let Some(Some(eid)) = node_entities.get(idx) {
                    self.hierarchy_hidden_entities.insert(*eid);
                }
            }
        }
        let resolved_entities: Vec<EntityId> = node_entities
            .iter()
            .map(|e| e.unwrap_or_default())
            .collect();
        for (idx, l) in imported.lights.into_iter().enumerate() {
            let eid = self.scene.spawn_light(format!("Light_{idx}"), l);
            self.entity_primitives
                .insert(eid, SavedPrimitiveKind::Light);
        }
        for clip in imported.animations {
            self.imported_animations
                .push((clip, resolved_entities.clone(), true, 0.0, 1.0, 0.0, true));
        }
    }

    pub fn update_and_render(
        &mut self,
        rhi: &mut dyn RhiDevice,
        dt: f32,
        raw_input: egui::RawInput,
    ) -> egui::PlatformOutput {
        let mut primary_clicked = false;
        let mut editor_zoom_delta = 0.0_f32;
        for event in &raw_input.events {
            match event {
                egui::Event::MouseWheel { unit, delta, .. } => {
                    editor_zoom_delta += match unit {
                        egui::MouseWheelUnit::Line => delta.y * 0.8,
                        egui::MouseWheelUnit::Point => delta.y * 0.01,
                        egui::MouseWheelUnit::Page => delta.y * 5.0,
                    };
                }
                egui::Event::PointerMoved(pos) => self.pointer_pos = Some(*pos),
                egui::Event::PointerGone => self.pointer_pos = None,
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => {
                    self.pointer_pos = Some(*pos);
                    primary_clicked = true;
                }
                _ => {}
            }
        }
        #[cfg(target_os = "windows")]
        self.poll_video_frame(rhi);
        self.scene.time_sec += dt.max(0.0);
        self.poll_platform_package_build();
        self.poll_adb_task();
        self.poll_dedicated_server();
        if let Some(mut hook) = self.tick_hook.take() {
            hook(self, dt);
            self.tick_hook = Some(hook);
        }
        if let Some(mut ghook) = self.gpu_tick_hook.take() {
            ghook(self, rhi, dt);
            self.gpu_tick_hook = Some(ghook);
        }

        // Advance any imported .glb animation clips
        for (clip, node_entities, looping, started_at, speed, paused_elapsed, playing) in &self.imported_animations {
            if *playing {
                let elapsed = *paused_elapsed
                    + (self.scene.time_sec - *started_at).max(0.0) * *speed;
                clip.sample_with_looping(
                    elapsed,
                    &mut self.scene.transforms,
                    node_entities,
                    *looping,
                );
            }
        }

        // Physics simulation is a runtime operation: keep all bodies registered
        // while editing, but only advance the world while the VM is in Play mode.
        if self.node_canvas.script_running {
            self.physics.step_and_sync_into(
                dt,
                &mut self.scene.transforms,
                &mut self.collision_events_scratch,
            );
            self.fracture_debris.step(&mut self.scene, dt);
        } else {
            self.collision_events_scratch.clear();
        }
        let incoming_net = self.net.poll_packets();
        {
            let (scene, physics, renderer) =
                (&mut self.scene, &mut self.physics, &mut self.renderer);
            voodoo_runtime::apply_replication_packets(
                scene,
                physics,
                &incoming_net,
                |material_id, base_color, metallic, roughness, emissive| {
                    renderer.update_material(
                        rhi,
                        material_id,
                        base_color,
                        metallic,
                        roughness,
                        emissive,
                    );
                },
            );
        }

        if self.node_canvas.script_running {
            self.projectile_runtime.sync_configuration(&self.hierarchy.projectile_launchers, &self.projectile_assets);
            let mut host = AppScriptHost {
                scene: &mut self.scene,
                physics: &mut self.physics,
                renderer: &mut self.renderer,
                rhi,
                entity_fluid_settings: &mut self.entity_fluid_settings,
                fluid_runtime: &mut self.fluid_runtime,
                projectiles: &mut self.projectile_runtime,
                projectile_launchers: &mut self.hierarchy.projectile_launchers,
                imported_animations: &mut self.imported_animations,
                cinematic_paths: &self.cinematic_paths,
                hierarchy_hidden_entities: &mut self.hierarchy_hidden_entities,
                imported_asset_cache: &mut self.imported_asset_cache,
                mesh_hull_points: &mut self.mesh_hull_points,
                mesh_buckets: &mut self.mesh_buckets,
                destruction_meshes: &mut self.hierarchy.destruction_meshes,
                fracture_runtime: &mut self.fracture_runtime,
                fracture_debris: &mut self.fracture_debris,
                mesh_asset_refs: &mut self.mesh_asset_refs,
                assets: &self.assets,
                net: &mut self.net,
                http_response: Arc::clone(&self.http_response),
                controller_entity: self.entity_sub_scripts.iter()
                    .find(|(_, sub_script)| sub_script.is_controller)
                    .map(|(entity, _)| *entity)
                    .or(self.hierarchy.selected_entity),
                active_script_entity: None,
                controllers: &mut self.controllers,
                ui_canvas: &mut self.ui_canvas,
                last_ui_event_name: &self.last_ui_event_name,
                last_ui_event_checked: self.last_ui_event_checked,
                last_ui_event_value: self.last_ui_event_value,
                last_ui_event_kind: self.last_ui_event_kind,
                pointer_entity_slot: 0,
                pointer_world_position: Vec3::ZERO,
                pointer_distance: 0.0,
                pointer_is_enter: false,
                dt,
            };
            execute_main_script_frame(
                &mut self.script_vm,
                &self.node_canvas.compiled_script,
                &mut self.on_start_dispatched,
                !self.collision_events_scratch.is_empty(),
                !incoming_net.is_empty(),
                &mut host,
            );

            // Keep entity filtering in the editor adapter because it owns the live Scene.
            // Collect after main-script events so entities spawned this frame are included.
            self.sub_script_id_scratch.clear();
            for &eid in self.entity_compiled_sub_scripts.keys() {
                if host.scene.entities.contains_key(eid) {
                    self.sub_script_id_scratch.push(eid);
                }
            }
            self.sub_script_id_scratch.sort_unstable();
            self.sub_script_id_scratch.dedup();

            let mut collision_entities = Vec::with_capacity(self.collision_events_scratch.len() * 2);
            for collision in &self.collision_events_scratch {
                collision_entities.push(collision.entity_a);
                collision_entities.push(collision.entity_b);
            }
            collision_entities.sort_unstable();
            collision_entities.dedup();

            let mut net_entities = Vec::new();
            for packet in &incoming_net {
                let slot = match packet {
                    ReplicationPacket::TransformSnapshot { entity_slot, .. }
                    | ReplicationPacket::PositionSync { entity_slot, .. }
                    | ReplicationPacket::RotationSync { entity_slot, .. }
                    | ReplicationPacket::ScaleSync { entity_slot, .. }
                    | ReplicationPacket::VertexAnimSync { entity_slot, .. }
                    | ReplicationPacket::SpriteAnimSync { entity_slot, .. }
                    | ReplicationPacket::MaterialSync { entity_slot, .. }
                    | ReplicationPacket::ApplyImpulseRpc { entity_slot, .. } => *entity_slot as usize,
                };
                if slot < host.scene.transforms.len() {
                    net_entities.push(host.scene.transforms.entity_at_slot(slot));
                }
            }
            net_entities.sort_unstable();
            net_entities.dedup();

            execute_sub_script_frame(
                &self.entity_compiled_sub_scripts,
                &mut self.entity_sub_script_vms,
                &mut self.sub_scripts_dispatched_loaded,
                &self.sub_script_id_scratch,
                &collision_entities,
                &net_entities,
                &mut host,
            );
        }
        self.scene.update_transforms(dt);
        if self.node_canvas.script_running {
            let _ = self.projectile_runtime.update(
                dt,
                &self.collision_events_scratch,
                &mut self.scene,
                &mut self.physics,
            );
            self.soft_bodies.step(dt, &self.scene, &mut self.renderer, rhi);
        }

        // 1b. Emit dirty per-channel deltas for synced network entities
        for (slot_u32, _) in self.net.tracked_slots() {
            let slot = slot_u32 as usize;
            if slot >= self.scene.transforms.len() {
                continue;
            }
            let eid = self.scene.transforms.entity_at_slot(slot);
            let Some(tr) = self.scene.transforms.local(eid) else {
                continue;
            };
            let inst_opt = self.scene.instances.iter().find(|i| i.entity == eid);
            let anim = inst_opt.map(|i| {
                (
                    i.vertex_anim.mode as u32,
                    i.vertex_anim.speed,
                    i.vertex_anim.amplitude,
                    i.vertex_anim.frequency,
                    i.vertex_anim.morph_weight,
                )
            });
            let sprite = inst_opt.map(|i| {
                (
                    i.sprite.enabled,
                    i.sprite.start_frame,
                    i.sprite.frame_count,
                    i.sprite.fps,
                    i.sprite.flip_x,
                )
            });
            let material = inst_opt.and_then(|i| self.renderer.material_snapshot(i.material));
            self.net.emit_tracked_deltas(
                slot_u32,
                dt,
                tr.translation.to_array(),
                tr.rotation.to_array(),
                tr.scale.to_array(),
                anim,
                sprite,
                material,
            );
        }

        // The FPS character is physics-owned: create it lazily on activation and
        // destroy it immediately when another camera controller becomes active.
        if (self.controllers.active != ControllerKind::FirstPerson
            || !self.node_canvas.script_running)
            && self.physics.has_character()
        {
            self.physics.destroy_character();
        }

        // 2. Camera ownership: editor navigation is independent from the Play VM.
        // While stopped, only EditorCameraState can move the viewport camera; player
        // controller state remains untouched and is restored automatically on Play.
        let (w, h) = rhi.surface_size();
        self.scene.camera.aspect = w as f32 / h.max(1) as f32;
        if !self.node_canvas.script_running && self.cinematic_preview_previous_controller.is_none() {
            self.editor_camera.move_by_keys(dt, &self.keys);
            self.scene.camera.projection = ProjectionMode::Perspective;
            self.scene.camera.position = self.editor_camera.position;
            self.scene.camera.forward = self.editor_camera.forward();
            self.scene.camera.up = Vec3::Y;
        } else {
            match self.controllers.active {
            ControllerKind::Orbit => {
                self.scene.camera.projection = ProjectionMode::Perspective;
                let dir = Vec3::new(self.controllers.orbit.pitch.cos() * self.controllers.orbit.yaw.sin(), self.controllers.orbit.pitch.sin(),
                    self.controllers.orbit.pitch.cos() * self.controllers.orbit.yaw.cos()).normalize();
                self.scene.camera.position = self.controllers.orbit.target - dir * self.controllers.orbit.distance;
                self.scene.camera.forward = dir;
            }
            ControllerKind::FirstPerson => {
                self.scene.camera.projection = ProjectionMode::Perspective;
                if self.node_canvas.script_running {
                    if !self.physics.has_character() {
                        let _ = self.physics.create_character(
                            self.controllers.fps.feet_pos,
                            self.controllers.fps.radius,
                            0.55, // 1.8 m total height with a 0.35 m capsule radius.
                        );
                    }
                    self.controllers.fps.step(dt, self.controllers.orbit.yaw, &self.keys);
                }
                if self.node_canvas.script_running {
                    if let Some(character) = self.physics.move_character(self.controllers.fps.vel, dt) {
                        self.controllers.fps.feet_pos = character.position;
                        self.controllers.fps.vel = character.velocity;
                        self.controllers.fps.grounded = character.grounded;
                    }

                    // Keep the scene's player/controller entity attached to the physics-owned
                    // FPS character. The camera is only the eye; the entity root is the body.
                    // Resolve the same controller entity used by third-person mode, falling
                    // back to the current hierarchy selection for simple editor scenes.
                    if let Some(player_eid) = self
                        .entity_sub_scripts
                        .iter()
                        .find(|(_, script)| script.is_controller)
                        .map(|(eid, _)| *eid)
                        .or(self.hierarchy.selected_entity)
                    {
                        // Parent world matrices must be current before converting the
                        // character's world-space feet position into the player's local space.
                        self.scene.transforms.propagate();
                        let feet_world = self.controllers.fps.feet_pos;
                        let feet_local = self
                            .scene
                            .transforms
                            .parent(player_eid)
                            .and_then(|parent| self.scene.transforms.world(parent))
                            .map(|parent_world| {
                                parent_world.inverse().transform_point3(feet_world)
                            })
                            .unwrap_or(feet_world);
                        if let Some(mut player_transform) =
                            self.scene.transforms.local(player_eid)
                        {
                            player_transform.translation = feet_local;
                            self.scene
                                .transforms
                                .set_local(player_eid, player_transform);
                            // Propagate immediately so every child of the player root follows
                            // this frame's collision-resolved character position.
                            self.scene.transforms.propagate();
                        }
                    }
                    self.controllers.fps.update_bob(dt);
                }
                let dir = Vec3::new(self.controllers.orbit.pitch.cos() * self.controllers.orbit.yaw.sin(), self.controllers.orbit.pitch.sin(),
                    self.controllers.orbit.pitch.cos() * self.controllers.orbit.yaw.cos()).normalize();
                self.scene.camera.position = self.controllers.fps.eye_position();
                self.scene.camera.forward = dir;
            }
            ControllerKind::ThirdPerson => {
                self.scene.camera.projection = ProjectionMode::Perspective;
                let controller_eid = self
                    .entity_sub_scripts
                    .iter()
                    .find(|(_, ss)| ss.is_controller)
                    .map(|(eid, _)| *eid)
                    .or(self.hierarchy.selected_entity);
                let target = controller_eid
                    .and_then(|eid| {
                        self.scene
                            .transforms
                            .world(eid)
                            .map(|m| m.transform_point3(Vec3::ZERO))
                    })
                    .unwrap_or(self.controllers.orbit.target)
                    + Vec3::Y * 1.35;
                self.controllers.orbit.target = target;
                let dir = Vec3::new(self.controllers.orbit.pitch.cos() * self.controllers.orbit.yaw.sin(), self.controllers.orbit.pitch.sin(),
                    self.controllers.orbit.pitch.cos() * self.controllers.orbit.yaw.cos()).normalize();
                self.scene.camera.position = target - dir * self.controllers.orbit.distance.max(3.0);
                self.scene.camera.forward = dir;
            }
            ControllerKind::FlyMachine => {
                self.scene.camera.projection = ProjectionMode::Perspective;
                let forward = Vec3::new(self.controllers.orbit.yaw.sin(), 0.0, self.controllers.orbit.yaw.cos()).normalize_or_zero();
                let right = forward.cross(Vec3::Y).normalize_or_zero();
                let vertical = (if self.keys.space { 1.0 } else { 0.0 }) - (if self.keys.shift { 1.0 } else { 0.0 });
                let movement = (forward * self.keys.move_z() + right * self.keys.move_x() + Vec3::Y * vertical).normalize_or_zero();
                self.controllers.fps.feet_pos += movement * (self.controllers.fps.walk_speed * 1.8 * dt);
                let dir = Vec3::new(self.controllers.orbit.pitch.cos() * self.controllers.orbit.yaw.sin(), self.controllers.orbit.pitch.sin(),
                    self.controllers.orbit.pitch.cos() * self.controllers.orbit.yaw.cos()).normalize();
                self.scene.camera.position = self.controllers.fps.feet_pos;
                self.scene.camera.forward = dir;
            }
            ControllerKind::Cinematic => {
                self.scene.camera.projection = ProjectionMode::Perspective;
                if let Some((position, forward, fov_deg)) =
                    self.controllers.cinematic.sample_step(dt)
                {
                    self.scene.camera.position = position;
                    self.scene.camera.forward = forward;
                    self.scene.camera.fov_y_rad = fov_deg.to_radians();
                    self.scene.camera.up = Vec3::Y;
                }
            }
            ControllerKind::Platformer2D | ControllerKind::Ortho2D => {
                self.scene.camera.projection = ProjectionMode::Orthographic;
                self.scene.camera.ortho_height = self.controllers.ortho_height;
                self.scene.camera.position = self.controllers.orbit.target + Vec3::new(0.0, 0.0, self.controllers.orbit.distance.max(18.0));
                self.scene.camera.forward = Vec3::NEG_Z;
                self.scene.camera.up = Vec3::Y;
            }
        }

      }

        // Restore the editor's previous camera controller when a one-shot cinematic preview ends.
        if !self.controllers.cinematic.playing {
            if let Some(previous) = self.cinematic_preview_previous_controller.take() {
                self.controllers.active = previous;
            }
        }

        if self.undo_baseline.is_none() {
            self.undo_baseline = self.capture_snapshot().ok();
        }

        // 3. Build pure-Rust egui UI
        let mut hud_hook = self.hud_hook.take();
        let mut viewport_rect_out = None;
        let mut screen_rect_out = None;
        let full_output = self.egui_ctx.clone().run(raw_input, |ctx| {
            if !ctx.wants_keyboard_input() {
                let (cmd_z, cmd_y, cmd_shift_z, cmd_c, cmd_v, cmd_d) = ctx.input(|i| {
                    (
                        i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                        i.modifiers.command && i.key_pressed(egui::Key::Y),
                        i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::Z),
                        i.modifiers.command && i.key_pressed(egui::Key::C),
                        i.modifiers.command && i.key_pressed(egui::Key::V),
                        i.modifiers.command && i.key_pressed(egui::Key::D),
                    )
                });
                if cmd_z {
                    self.pending_undo = true;
                } else if cmd_y || cmd_shift_z {
                    self.pending_redo = true;
                } else if cmd_c {
                    self.copy_selected_entity();
                } else if cmd_v {
                    self.paste_entity(rhi);
                } else if cmd_d {
                    self.duplicate_selected_entity(rhi);
                }
            }

            if self.output_panel_open && !self.node_canvas_fullscreen {
                let output_max_height = (ctx.screen_rect().height() * 0.42).max(150.0);
                egui::TopBottomPanel::bottom("output_panel")
                    .resizable(true)
                    .height_range(90.0..=output_max_height)
                    .default_height(190.0)
                    .show(ctx, |ui| {
                        // Output owns only the bottom dock viewport. Clip all descendants
                        // to this region so long log messages or scroll content cannot
                        // paint over the Hierarchy / Inspector docks.
                        let output_clip = ui.max_rect().intersect(ui.clip_rect());
                        ui.set_clip_rect(output_clip);
                        ui.horizontal(|ui| {
                            ui.strong("Output");
                            ui.label(format!("{} captured", voodoo_core::logging::snapshot().len()));
                            ui.separator();
                            for (label, level) in [
                                ("All", log::LevelFilter::Trace),
                                ("Errors", log::LevelFilter::Error),
                                ("Warnings", log::LevelFilter::Warn),
                                ("Info", log::LevelFilter::Info),
                                ("Debug", log::LevelFilter::Debug),
                            ] {
                                ui.selectable_value(&mut self.output_level, level, label);
                            }
                            ui.separator();
                            ui.add(
                                egui::TextEdit::singleline(&mut self.output_search)
                                    .hint_text("Search logs…")
                                    .desired_width(180.0),
                            );
                            if ui.button("Copy All").clicked() {
                                let text = voodoo_core::logging::snapshot()
                                    .iter()
                                    .map(|entry| format!("[{}.{:03}] [{}] [{}] {}",
                                        entry.timestamp_ms / 1000, entry.timestamp_ms % 1000,
                                        entry.level, entry.target, entry.message))
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                ctx.copy_text(text);
                            }
                            if ui.button("Clear").clicked() {
                                voodoo_core::logging::clear();
                            }
                            if ui.button("Hide").clicked() {
                                self.output_panel_open = false;
                            }
                        });
                        ui.separator();
                        let entries = voodoo_core::logging::snapshot();
                        egui::ScrollArea::vertical()
                            .id_salt("output_log_viewport")
                            .max_height(ui.available_height().max(1.0))
                            .stick_to_bottom(true)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let log_width = ui.available_width().max(1.0);
                                ui.set_min_width(log_width);
                                ui.set_max_width(log_width);
                                for entry in &entries {
                                    if entry.level.to_level_filter() > self.output_level {
                                        continue;
                                    }
                                    let line = format!("[{}.{:03}] [{}] [{}] {}",
                                        entry.timestamp_ms / 1000, entry.timestamp_ms % 1000,
                                        entry.level, entry.target, entry.message);
                                    if !self.output_search.is_empty()
                                        && !line.to_lowercase().contains(&self.output_search.to_lowercase())
                                    {
                                        continue;
                                    }
                                    let color = match entry.level {
                                        log::Level::Error => egui::Color32::from_rgb(255, 105, 105),
                                        log::Level::Warn => egui::Color32::from_rgb(255, 190, 90),
                                        log::Level::Info => egui::Color32::from_rgb(150, 205, 255),
                                        _ => ui.visuals().text_color(),
                                    };
                                    ui.add(egui::Label::new(egui::RichText::new(line).color(color)).selectable(true));
                                }
                            });
                    });
            }

            egui::TopBottomPanel::top("top_bar")
            .min_height(40.0)
            .show(ctx, |ui| {
                if self.package_build_running
                    && self.package_build_target == Some(PackageTarget::WebEditor)
                {
                    ui.disable();
                }
                ui.horizontal_wrapped(|ui| {
                    ui.strong("VOODOO");
                    ui.separator();

                    ui.menu_button("File", |ui| {
                        if ui.button("New Project").clicked() {
                            self.pending_new_project = true;
                            ui.close_menu();
                        }
                        ui.menu_button("Load", |ui| {
                            if ui.button("Rescan projects/").clicked() {
                                self.project.rescan_projects();
                            }
                            ui.separator();
                            if self.project.available_projects.is_empty() {
                                ui.label("No saved projects in projects/");
                            } else {
                                let paths = self.project.available_projects.clone();
                                for p in &paths {
                                    let label = p
                                        .strip_prefix("projects/")
                                        .and_then(|s| s.strip_suffix(".voodoo.json"))
                                        .unwrap_or(p);
                                    if ui.button(label).clicked() {
                                        self.pending_load_path = Some(p.clone());
                                        ui.close_menu();
                                    }
                                }
                            }
                        });
                        ui.menu_button("Remove Project", |ui| {
                            if self.project.available_projects.is_empty() {
                                ui.label("No saved projects in projects/");
                            } else {
                                let paths = self.project.available_projects.clone();
                                for path in paths {
                                    let label = path
                                        .strip_prefix("projects/")
                                        .and_then(|s| s.strip_suffix(".voodoo.json"))
                                        .unwrap_or(&path);
                                    if ui.button(format!("Remove {label}…")).clicked() {
                                        self.pending_delete_project = Some(path);
                                        ui.close_menu();
                                    }
                                }
                            }
                        });
                        if ui.button("Save Project").clicked() {
                            self.pending_save_project = true;
                            ui.close_menu();
                        }
                        if ui.button("Customize Editor…").clicked() {
                            self.show_customize_editor_popup = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Export Project Bundle...").clicked() {
                            self.show_package_popup = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Save & Exit").clicked() {
                            self.pending_save_project = true;
                            self.should_exit = true;
                            ui.close_menu();
                        }
                        if ui.button("Exit").clicked() {
                            self.should_exit = true;
                            ui.close_menu();
                        }
                    });


                    ui.menu_button("Add", |ui| {
                        ui.menu_button("Scene Objects", |ui| {
                            if ui.button("3D Text").on_hover_text("Create editable extruded 3D text geometry").clicked() {
                                self.hierarchy.pending_spawn_object = Some(PendingSpawnKind::Text3D);
                                ui.close_menu();
                            }
                            if ui.button("Empty Entity (Transform Only)").on_hover_text(
                                "Create a named scene point with position and rotation, but no mesh, material, collider, or physics body"
                            ).clicked() {
                                self.hierarchy.pending_spawn_object = Some(PendingSpawnKind::SceneEntity);
                                ui.close_menu();
                            }
                        });
                        if ui.button("Fluid simulation").on_hover_text(
                            "Create a GPU SPH simulation component. Particle buffers are runtime-only; settings are saved with the entity."
                        ).clicked() {
                            self.hierarchy.pending_spawn_object = Some(PendingSpawnKind::FluidSimulation);
                            ui.close_menu();
                        }
                        if ui.button("Destruction Mesh Component").on_hover_text(
                            "Attach Destruction Mesh settings to the selected scene entity without replacing its mesh."
                        ).clicked() {
                            if let Some(entity) = self.hierarchy.selected_entity {
                                self.hierarchy.destruction_meshes.entry(entity).or_default();
                                self.hierarchy.scene_modified = true;
                                self.project.dirty = true;
                                self.project.status_message = "Destruction Mesh component attached.".into();
                            } else {
                                self.project.status_message = "Select a scene entity before adding Destruction Mesh.".into();
                            }
                            ui.close_menu();
                        }
                        ui.menu_button("Material", |ui| {
                            if ui.button("PBR Material Asset").clicked() {
                                match self.assets.create_pbr_material("NewPBR") {
                                    Ok(path) => {
                                        self.assets.rescan();
                                        self.assets_panel.invalidate_cache();
                                        self.assets_panel.selected_rel_path = Some(path.clone());
                                        self.show_assets_panel = true;
                                        self.project.dirty = true;
                                        self.project.status_message = format!("Created material asset: {path}");
                                    }
                                    Err(error) => log::warn!("Could not create PBR material: {error}"),
                                }
                                ui.close_menu();
                            }
                            if ui.button("Video material").on_hover_text(
                                "Create a reusable video material for a video file, webcam, or scene camera target"
                            ).clicked() {
                                match self.assets.create_video_material("NewVideo") {
                                    Ok(path) => {
                                        self.assets.rescan();
                                        self.assets_panel.invalidate_cache();
                                        self.assets_panel.selected_rel_path = Some(path.clone());
                                        self.show_assets_panel = true;
                                        self.project.dirty = true;
                                        self.project.status_message = format!("Created video material: {path}");
                                    }
                                    Err(error) => {
                                        self.project.status_message = format!("Could not create video material: {error}");
                                        log::warn!("Could not create video material: {error}");
                                    }
                                }
                                ui.close_menu();
                            }
                        });
                        if ui.button("Camera target").on_hover_text(
                            "Create a scene camera that renders into a reusable texture target"
                        ).clicked() {
                            self.hierarchy.pending_spawn_object = Some(PendingSpawnKind::CameraTarget);
                            ui.close_menu();
                        }
                        ui.menu_button("Geometry", |ui| {
                            for name in ["halfPipe","quad","cube","sphere","pyramid","star","circle","circle2",
                                "diamond","meteor","rock","thunder","shard","circlePlane","ring","icosahedron",
                                "dodecahedron","torusKnot","mobius","crystal","starPrism","crescent","pyramidFractal"] {
                                if ui.button(name).clicked() {
                                    self.hierarchy.pending_spawn_geometry=Some(name.to_string());
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            ui.label("Destruction vertex animations");
                            for name in ["shatter","crumble","splinter","implode","scatter"] {
                                ui.add_enabled(false, egui::Button::new(name));
                            }
                        });
                        ui.menu_button("Lights", |ui| {
                            for (kind,label) in [(LightKind::Point,"Point Light"),(LightKind::Spot,"Spot Light")] {
                                if ui.button(label).clicked() {
                                    let index=self.scene.lights.len();
                                    let light=LightData{kind,position:Vec3::new(0.0,4.0,0.0),
                                        intensity:8.0,range:28.0,casts_shadows:false,..Default::default()};
                                    let eid=self.scene.spawn_light(format!("{label}_{index}"),light);
                                    self.hierarchy.selected_entity=Some(eid);
                                    self.project.dirty=true; self.has_uncommitted_edit=true; ui.close_menu();
                                }
                            }
                            ui.add_enabled(false,egui::Button::new("Area Light · pending renderer support"));
                        });
                        ui.menu_button("Terrain", |ui| {
                            ui.label("Terrain JSON · blocking-volumes-v1");
                            ui.add(egui::TextEdit::multiline(&mut self.hierarchy.terrain_json)
                                .desired_rows(6).desired_width(280.0));
                            ui.horizontal(|ui| {
                                if ui.button("Import JSON Terrain").clicked() {
                                    if self.hierarchy.terrain_json.trim().is_empty() {
                                        self.hierarchy.terrain_status="Paste a blocking-volumes-v1 JSON document first.".into();
                                    } else {
                                        match import_blocking_volumes_json(&self.hierarchy.terrain_json) {
                                            Ok(doc)=>{
                                                if let Some(t)=doc.terrains.first(){self.hierarchy.terrain_height_scale=t.height_scale;}
                                                self.hierarchy.terrain_status=format!("Loaded {} volumes, {} terrains",doc.volumes.len(),doc.terrains.len());
                                                self.hierarchy.pending_terrain_spawn=Some(doc);
                                                self.hierarchy.scene_modified=true; ui.close_menu();
                                            }
                                            Err(e)=>self.hierarchy.terrain_status=format!("Parse Error: {e}"),
                                        }
                                    }
                                }
                                if ui.button("Export JSON").clicked(){self.hierarchy.pending_terrain_export=true;ui.close_menu();}
                            });
                            ui.add(egui::DragValue::new(&mut self.hierarchy.terrain_height_scale).speed(0.1).prefix("Height scale: "));
                            if !self.hierarchy.terrain_status.is_empty(){ui.small(&self.hierarchy.terrain_status);}
                        });
                        ui.menu_button("Physics", |ui| {
                            ui.label("Jolt collider presets");
                            let mut add_collider = |ui: &mut egui::Ui, name: &str, shape: BodyShape| {
                                if ui.button(name).clicked() {
                                    let index = self.scene.entities.len();
                                    let spawn_y = if name == "Plane" { 0.0 } else { 1.5 };
                                    let transform = Transform::from_position(Vec3::new(0.0, spawn_y, 0.0));
                                    let eid = self.scene.spawn_entity(
                                        format!("Physics_{name}_{index}"), transform, None,
                                    );
                                    let desc = BodyDesc {
                                        shape,
                                        motion: MotionType::Static,
                                        mass: 1.0,
                                        restitution: 0.15,
                                    };
                                    self.physics.add_body(eid, transform, desc.clone());
                                    self.entity_physics_desc.insert(eid, desc);
                                    self.hierarchy.selected_entity = Some(eid);
                                    self.project.dirty = true;
                                    self.has_uncommitted_edit = true;
                                    ui.close_menu();
                                }
                            };
                            add_collider(ui, "Box", BodyShape::Box {
                                half_extents: Vec3::splat(0.75),
                            });
                            add_collider(ui, "Plane", BodyShape::Plane {
                                half_extents: Vec2::splat(10.0),
                            });
                            add_collider(ui, "Sphere", BodyShape::Sphere { radius: 0.75 });
                            add_collider(ui, "Pyramid (convex)", BodyShape::ConvexHull {
                                points: vec![
                                    [-0.75, -0.5, -0.75], [0.75, -0.5, -0.75],
                                    [0.75, -0.5, 0.75], [-0.75, -0.5, 0.75],
                                    [0.0, 0.85, 0.0],
                                ],
                                max_convex_radius: 0.04,
                            });
                            add_collider(ui, "Wedge (convex)", BodyShape::ConvexHull {
                                points: vec![
                                    [-1.0, -0.5, -0.8], [1.0, -0.5, -0.8],
                                    [1.0, -0.5, 0.8], [-1.0, -0.5, 0.8],
                                    [-1.0, 0.5, -0.8], [1.0, 0.5, -0.8],
                                ],
                                max_convex_radius: 0.04,
                            });
                            add_collider(ui, "Race Jumper Ramp (mesh)", BodyShape::TriangleMesh {
                                vertices: vec![
                                    [-2.5, -0.5, -1.5], [2.5, -0.5, -1.5],
                                    [2.5, -0.5, 1.5], [-2.5, -0.5, 1.5],
                                    [-2.5, 0.9, 1.5], [2.5, 0.9, 1.5],
                                ],
                                indices: vec![
                                    0, 2, 1, 0, 3, 2,
                                    0, 1, 5, 0, 5, 4,
                                    0, 4, 3, 1, 2, 5,
                                    3, 4, 5, 3, 5, 2,
                                ],
                            });
                            ui.separator();
                            ui.label("XPBD Cloth / Soft Body");
                            if ui.button("Create Cloth Banner").clicked() {
                                self.spawn_soft_body_entity(rhi, SoftBodyKind::Cloth);
                                ui.close_menu();
                            }
                            if ui.button("Create Soft Body Cube").clicked() {
                                self.spawn_soft_body_entity(rhi, SoftBodyKind::VolumetricGel);
                                ui.close_menu();
                            }
                            ui.separator();
                            let selected_mesh = self.hierarchy.selected_entity.filter(|entity| {
                                self.scene.instances.iter().any(|instance| instance.entity == *entity)
                            });
                            if let Some(entity) = selected_mesh {
                                if ui.button("Attach Cloth to Selected Mesh").clicked() {
                                    let mut settings = SoftBodySettings::default();
                                    settings.kind = SoftBodyKind::Cloth;
                                    settings.pin_top_corners = true;
                                    self.attach_soft_body_to_entity(entity, settings);
                                    ui.close_menu();
                                }
                                if ui.button("Attach Soft Body to Selected Mesh").clicked() {
                                    let mut settings = SoftBodySettings::default();
                                    settings.kind = SoftBodyKind::VolumetricGel;
                                    self.attach_soft_body_to_entity(entity, settings);
                                    ui.close_menu();
                                }
                            } else {
                                ui.weak("Select a mesh entity in the hierarchy before attaching a simulation.");
                            }
                            ui.separator();
                            ui.label("Force fields");
                            ui.add_enabled(false, egui::Button::new("Force Field Area · not yet wired to Jolt"));
                        });
                        ui.separator();
                        ui.menu_button("UI Elements (Game HUD)", |ui| {
                            let parent_panel = self.hierarchy.selected_ui_element.filter(|&id| {
                                self.ui_canvas.find_by_id(id).map_or(false, |e| e.kind == UiElementKind::Panel)
                            });
                            if ui.button("🖼️ Panel Container").clicked() {
                                let id = self.ui_canvas.add_panel("Panel", 24.0, 24.0, 260.0, 180.0);
                                self.hierarchy.selected_ui_element = Some(id);
                                self.hierarchy.selected_entity = None;
                                self.project.dirty = true;
                                self.has_uncommitted_edit = true;
                                ui.close_menu();
                            }
                            if ui.button("🔘 Button").clicked() {
                                let id = self.ui_canvas.add_button("Button", parent_panel, 20.0, 40.0, 140.0, 40.0, "Click Me");
                                self.hierarchy.selected_ui_element = Some(id);
                                self.hierarchy.selected_entity = None;
                                self.project.dirty = true;
                                self.has_uncommitted_edit = true;
                                ui.close_menu();
                            }
                            if ui.button("🔲 Toggle Switch").clicked() {
                                let id = self.ui_canvas.add_switch("Switch", parent_panel, 20.0, 90.0, 150.0, 32.0, "Option", true);
                                self.hierarchy.selected_ui_element = Some(id);
                                self.hierarchy.selected_entity = None;
                                self.project.dirty = true;
                                self.has_uncommitted_edit = true;
                                ui.close_menu();
                            }
                            if ui.button("🔤 Text Label").clicked() {
                                let id = self.ui_canvas.add_label("Label", parent_panel, 20.0, 130.0, 160.0, 28.0, "Score: 0", 16.0);
                                self.hierarchy.selected_ui_element = Some(id);
                                self.hierarchy.selected_entity = None;
                                self.project.dirty = true;
                                self.has_uncommitted_edit = true;
                                ui.close_menu();
                            }
                            if ui.button("🎚️ Slider").clicked() {
                                let id = self.ui_canvas.add_slider("Slider", parent_panel, 20.0, 170.0, 180.0, 36.0, 0.5, 0.0, 1.0);
                                self.hierarchy.selected_ui_element = Some(id);
                                self.hierarchy.selected_entity = None;
                                self.project.dirty = true;
                                self.has_uncommitted_edit = true;
                                ui.close_menu();
                            }
                        });
                    });

                    ui.menu_button("Edit", |ui| {
                        let can_undo = !self.undo_stack.is_empty() || self.has_uncommitted_edit;
                        let undo_label = format!("Undo ({})   Ctrl+Z", self.undo_stack.len());
                        if ui
                            .add_enabled(can_undo, egui::Button::new(undo_label))
                            .clicked()
                        {
                            self.pending_undo = true;
                            ui.close_menu();
                        }
                        let can_redo = !self.redo_stack.is_empty();
                        let redo_label = format!("Redo ({})   Ctrl+Y", self.redo_stack.len());
                        if ui
                            .add_enabled(can_redo, egui::Button::new(redo_label))
                            .clicked()
                        {
                            self.pending_redo = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Rescan assets/").clicked() {
                            self.assets.rescan();
                            self.assets_panel.invalidate_cache();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                !self.undo_stack.is_empty() || !self.redo_stack.is_empty(),
                                egui::Button::new("Clear Undo History"),
                            )
                            .clicked()
                        {
                            self.undo_stack.clear();
                            self.redo_stack.clear();
                            self.undo_baseline = self.capture_snapshot().ok();
                            self.has_uncommitted_edit = false;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Server", |ui| {
                        if ui.add_enabled(
                            self.dedicated_server.is_none(),
                            egui::Button::new("▶ Build & Start Dedicated Server"),
                        ).clicked() {
                            self.start_dedicated_server();
                            ui.close_menu();
                        }
                        if ui.add_enabled(
                            self.dedicated_server.is_some(),
                            egui::Button::new("■ Stop Dedicated Server"),
                        ).clicked() {
                            self.stop_dedicated_server();
                            ui.close_menu();
                        }
                        if ui.button("▶ Run Standalone Client").clicked() {
                            self.run_standalone_client();
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.label("Command: cargo run -p voodoo-signaling --release");
                        ui.separator();
                        ui.horizontal(|ui| {
                            let active = self.dedicated_server.is_some();
                            let color = if active {
                                egui::Color32::from_rgb(100, 220, 120)
                            } else {
                                egui::Color32::from_rgb(150, 155, 165)
                            };
                            ui.colored_label(color, if active { "● BUILD / RUNNING" } else { "○ STOPPED" });
                        });
                        ui.label(&self.dedicated_server_status);
                    });

                    ui.menu_button("Tools", |ui| {
                        let selected_character_root = self.hierarchy.selected_entity.and_then(|selected| {
                            self.character_rigs.iter().find(|rig| {
                                rig.root_entity == selected || rig.node_entities.contains(&selected)
                            }).map(|rig| rig.root_entity)
                        });
                        if ui.add_enabled(selected_character_root.is_some(), egui::Button::new("Character Editor…"))
                            .on_hover_text("Inspect a GLB character skeleton and map humanoid bones")
                            .clicked()
                        {
                            if let Some(root) = selected_character_root {
                                self.character_editor.open_for(root);
                            }
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Voodoo AI Node…").clicked() {
                            self.ai_node_window.open = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Cinematic Camera Path…").clicked() {
                            self.show_cinematic_path_popup = true;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Gameplay", |ui| {
                        ui.menu_button("Select Player Controller", |ui| {
                            for (mode, label, key) in [
                                (ControllerKind::Orbit, "Orbit", "orbit"),
                                (ControllerKind::FirstPerson, "First Person (FPS)", "fps"),
                                (ControllerKind::ThirdPerson, "Third Person", "thirdperson"),
                                (ControllerKind::FlyMachine, "Fly Machine", "fly"),
                                (ControllerKind::Platformer2D, "Platformer 2D", "platformer"),
                                (ControllerKind::Ortho2D, "Ortho 2D", "ortho"),
                                (ControllerKind::Cinematic, "Cinematic Camera", "cinematic"),
                            ] {
                                if ui.selectable_label(self.controllers.active == mode, label).clicked() {
                                    self.switch_controller(key);
                                    ui.close_menu();
                                }
                            }
                            if self.controllers.active == ControllerKind::Cinematic && !self.controllers.cinematic.playing {
                                ui.separator();
                                ui.small("Cinematic needs at least two keyframes.");
                            }
                        });
                        ui.menu_button("Edit Controller", |ui| {
                            for (mode, label) in [
                                (ControllerKind::Orbit, "Orbit Settings…"),
                                (ControllerKind::FirstPerson, "FPS Settings…"),
                                (ControllerKind::ThirdPerson, "Third Person Settings…"),
                                (ControllerKind::FlyMachine, "Fly Machine Settings…"),
                                (ControllerKind::Platformer2D, "Platformer 2D Settings…"),
                                (ControllerKind::Ortho2D, "Ortho 2D Settings…"),
                                (ControllerKind::Cinematic, "Cinematic Camera Path…"),
                            ] {
                                if ui.button(label).clicked() {
                                    if mode == ControllerKind::Cinematic {
                                        self.show_cinematic_path_popup = true;
                                    } else {
                                        self.open_controller_editor(mode);
                                    }
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            let ctrl_entry = self.entity_sub_scripts.iter()
                                .find(|(_, ss)| ss.is_controller)
                                .map(|(eid, ss)| (*eid, ss.clone()));
                            if let Some((ctrl_eid, ctrl_ss)) = ctrl_entry {
                                let c_name = self.scene.entities.get(ctrl_eid)
                                    .map(|meta| meta.name.clone())
                                    .unwrap_or_else(|| "Controller".into());
                                ui.label(format!("Scene controller: {c_name}"));
                                if ui.button("Open Scene Controller Sub-Script").clicked() {
                                    self.subscript_window.open_for_entity(ctrl_eid, &ctrl_ss);
                                    ui.close_menu();
                                }
                            } else {
                                ui.small("No scene entity is marked as Controller.");
                            }
                        });
                    });

                    ui.menu_button("Packages", |ui| {
                        ui.menu_button("Clear build output", |ui| {
                            for (folder, label) in [
                                ("web", "HTML5 build output"),
                                ("web-editor", "WebEditor build output"),
                                ("windows", "Windows build output"),
                                ("linux", "Linux build output"),
                                ("macos", "macOS build output"),
                                ("android-build", "Android Editor APK build output"),
                                ("android-runtime-build", "Android Runtime APK build output"),
                                ("android-tv", "Android TV build output"),
                                ("steamdeck", "Steam Deck build output"),
                                ("raspberry-pi", "Raspberry Pi build output"),
                            ] {
                                if ui.button(format!("Clear {label}")).clicked() {
                                    self.package_status = clear_package_output(folder, label)
                                        .unwrap_or_else(|error| error);
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.menu_button("Clear target cache", |ui| {
                            for (folder, label) in [
                                ("web-runtime", "HTML5 runtime target"),
                                ("web-editor", "WebEditor target"),
                                ("windows-package", "Windows package target"),
                                ("android-runtime", "Android Runtime package target"),
                            ] {
                                if ui.button(format!("Clear {label}")).clicked() {
                                    self.package_status = clear_target_subcache(folder, label)
                                        .unwrap_or_else(|error| error);
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            if ui.button("Clear all target cache…").clicked() {
                                self.package_status = clear_target_cache()
                                    .unwrap_or_else(|error| error);
                                ui.close_menu();
                            }
                        });
                        if ui.button("Config…").clicked() {
                            self.show_package_config_popup = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        let windows_icon = self.package_icon_id(
                            ui.ctx(),
                            "windows",
                            include_bytes!("../../../assets/icons/windows.png"),
                        );
                        ui.horizontal(|ui| {
                            if let Some(icon) = windows_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            if ui.button("Build Windows…").clicked() {
                                self.package_target_popup = Some(PackageTarget::Windows);
                                ui.close_menu();
                            }
                        });
                        let linux_icon = self.package_icon_id(
                            ui.ctx(),
                            "linux",
                            include_bytes!("../../../assets/icons/linux.webp"),
                        );
                        ui.horizontal(|ui| {
                            if let Some(icon) = linux_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            if ui.button("Build Linux…").clicked() {
                                self.package_target_popup = Some(PackageTarget::Linux);
                                ui.close_menu();
                            }
                            if !self.can_build_linux {
                                ui.small("Toolchain missing — open to inspect and validate.");
                            }
                        });
                        let macos_icon = self.package_icon_id(
                            ui.ctx(),
                            "macos",
                            include_bytes!("../../../assets/icons/macos.png"),
                        );
                        ui.horizontal(|ui| {
                            if let Some(icon) = macos_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            let resp = ui
                                .add_enabled(self.can_build_macos, egui::Button::new("Build macOS…"))
                                .on_disabled_hover_text(
                                    "macOS builds require running the editor on macOS with Xcode SDK tools.",
                                );
                            if resp.clicked() {
                                self.package_target_popup = Some(PackageTarget::MacOS);
                                ui.close_menu();
                            }
                        });
                        let android_icon = self.package_icon_id(
                            ui.ctx(),
                            "android",
                            include_bytes!("../../../assets/icons/android.png"),
                        );
                        ui.horizontal(|ui| {
                            if let Some(icon) = android_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            if ui.button("Build Android Editor… (EXPERIMENTAL)").clicked() {
                                self.package_target_popup = Some(PackageTarget::Android);
                                ui.close_menu();
                            }
                        });
                        ui.horizontal(|ui| {
                            if let Some(icon) = android_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            if ui.button("Build Android Runtime APK…").clicked() {
                                self.package_target_popup = Some(PackageTarget::AndroidRuntime);
                                ui.close_menu();
                            }
                        });
                        ui.horizontal(|ui| {
                            if let Some(icon) = android_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            if ui.button("Build Android TV…").clicked() {
                                self.package_target_popup = Some(PackageTarget::AndroidTv);
                                ui.close_menu();
                            }
                        });
                        let web_icon = self.package_icon_id(
                            ui.ctx(),
                            "html5",
                            include_bytes!("../../../assets/icons/html5.png"),
                        );
                        ui.horizontal(|ui| {
                            if let Some(icon) = web_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            if ui.button("Build Web / HTML5…").clicked() {
                                self.package_target_popup = Some(PackageTarget::Web);
                                ui.close_menu();
                            }
                            if ui.button("Build WebEditor… (EXPERIMENTAL)").clicked() {
                                self.package_target_popup = Some(PackageTarget::WebEditor);
                                ui.close_menu();
                            }
                        });
                        let steamdeck_icon = self.package_icon_id(
                            ui.ctx(),
                            "steamdeck",
                            include_bytes!("../../../assets/icons/steamdeck.png"),
                        );
                        ui.horizontal(|ui| {
                            if let Some(icon) = steamdeck_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            if ui.button("Build Steam Deck…").clicked() {
                                self.package_target_popup = Some(PackageTarget::SteamDeck);
                                ui.close_menu();
                            }
                        });
                        let rpi_icon = self.package_icon_id(
                            ui.ctx(),
                            "raspberrypi",
                            include_bytes!("../../../assets/icons/raspberrypi.png"),
                        );
                        ui.horizontal(|ui| {
                            if let Some(icon) = rpi_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            if ui.button("Build Raspberry Pi 4/5…").clicked() {
                                self.package_target_popup = Some(PackageTarget::RaspberryPi);
                                ui.close_menu();
                            }
                        });
                        let ios_icon = self.package_icon_id(
                            ui.ctx(),
                            "ios",
                            include_bytes!("../../../assets/icons/ios.png"),
                        );
                        ui.horizontal(|ui| {
                            if let Some(icon) = ios_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(22.0, 22.0))));
                            }
                            ui.add_enabled(false, egui::Button::new("iOS (experimental)"));
                        });
                    });

                    ui.menu_button("View", |ui| {
                        if ui.button("VM / Shader Editor").clicked() {
                            self.node_canvas_fullscreen = true;
                            self.show_node_canvas = true;
                            ui.close_menu();
                        }
                        if ui.button("Output").clicked() {
                            self.output_panel_open = !self.output_panel_open;
                            ui.close_menu();
                        }
                        if ui.button("Render info").clicked() {
                            self.show_render_info_popup = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.checkbox(&mut self.show_panels, "Master Editor Panels");
                        ui.separator();
                        ui.checkbox(
                            &mut self.subscript_window.is_open,
                            "Isolated Sub-Script Window",
                        );
                        ui.separator();
                        if ui
                            .checkbox(&mut self.show_hierarchy, "Scene Hierarchy")
                            .changed()
                            && self.show_hierarchy
                        {
                            self.show_panels = true;
                        }
                        if ui
                            .checkbox(&mut self.show_render_panel, "Render Pipeline")
                            .changed()
                            && self.show_render_panel
                        {
                            self.show_panels = true;
                        }
                        if ui
                            .checkbox(&mut self.show_node_canvas, "Visual Scripting & Shaders")
                            .changed()
                            && self.show_node_canvas
                        {
                            self.show_panels = true;
                        }
                        if ui
                            .checkbox(&mut self.show_assets_panel, "Assets Preview")
                            .changed()
                            && self.show_assets_panel
                        {
                            self.show_panels = true;
                        }
                        ui.separator();
                        if ui.button("Show All Panels").clicked() {
                            self.show_panels = true;
                            self.show_hierarchy = true;
                            self.show_render_panel = true;
                            self.show_node_canvas = true;
                            self.show_assets_panel = true;
                            ui.close_menu();
                        }
                        if ui.button("Hide All Panels").clicked() {
                            self.show_hierarchy = false;
                            self.show_render_panel = false;
                            self.show_node_canvas = false;
                            self.show_assets_panel = false;
                            ui.close_menu();
                        }
                    });

                    if ui.button("About").clicked() {
                        self.show_about_popup = !self.show_about_popup;
                    }

                    ui.separator();
                    let play_button = egui::Button::new(
                        if self.node_canvas.script_running { "■ STOP" } else { "▶ PLAY" }
                    )
                    .fill(if self.node_canvas.script_running {
                        egui::Color32::from_rgb(150, 55, 55)
                    } else {
                        egui::Color32::from_rgb(45, 125, 75)
                    });
                    if ui.add_sized([78.0, 24.0], play_button).clicked() {
                        if self.node_canvas.script_running {
                            self.node_canvas.stop_requested = true;
                        } else {
                            self.node_canvas.play_requested = true;
                        }
                    }
                    ui.separator();
                    ui.label("Gizmo:");
                    ui.selectable_value(&mut self.gizmo.mode, GizmoMode::Translate, "Move");
                    ui.selectable_value(&mut self.gizmo.mode, GizmoMode::Rotate, "Rotate");
                    ui.selectable_value(&mut self.gizmo.mode, GizmoMode::Scale, "Scale");

                    ui.separator();
                    ui.label("Controller:");
                    if ui
                        .selectable_label(self.controllers.active == ControllerKind::Orbit, "Orbit")
                        .clicked()
                    {
                        self.controllers.active = ControllerKind::Orbit;
                        self.controllers.cinematic.stop();
                    }
                    if ui
                        .selectable_label(self.controllers.active == ControllerKind::FirstPerson, "FPS")
                        .clicked()
                    {
                        self.switch_controller("fps");
                    }
                    if ui
                        .selectable_label(self.controllers.active == ControllerKind::Ortho2D, "Ortho2D")
                        .clicked()
                    {
                        self.controllers.active = ControllerKind::Ortho2D;
                        self.controllers.cinematic.stop();
                    }
                    ui.separator();
                    ui.label(format!("FPS: {:.0}", 1.0 / dt.max(0.001)));
                });
            });

            if self.show_cinematic_path_popup {
                let mut open = self.show_cinematic_path_popup;
                egui::Window::new("Cinematic Camera Path")
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(340.0)
                    .min_width(300.0)
                    .show(ctx, |ui| {
                        ui.label("Capture camera poses directly from the editor viewport.");
                        ui.horizontal(|ui| {
                            let selected_name = self.cinematic_paths.iter()
                                .find(|asset| asset.id == self.active_cinematic_path_id)
                                .map(|asset| asset.name.clone())
                                .unwrap_or_else(|| "Unsaved Path".to_owned());
                            egui::ComboBox::from_id_salt("cinematic_path_asset")
                                .selected_text(selected_name)
                                .show_ui(ui, |ui| {
                                    let assets: Vec<(u64, String)> = self.cinematic_paths.iter()
                                        .map(|asset| (asset.id, asset.name.clone())).collect();
                                    for (id, name) in assets {
                                        if ui.selectable_label(self.active_cinematic_path_id == id, name).clicked() {
                                            if let Some(current) = self.cinematic_paths.iter_mut()
                                                .find(|asset| asset.id == self.active_cinematic_path_id) {
                                                current.path = self.controllers.cinematic.path.clone();
                                            }
                                            if let Some(selected) = self.cinematic_paths.iter()
                                                .find(|asset| asset.id == id) {
                                                self.controllers.cinematic.path = selected.path.clone();
                                            }
                                            self.active_cinematic_path_id = id;
                                            self.controllers.cinematic.stop();
                                            self.project.dirty = true;
                                            self.has_uncommitted_edit = true;
                                        }
                                    }
                                });
                            if ui.button("＋ New Asset").clicked() {
                                if let Some(current) = self.cinematic_paths.iter_mut()
                                    .find(|asset| asset.id == self.active_cinematic_path_id) {
                                    current.path = self.controllers.cinematic.path.clone();
                                }
                                let id = self.next_cinematic_path_id.max(1);
                                self.next_cinematic_path_id = id.saturating_add(1);
                                let name = format!("Cinematic Path {}", id);
                                self.cinematic_paths.push(SavedCinematicPath::new(
                                    id,
                                    name,
                                    crate::input::CinematicCameraPath::default(),
                                ));
                                self.active_cinematic_path_id = id;
                                self.controllers.cinematic.path = crate::input::CinematicCameraPath::default();
                                self.controllers.cinematic.stop();
                                self.project.dirty = true;
                                self.has_uncommitted_edit = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.button("＋ Add Current Camera").clicked() {
                                self.controllers.cinematic.add_current_pose(
                                    self.scene.camera.position,
                                    self.scene.camera.forward,
                                    self.scene.camera.fov_y_rad,
                                );
                                self.project.dirty = true;
                                self.has_uncommitted_edit = true;
                            }
                            if ui.button("Clear").clicked() {
                                self.controllers.cinematic.stop();
                                self.controllers.cinematic.path.keyframes.clear();
                                self.project.dirty = true;
                                self.has_uncommitted_edit = true;
                            }
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("Duration");
                            ui.add(egui::DragValue::new(
                                &mut self.controllers.cinematic.path.duration_sec
                            ).speed(0.25).range(0.1..=600.0).suffix(" s"));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Interpolation");
                            egui::ComboBox::from_id_salt("cinematic_path_interpolation")
                                .selected_text(match self.controllers.cinematic.path.interpolation {
                                    crate::input::CameraPathInterpolation::Linear => "Linear",
                                    crate::input::CameraPathInterpolation::CatmullRom => "Catmull-Rom",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.controllers.cinematic.path.interpolation,
                                        crate::input::CameraPathInterpolation::CatmullRom,
                                        "Catmull-Rom",
                                    );
                                    ui.selectable_value(
                                        &mut self.controllers.cinematic.path.interpolation,
                                        crate::input::CameraPathInterpolation::Linear,
                                        "Linear",
                                    );
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.label("Loop");
                            egui::ComboBox::from_id_salt("cinematic_path_loop")
                                .selected_text(match self.controllers.cinematic.path.loop_mode {
                                    crate::input::CameraPathLoopMode::Once => "Once",
                                    crate::input::CameraPathLoopMode::Loop => "Loop",
                                    crate::input::CameraPathLoopMode::PingPong => "Ping-Pong",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.controllers.cinematic.path.loop_mode,
                                        crate::input::CameraPathLoopMode::Once,
                                        "Once",
                                    );
                                    ui.selectable_value(
                                        &mut self.controllers.cinematic.path.loop_mode,
                                        crate::input::CameraPathLoopMode::Loop,
                                        "Loop",
                                    );
                                    ui.selectable_value(
                                        &mut self.controllers.cinematic.path.loop_mode,
                                        crate::input::CameraPathLoopMode::PingPong,
                                        "Ping-Pong",
                                    );
                                });
                        });
                        ui.separator();
                        ui.label(format!(
                            "{} camera points",
                            self.controllers.cinematic.path.keyframes.len()
                        ));
                        egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                            let mut remove_index = None;
                            for (index, keyframe) in self.controllers.cinematic.path.keyframes.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(format!("Point {}", index + 1));
                                    ui.small(format!(
                                        "({:.2}, {:.2}, {:.2})",
                                        keyframe.position[0],
                                        keyframe.position[1],
                                        keyframe.position[2]
                                    ));
                                    if ui.small_button("×").clicked() {
                                        remove_index = Some(index);
                                    }
                                });
                            }
                            if let Some(index) = remove_index {
                                self.controllers.cinematic.path.keyframes.remove(index);
                                self.project.dirty = true;
                                self.has_uncommitted_edit = true;
                            }
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            if self.controllers.cinematic.playing {
                                if ui.button("■ Stop Test").clicked() {
                                    self.controllers.cinematic.stop();
                                    if let Some(previous) = self.cinematic_preview_previous_controller.take() {
                                        self.controllers.active = previous;
                                    }
                                }
                            } else {
                                let can_play = self.controllers.cinematic.path.keyframes.len() >= 2;
                                if ui.add_enabled(can_play, egui::Button::new("▶ Test Path")).clicked() {
                                    self.cinematic_preview_previous_controller = Some(self.controllers.active);
                                    self.controllers.active = ControllerKind::Cinematic;
                                    self.controllers.cinematic.play();
                                }
                            }
                            if ui.button("Close").clicked() {
                                self.show_cinematic_path_popup = false;
                                if self.controllers.cinematic.playing {
                                    self.controllers.cinematic.stop();
                                    if let Some(previous) = self.cinematic_preview_previous_controller.take() {
                                        self.controllers.active = previous;
                                    }
                                }
                            }
                        });
                        if self.controllers.cinematic.path.keyframes.len() < 2 {
                            ui.small("Add at least two points to test the camera path.");
                        }
                    });
                self.show_cinematic_path_popup = open;
                if !open && self.controllers.cinematic.playing {
                    self.controllers.cinematic.stop();
                    if let Some(previous) = self.cinematic_preview_previous_controller.take() {
                        self.controllers.active = previous;
                    }
                }
            }

            self.ai_node_window.show(ctx, &self.assets);

            if self.character_editor.draw(
                ctx,
                &mut self.character_rigs,
                self.hierarchy.selected_entity,
            ) {
                self.project.dirty = true;
                self.has_uncommitted_edit = true;
            }

            let mut node_viewport_rect = None;
            if self.show_panels && !self.node_canvas_fullscreen {
                if self.show_hierarchy {
                    let screen_width = ctx.screen_rect().width().max(1.0);
                    let left_min_width = (screen_width * 0.22).min(300.0);
                    let left_max_width = (screen_width * 0.38).min(520.0).max(left_min_width);
                    let left_default_width =
                        (screen_width * 0.27).clamp(left_min_width, left_max_width);
                    egui::SidePanel::left("hierarchy_panel")
                        .default_width(left_default_width)
                        .width_range(left_min_width..=left_max_width)
                        .resizable(true)
                        .show(ctx, |ui| {
                            let panel_clip = ui.max_rect().intersect(ui.clip_rect());
                            ui.set_clip_rect(panel_clip);
                            let hierarchy_viewport_height = panel_clip.height().max(1.0);
                            egui::ScrollArea::vertical()
                                .id_salt("hierarchy_panel_outer_scroll")
                                .max_height(hierarchy_viewport_height)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    self.hierarchy.draw(
                                        ui,
                                        &mut self.scene,
                                        &mut self.physics,
                                        &mut self.net,
                                        &mut self.renderer,
                                        &self.assets,
                                        rhi,
                                        &mut self.ui_canvas,
                                        &self.entity_sub_scripts,
                                        &self.hierarchy_hidden_entities,
                                        &self.imported_animations,
                                        &mut self.entity_fluid_settings,
                                        &self.projectile_assets,
                                    );
                                    if let Some(entity) = self.hierarchy.pending_destruction_slice.take() {
                                        let result = if !self.node_canvas.script_running {
                                            Err("Start Play before slicing. Fragments are temporary and are removed when you press Stop.".to_string())
                                        } else if let Some(instance) = self.scene.instances.iter().find(|item| item.entity == entity).copied() {
                                            if let (Some(settings), Some(geometry)) = (
                                                self.hierarchy.destruction_meshes.get(&entity),
                                                self.mesh_buckets.get(&instance.mesh),
                                            ) {
                                                if !settings.enabled {
                                                    Err("Destruction Mesh component is disabled.".to_string())
                                                } else {
                                                    self.fracture_runtime.split_entity_by_plane(
                                                        &mut self.scene,
                                                        &mut self.renderer,
                                                        entity,
                                                        instance.mesh,
                                                        geometry,
                                                        Vec3::from_array(settings.slice_normal),
                                                        settings.slice_distance,
                                                        settings.separation,
                                                    ).map_err(|error| error.to_string()).and_then(|fragments| {
                                                        if self.physics.has_body(entity) {
                                                            self.scene.transforms.propagate();
                                                            let source_world = self.scene.transforms.world(entity);
                                                            let positive_world = self.scene.transforms.world(fragments.positive);
                                                            let negative_world = self.scene.transforms.world(fragments.negative);
                                                            if let (Some(source_world), Some(positive_world), Some(negative_world)) =
                                                                (source_world, positive_world, negative_world)
                                                            {
                                                                let to_transform = |matrix: glam::Mat4| {
                                                                    let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
                                                                    Transform { translation, rotation, scale }
                                                                };
                                                                let replaced = self.physics.replace_body_with_convex_fragments(
                                                                    entity,
                                                                    [
                                                                        (fragments.positive, to_transform(positive_world), fragments.positive_convex_points.clone()),
                                                                        (fragments.negative, to_transform(negative_world), fragments.negative_convex_points.clone()),
                                                                    ],
                                                                    source_world.w_axis.truncate(),
                                                                    0.02,
                                                                    [fragments.positive_volume, fragments.negative_volume],
                                                                );
                                                                if replaced {
                                                                    self.scene.kinematic.remove_by_entity(entity);
                                                                    Ok(())
                                                                } else {
                                                                    self.fracture_runtime.restore_source(&mut self.scene, entity);
                                                                    Err("Could not safely replace the source body with both convex fragments.".to_string())
                                                                }
                                                            } else {
                                                                self.fracture_runtime.restore_source(&mut self.scene, entity);
                                                                Err("Could not resolve world transforms for physics fragments.".to_string())
                                                            }
                                                        } else {
                                                            // KinematicCustom fragments use the lightweight dormant mover adapter.
                                                            self.scene.kinematic.remove_by_entity(entity);
                                                            if self.fracture_debris.attach_pair_dormant(
                                                                &mut self.scene,
                                                                fragments,
                                                                FractureDebrisSettings::default(),
                                                            ) {
                                                                Ok(())
                                                            } else {
                                                                Err("Could not register both sliced pieces as KinematicCustom debris.".to_string())
                                                            }
                                                        }
                                                    })
                                                }
                                            } else {
                                                Err("Source mesh geometry is not available in the editor mesh cache.".to_string())
                                            }
                                        } else {
                                            Err("Select an entity with a render mesh before slicing.".to_string())
                                        };
                                        match result {
                                            Ok(()) => {
                                                // Fracture is transient Play state: never dirty or serialize the edit-mode project.
                                                self.project.status_message = format!("Destruction Mesh: sliced entity {:?} into two temporary fragments.", entity);
                                            }
                                            Err(message) => {
                                                self.project.status_message = format!("Destruction Mesh: {message}");
                                            }
                                        }
                                    }
                                    for entity in std::mem::take(&mut self.hierarchy.pending_text_3d_updates) {
                                        if let Some(data) = self.scene.text_3d(entity).cloned() {
                                            let bucket = create_text_3d(&data.text, data.cell_size, data.depth, data.spacing);
                                            let mesh = self.renderer.geometry.push_geometry(&bucket);
                                            self.mesh_hull_points.insert(mesh, bucket.vertices.iter().map(|v| v.position).collect());
                                            self.mesh_buckets.insert(mesh, bucket.clone());
                                            if let Some(instance) = self.scene.instances.iter_mut().find(|instance| instance.entity == entity) {
                                                instance.mesh = mesh;
                                                instance.local_bounds = bucket.bounds;
                                            }
                                            self.scene.instances_dirty = true;
                                            self.project.dirty = true;
                                            self.has_uncommitted_edit = true;
                                        }
                                    }
                                    for entity in std::mem::take(&mut self.hierarchy.pending_soft_body_updates) {
                                        if let Some(settings) = self.hierarchy.soft_body_settings.get(&entity).cloned() {
                                            self.attach_soft_body_to_entity(entity, settings);
                                        }
                                    }
                                    if let Some(entity) = self.hierarchy.pending_remove_soft_body.take() {
                                        self.hierarchy.soft_body_settings.remove(&entity);
                                        self.soft_bodies.remove(entity, &mut self.scene);
                                    }

                                    for entity in std::mem::take(&mut self.hierarchy.pending_fluid_updates) {
                                        if self.node_canvas.script_running {
                                            if let (Some(settings), Some(slot)) = (
                                                self.entity_fluid_settings.get(&entity).cloned(),
                                                self.scene.transforms.slot_of(entity),
                                            ) {
                                                if let Err(error) = self.fluid_runtime.attach(
                                                    rhi,
                                                    &mut self.renderer,
                                                    slot as u64,
                                                    &settings,
                                                ) {
                                                    self.project.status_message = format!("Fluid Simulation update failed: {error:?}");
                                                    log::warn!("[Fluid] Could not rebuild solver for {:?}: {error:?}", entity);
                                                }
                                            }
                                        }
                                    }
                                    if let Some(entity) = self.hierarchy.pending_remove_fluid.take() {
                                        if let Some(slot) = self.scene.transforms.slot_of(entity) {
                                            self.fluid_runtime.remove(rhi, &mut self.renderer, slot as u64);
                                        }
                                        self.entity_fluid_settings.remove(&entity);
                                        self.entity_primitives.insert(entity, SavedPrimitiveKind::SceneEntity);
                                        self.project.dirty = true;
                                        self.has_uncommitted_edit = true;
                                    }

                                    if let Some(asset_path) = self.hierarchy.pending_open_material_graph.take() {
                                        match self.assets.load_material_document(&asset_path) {
                                            Ok(Some(document)) => {
                                                self.node_canvas.begin_material_graph_edit(
                                                    asset_path.clone(),
                                                    document.shader_graph,
                                                );
                                                self.show_panels = true;
                                                self.show_node_canvas = true;
                                                self.project.status_message = format!("Editing material shader graph: {asset_path}");
                                            }
                                            Ok(None) => {
                                                self.project.status_message = format!("Material asset not found: {asset_path}");
                                            }
                                            Err(error) => {
                                                self.project.status_message = error;
                                            }
                                        }
                                    }

                                    let pending = std::mem::take(&mut self.hierarchy.pending_material_assignments);
                                    let material_atlas_dirty = !pending.is_empty();
                                    for (entity, previous_id, asset_path) in pending {
                                        if asset_path.is_empty() {
                                            let Some((base_color, metallic, roughness, emissive)) = self.renderer.material_snapshot(previous_id) else {
                                                continue;
                                            };
                                            let textures = self.hierarchy.material_textures.get(&previous_id).cloned().unwrap_or_default();
                                            let detached_id = self.renderer.push_material(
                                                rhi,
                                                &PbrMaterialAsset {
                                                    name: "DetachedMaterial".into(),
                                                    base_color,
                                                    metallic,
                                                    roughness,
                                                    emissive,
                                                    ior: 1.5,
                                                    transmission: 0.0,
                                                },
                                            );
                                            for instance in self.scene.instances.iter_mut()
                                                .filter(|instance| instance.entity == entity && instance.material == previous_id)
                                            {
                                                instance.material = detached_id;
                                            }
                                            self.hierarchy.material_assets.remove(&(entity, previous_id));
                                            self.hierarchy.material_textures.insert(detached_id, textures);
                                            self.project.dirty = true;
                                            self.hierarchy.scene_modified = true;
                                            continue;
                                        }
                                        let cached_id = self.hierarchy.material_assets.iter()
                                            .find_map(|((_, material_id), path)| (path == &asset_path).then_some(*material_id));
                                        let material_id = if let Some(cached_id) = cached_id {
                                            cached_id
                                        } else {
                                            match self.assets.load_material_document(&asset_path) {
                                                Ok(Some(document)) => {
                                                    let material_id = self.renderer.push_material(
                                                        rhi,
                                                        &PbrMaterialAsset {
                                                            name: document.name.clone(),
                                                            base_color: document.base_color_factor,
                                                            metallic: document.metallic_factor,
                                                            roughness: document.roughness_factor,
                                                            emissive: document.emissive_factor,
                                                            ior: 1.5,
                                                            transmission: 0.0,
                                                        },
                                                    );
                                                    self.hierarchy.material_textures.insert(material_id, document.textures);
                                                    if let Some(graph) = document.shader_graph.as_ref() {
                                                        if let Err(error) = apply_static_material_graph(
                                                            &mut self.renderer, rhi, material_id, graph,
                                                        ) {
                                                            self.project.status_message = format!(
                                                                "Material loaded with standard PBR values; graph not CPU-evaluable: {error}"
                                                            );
                                                        }
                                                    }
                                                    material_id
                                                }
                                                Ok(None) => {
                                                    self.project.status_message = format!("Material asset not found: {asset_path}");
                                                    continue;
                                                }
                                                Err(error) => {
                                                    self.project.status_message = error;
                                                    continue;
                                                }
                                            }
                                        };
                                        #[cfg(target_os = "windows")]
                                        if let Ok(Some(document)) = self.assets.load_material_document(&asset_path) {
                                            self.activate_video_material(
                                                rhi,
                                                material_id,
                                                &asset_path,
                                                document.video.as_ref(),
                                            );
                                        }
                                        let mut assigned = false;
                                        for instance in self.scene.instances.iter_mut()
                                            .filter(|instance| instance.entity == entity && instance.material == previous_id)
                                        {
                                            instance.material = material_id;
                                            assigned = true;
                                        }
                                        if assigned {
                                            self.hierarchy.material_assets.remove(&(entity, previous_id));
                                            self.hierarchy.material_assets.insert((entity, material_id), asset_path);
                                            self.project.dirty = true;
                                            self.hierarchy.scene_modified = true;
                                        }
                                    }
                                    let pending_material_creations =
                                        std::mem::take(&mut self.hierarchy.pending_create_material_assets);
                                    for (entity, material_id) in pending_material_creations {
                                        let Some((base_color, metallic, roughness, emissive)) =
                                            self.renderer.material_snapshot(material_id)
                                        else {
                                            continue;
                                        };
                                        let object_name = self.scene.entities.get(entity)
                                            .map(|meta| meta.name.clone())
                                            .unwrap_or_else(|| "SceneObject".into());
                                        let asset_path = match self.assets.create_pbr_material(
                                            &format!("{object_name}_Material")
                                        ) {
                                            Ok(path) => path,
                                            Err(error) => {
                                                self.project.status_message = error;
                                                continue;
                                            }
                                        };
                                        let mut document = PbrMaterialDocument::new_pbr(
                                            format!("{object_name}_Material")
                                        );
                                        document.base_color_factor = base_color;
                                        document.metallic_factor = metallic;
                                        document.roughness_factor = roughness;
                                        document.emissive_factor = emissive;
                                        document.textures = self.hierarchy.material_textures
                                            .get(&material_id).cloned().unwrap_or_default();
                                        match self.assets.save_material_document(&asset_path, &document) {
                                            Ok(()) => {
                                                self.hierarchy.material_assets.insert(
                                                    (entity, material_id),
                                                    asset_path.clone(),
                                                );
                                                self.project.dirty = true;
                                                self.hierarchy.scene_modified = true;
                                                self.project.status_message = format!(
                                                    "Created material asset: {asset_path}"
                                                );
                                            }
                                            Err(error) => {
                                                self.project.status_message = error;
                                            }
                                        }
                                    }

                                    let edited_materials = std::mem::take(&mut self.hierarchy.pending_material_edits);
                                    for material_id in edited_materials {
                                        let Some(asset_path) = self.hierarchy.material_assets.iter()
                                            .find_map(|((_, id), path)| (*id == material_id).then(|| path.clone()))
                                        else {
                                            continue;
                                        };
                                        let Some((base_color, metallic, roughness, emissive)) = self.renderer.material_snapshot(material_id) else {
                                            continue;
                                        };
                                        if let Ok(Some(mut document)) = self.assets.load_material_document(&asset_path) {
                                            document.base_color_factor = base_color;
                                            document.metallic_factor = metallic;
                                            document.roughness_factor = roughness;
                                            document.emissive_factor = emissive;
                                            document.textures = self.hierarchy.material_textures.get(&material_id).cloned().unwrap_or_default();
                                            if let Err(error) = self.assets.save_material_document(&asset_path, &document) {
                                                self.project.status_message = error;
                                            } else {
                                                self.project.status_message = format!("Updated shared material: {asset_path}");
                                            }
                                        }
                                    }
                                    if material_atlas_dirty {
                                        crate::ui::hierarchy::sync_material_texture_atlas(
                                            &mut self.renderer,
                                            rhi,
                                            &self.hierarchy.material_textures,
                                            &self.assets,
                                        );
                                    }
                                });
                        });
                }

                if self.show_render_panel || self.show_assets_panel {
                    // Match the working Hierarchy dock: one resizable SidePanel with
                    // one full-height scroll viewport. The old nested Render scroll area
                    // gave only that subsection a width-responsive viewport; Assets and
                    // its inner scroll area were laid out independently.
                    let viewport_width = ctx.screen_rect().width().max(1.0);
                    let right_min_width = (viewport_width * 0.22).min(300.0);
                    let right_max_width = (viewport_width * 0.38).min(520.0).max(right_min_width);
                    let right_default_width =
                        (viewport_width * 0.27).clamp(right_min_width, right_max_width);
                    egui::SidePanel::right("right_inspector_panel")
                        .default_width(right_default_width)
                        .width_range(right_min_width..=right_max_width)
                        .resizable(true)
                        .show(ctx, |ui| {
                            let panel_clip = ui.max_rect().intersect(ui.clip_rect());
                            ui.set_clip_rect(panel_clip);
                            // SidePanel is laid out after the bottom Output dock.
                            // Use the remaining available height, not the full screen
                            // height, so Inspector content can never occupy Output space.
                            let panel_height = ui.available_height().min(panel_clip.height()).max(1.0);
                            egui::ScrollArea::vertical()
                                .id_salt("right_dock_outer_scroll")
                                .max_height(panel_height)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let content_width = ui.available_width().max(1.0);
                                    // Constrain the content UI to the actual dock viewport.
                                    // A min-width alone lets long controls expand the scroll
                                    // content beyond the resized panel and paint outside it.
                                    ui.set_min_width(content_width);
                                    ui.set_max_width(content_width);

                                    if self.show_render_panel {
                                        let before_render = (
                                            self.renderer.settings.enable_hiz_occlusion,
                                            self.renderer.settings.enable_ssr,
                                            self.renderer.settings.enable_contact_shadows,
                                            self.renderer.settings.enable_postfx,
                                            self.renderer.settings.enable_bloom,
                                            self.renderer.settings.enable_fxaa,
                                            self.renderer.settings.enable_motion_blur,
                                            self.renderer.settings.pcss_softness.to_bits(),
                                            self.renderer.settings.bloom_strength.to_bits(),
                                            self.renderer.settings.motion_blur_strength.to_bits(),
                                            self.renderer.settings.exposure.to_bits(),
                                            self.renderer.settings.cull_mode,
                                        );
                                        draw_render_controls(ui, &mut self.renderer.settings);
                                        let after_render = (
                                            self.renderer.settings.enable_hiz_occlusion,
                                            self.renderer.settings.enable_ssr,
                                            self.renderer.settings.enable_contact_shadows,
                                            self.renderer.settings.enable_postfx,
                                            self.renderer.settings.enable_bloom,
                                            self.renderer.settings.enable_fxaa,
                                            self.renderer.settings.enable_motion_blur,
                                            self.renderer.settings.pcss_softness.to_bits(),
                                            self.renderer.settings.bloom_strength.to_bits(),
                                            self.renderer.settings.motion_blur_strength.to_bits(),
                                            self.renderer.settings.exposure.to_bits(),
                                            self.renderer.settings.cull_mode,
                                        );
                                        if before_render != after_render {
                                            self.project.dirty = true;
                                            self.has_uncommitted_edit = true;
                                        }
                                    }

                                    if self.show_render_panel && self.show_assets_panel {
                                        ui.separator();
                                    }
                                    if self.show_assets_panel {
                                        self.assets_panel.camera_targets = self.scene.scene_cameras.iter()
                                            .filter(|(_, camera)| camera.enabled)
                                            .map(|(_, camera)| camera.target.clone())
                                            .filter(|target| !target.trim().is_empty())
                                            .collect();
                                        self.assets_panel.camera_targets.sort();
                                        self.assets_panel.camera_targets.dedup();
                                        let act = self.assets_panel.draw(
                                            ui,
                                            &mut self.assets,
                                            &self.cinematic_paths,
                                            &mut self.projectile_assets,
                                            self.active_cinematic_path_id,
                                        );
                                        #[cfg(target_os = "windows")]
                                        {
                                            let changed_video_assets = std::mem::take(
                                                &mut self.assets_panel.pending_video_material_updates
                                            );
                                            for asset_path in changed_video_assets {
                                                if let Ok(Some(document)) = self.assets.load_material_document(&asset_path) {
                                                    let mut material_ids: Vec<MaterialId> = self.hierarchy.material_assets
                                                        .iter()
                                                        .filter_map(|((_, id), path)| (path == &asset_path).then_some(*id))
                                                        .collect();
                                                    material_ids.sort_unstable_by_key(|id| id.0);
                                                    material_ids.dedup();
                                                    for material_id in material_ids {
                                                        self.activate_video_material(
                                                            rhi,
                                                            material_id,
                                                            &asset_path,
                                                            document.video.as_ref(),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                        if !matches!(act, AssetsPanelAction::None) {
                                            self.pending_asset_action = act;
                                        }
                                    }
                                });
                        });
                }

            }

            if (self.node_canvas_fullscreen || (self.show_panels && self.show_node_canvas))
                && !self.subscript_window.is_open
            {
                // The graph dock belongs to the central editor column. Keep it
                // out of egui's full-width bottom-panel layout so it cannot
                // cover hierarchy or inspector content.
                let available = ctx.available_rect();
                let min_height = available.height().min(180.0);
                let max_height = (available.height() * 0.65)
                    .max(min_height)
                    .min(available.height());
                self.node_canvas_panel_height = self
                    .node_canvas_panel_height
                    .clamp(min_height, max_height);

                let panel_rect = if self.node_canvas_fullscreen {
                    available
                } else {
                    egui::Rect::from_min_max(
                        egui::pos2(
                            available.left(),
                            available.bottom() - self.node_canvas_panel_height,
                        ),
                        available.right_bottom(),
                    )
                };
                node_viewport_rect = Some(egui::Rect::from_min_max(
                    available.left_top(),
                    egui::pos2(available.right(), panel_rect.top()),
                ));

                egui::Area::new(egui::Id::new("node_graph_panel_area"))
                    // .order(egui::Order::Foreground)
                    .order(egui::Order::Middle)
                    .fixed_pos(panel_rect.min)
                    .constrain(false)
                    .fade_in(false)
                    .show(ctx, |ui| {
                        ui.set_min_size(panel_rect.size());
                        ui.set_max_size(panel_rect.size());
                        let panel_clip = ui.clip_rect().intersect(panel_rect);
                        ui.set_clip_rect(panel_clip);
                        ui.painter()
                            .with_clip_rect(panel_clip)
                            .rect_filled(
                                panel_rect,
                                0.0,
                                egui::Color32::from_rgb(21, 24, 31),
                            );

                        if self.node_canvas_fullscreen {
                            ui.horizontal(|ui| {
                                if ui.button("← Back to Editor").clicked() {
                                    self.node_canvas_fullscreen = false;
                                }
                                ui.strong("VM / Shader Editor");
                            });
                            ui.separator();
                        }
                        if !self.node_canvas_fullscreen {
                        let (grip_rect, grip_response) = ui.allocate_exact_size(
                            egui::vec2(panel_rect.width(), 10.0),
                            egui::Sense::drag(),
                        );
                        let grip_color = if grip_response.hovered() || grip_response.dragged() {
                            egui::Color32::from_rgb(120, 190, 235)
                        } else {
                            egui::Color32::from_rgb(68, 78, 100)
                        };
                        ui.painter().line_segment(
                            [
                                egui::pos2(grip_rect.center().x - 24.0, grip_rect.center().y),
                                egui::pos2(grip_rect.center().x + 24.0, grip_rect.center().y),
                            ],
                            egui::Stroke::new(2.0_f32, grip_color),
                        );
                        if grip_response.hovered() || grip_response.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                        }
                        if grip_response.dragged() {
                            if let Some(pointer) = grip_response.interact_pointer_pos() {
                                self.node_canvas_panel_height = (available.bottom() - pointer.y)
                                    .clamp(min_height, max_height);
                                ui.ctx().request_repaint();
                            }
                        }
                        }

                        let selected_entity = self.hierarchy.selected_entity;
                        let selected_object_name = selected_entity
                            .and_then(|entity| self.scene.entities.get(entity))
                            .map(|meta| meta.name.clone());
                        let material_choices: Vec<(String, String)> = selected_entity
                            .map(|entity| {
                                self.scene.instances.iter()
                                    .filter(|instance| instance.entity == entity)
                                    .enumerate()
                                    .filter_map(|(slot, instance)| {
                                        self.hierarchy.material_assets
                                            .get(&(entity, instance.material))
                                            .map(|path| (
                                                format!("Mesh {} — {}", slot + 1, path),
                                                path.clone(),
                                            ))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        self.node_canvas.draw_with_material_context(
                            ui,
                            &mut self.assets,
                            selected_object_name.as_deref(),
                            &material_choices,
                        );
                    });
            }

            if self.show_package_config_popup {
                let mut open = self.show_package_config_popup;
                let mut close_clicked = false;
                egui::Window::new("Package Toolchain Configuration")
                    .open(&mut open)
                    .resizable(true)
                    .default_width(560.0)
                    .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::same(16.0)))
                    .show(ctx, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.label("Set up the external toolchains used by platform packaging.");
                        ui.separator();
                        ui.collapsing("Windows / Desktop", |ui| {
                            ui.label("Desktop icon file (.ico, .png or .icns; optional)");
                            ui.add(egui::TextEdit::singleline(&mut self.package_config.desktop_icon_path)
                                .desired_width(f32::INFINITY));
                            match self.package_config.validate_desktop_icon() {
                                Ok(Some(_)) => { ui.colored_label(egui::Color32::LIGHT_GREEN, "Icon file validated; copied into desktop package output"); }
                                Ok(None) => { ui.colored_label(egui::Color32::GRAY, "No custom icon selected"); }
                                Err(e) => { ui.colored_label(egui::Color32::YELLOW, e); }
                            }
                            ui.checkbox(&mut self.package_config.desktop_start_fullscreen, "Start desktop app in fullscreen");
                            ui.small("Fullscreen startup is applied by the desktop window backend on supported platforms.");
                        });
                        ui.separator();
                        ui.collapsing("Android", |ui| {
                            ui.label("Android SDK root");
                            ui.add(egui::TextEdit::singleline(&mut self.package_config.android_sdk_path)
                                .desired_width(f32::INFINITY));
                            match self.package_config.validate_android_sdk() {
                                Ok(_) => { ui.colored_label(egui::Color32::LIGHT_GREEN, "Valid Android SDK"); }
                                Err(e) => { ui.colored_label(egui::Color32::YELLOW, e); }
                            }
                            ui.separator();
                            ui.label("Android NDK root");
                            ui.add(egui::TextEdit::singleline(&mut self.package_config.android_ndk_path)
                                .desired_width(f32::INFINITY));
                            match self.package_config.validate_ndk() {
                                Ok(_) => { ui.colored_label(egui::Color32::LIGHT_GREEN, "Valid Android NDK"); }
                                Err(e) => { ui.colored_label(egui::Color32::YELLOW, e); }
                            }
                            ui.separator();
                            ui.label("Android Gradle project (auto-detected packages/android)");
                            ui.add(egui::TextEdit::singleline(&mut self.package_config.android_gradle_project)
                                .desired_width(f32::INFINITY));
                            let gradle_path = Path::new(self.package_config.android_gradle_project.trim());
                            if self.package_config.android_gradle_project.trim().is_empty() {
                                ui.colored_label(egui::Color32::GRAY, "Not configured — default is packages/android");
                            } else if gradle_path.is_absolute() && gradle_path.join("app").is_dir() {
                                ui.colored_label(egui::Color32::LIGHT_GREEN, "Android Gradle app folder found");
                            } else {
                                ui.colored_label(egui::Color32::YELLOW, "Expected an absolute path containing app/");
                            }
                            ui.separator();
                            ui.label("Google Play upload keystore");
                            ui.add(egui::TextEdit::singleline(&mut self.package_config.android_keystore_path)
                                .desired_width(f32::INFINITY));
                            ui.horizontal(|ui| {
                                ui.label("Key alias");
                                ui.add(egui::TextEdit::singleline(&mut self.package_config.android_key_alias)
                                    .desired_width(220.0));
                            });
                            ui.small("Keystore passwords are entered in the Android build popup and are never saved in this config.");
                        });
                        ui.separator();
                        ui.collapsing("Web / Emscripten", |ui| {
                            ui.label("Emscripten SDK root");
                            ui.add(egui::TextEdit::singleline(&mut self.package_config.emsdk_path)
                                .desired_width(f32::INFINITY));
                            match self.package_config.validate_emsdk() {
                                Ok(_) => { ui.colored_label(egui::Color32::LIGHT_GREEN, "Valid Emscripten SDK"); }
                                Err(e) => { ui.colored_label(egui::Color32::YELLOW, e); }
                            }
                        });
                        ui.separator();
                        ui.collapsing("Jolt Physics (shared)", |ui| {
                            ui.label("Jolt Physics repository (absolute path)");
                            ui.add(egui::TextEdit::singleline(&mut self.package_config.jolt_physics_path)
                                .desired_width(f32::INFINITY));
                            match self.package_config.validate_jolt() {
                                Ok(_) => { ui.colored_label(egui::Color32::LIGHT_GREEN, "Valid Jolt source tree"); }
                                Err(e) => { ui.colored_label(egui::Color32::YELLOW, e); }
                            }
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("Save Configuration").clicked() {
                                match self.package_config.save() {
                                    Ok(()) => self.package_status = "Package configuration saved.".into(),
                                    Err(e) => self.package_status = e,
                                }
                            }
                            if ui.button("Close").clicked() {
                                close_clicked = true;
                            }
                        });
                    });
                self.show_package_config_popup = open && !close_clicked;
            }

            if self.show_package_popup {
                let mut open = self.show_package_popup;
                let mut close_clicked = false;
                egui::Window::new("Export Project Bundle")
                    .open(&mut open)
                    .resizable(true)
                    .default_width(410.0)
                    .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::same(16.0)))
                    .show(ctx, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.label("Export a standalone project bundle (.voodoo.json + manifest + assets).");
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("Project Name:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.project.name)
                                        .desired_width(180.0),
                                )
                                .changed()
                            {
                                self.project.dirty = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Output Folder:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.package_output_dir)
                                    .desired_width(180.0),
                            );
                        });
                        ui.checkbox(&mut self.package_include_assets, "Copy assets/ into package");
                        ui.separator();
                        ui.label(format!(
                            "Bundle Summary: {} entities | {} lights | {} shader nodes | {} script nodes | {} assets",
                            self.scene.entities.len(),
                            self.scene.lights.len(),
                            self.node_canvas.shader_graph.nodes.len(),
                            self.node_canvas.script_graph.nodes.len(),
                            self.assets.entries.len()
                        ));
                        if !self.package_status.is_empty() {
                            ui.colored_label(
                                egui::Color32::from_rgb(120, 225, 155),
                                &self.package_status,
                            );
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("Build Package").clicked() {
                                self.pending_build_package = true;
                            }
                            if ui.button("Close").clicked() {
                                close_clicked = true;
                            }
                        });
                    });
                self.show_package_popup = open && !close_clicked;
            }

            if let Some(path) = self.pending_delete_project.clone() {
                let is_open_project = self.project.file_path.as_deref() == Some(path.as_str());
                let mut confirm_remove = false;
                let mut cancel_remove = false;
                egui::Window::new("Remove Saved Project?")
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label(format!("Permanently remove {path}?"));
                        if is_open_project {
                            ui.colored_label(
                                egui::Color32::YELLOW,
                                "This project is open. Removing its file will not close it; saving later will recreate the file.",
                            );
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new("Remove").color(egui::Color32::WHITE))
                                        .fill(egui::Color32::from_rgb(190, 35, 35)),
                                )
                                .clicked()
                            {
                                confirm_remove = true;
                            }
                            if ui.button("Cancel").clicked() {
                                cancel_remove = true;
                            }
                        });
                    });
                if confirm_remove {
                    match self.project.remove_saved_project(&path) {
                        Ok(()) => {}
                        Err(error) => self.project.status_message = error,
                    }
                    self.pending_delete_project = None;
                } else if cancel_remove {
                    self.pending_delete_project = None;
                }
            }

            if let Some(target) = self.package_target_popup {
                let mut open = true;
                let mut close_clicked = false;
                let title = match target {
                    PackageTarget::Windows => "Build Windows Package",
                    PackageTarget::Linux => "Build Linux Package",
                    PackageTarget::MacOS => "Build macOS Package",
                    PackageTarget::Android => "Build Android Editor Package (EXPERIMENTAL)",
                    PackageTarget::AndroidRuntime => "Build Android Runtime APK",
                    PackageTarget::AndroidTv => "Build Android TV Runtime APK",
                    PackageTarget::Web => "Build Web Package",
                    PackageTarget::WebEditor => "Build WebEditor Package (EXPERIMENTAL)",
                    PackageTarget::SteamDeck => "Build Steam Deck Package",
                    PackageTarget::RaspberryPi => "Build Raspberry Pi Package",
                };
                egui::Window::new(title)
                    .open(&mut open)
                    .resizable(true)
                    .default_width(490.0)
                    .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::same(16.0)))
                    .show(ctx, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        let (icon_key, icon_bytes, platform_label): (&str, &[u8], &str) = match target {
                            PackageTarget::Windows => (
                                "windows",
                                include_bytes!("../../../assets/icons/windows.png"),
                                "Windows Desktop",
                            ),
                            PackageTarget::Linux => (
                                "linux",
                                include_bytes!("../../../assets/icons/linux.webp"),
                                "Linux Desktop (x86_64)",
                            ),
                            PackageTarget::MacOS => (
                                "macos",
                                include_bytes!("../../../assets/icons/macos.png"),
                                "macOS App Bundle",
                            ),
                            PackageTarget::Android => (
                                "android",
                                include_bytes!("../../../assets/icons/android.png"),
                                "Android Editor",
                            ),
                            PackageTarget::AndroidRuntime => (
                                "android",
                                include_bytes!("../../../assets/icons/android.png"),
                                "Android Game Runtime",
                            ),
                            PackageTarget::AndroidTv => (
                                "android",
                                include_bytes!("../../../assets/icons/android.png"),
                                "Android TV",
                            ),
                            PackageTarget::Web => (
                                "html5",
                                include_bytes!("../../../assets/icons/html5.png"),
                                "HTML5 / Web",
                            ),
                            PackageTarget::WebEditor => (
                                "html5",
                                include_bytes!("../../../assets/icons/html5.png"),
                                "WebEditor",
                            ),
                            PackageTarget::SteamDeck => (
                                "steamdeck",
                                include_bytes!("../../../assets/icons/steamdeck.png"),
                                "Steam Deck / SteamOS",
                            ),
                            PackageTarget::RaspberryPi => (
                                "raspberrypi",
                                include_bytes!("../../../assets/icons/raspberrypi.png"),
                                "Raspberry Pi 4/5 · Linux ARM64",
                            ),
                        };
                        let platform_icon = self.package_icon_id(ui.ctx(), icon_key, icon_bytes);
                        ui.horizontal(|ui| {
                            if let Some(icon) = platform_icon {
                                ui.add(egui::Image::new((icon, egui::vec2(30.0, 30.0))));
                            }
                            ui.heading(platform_label);
                        });
                        ui.separator();
                        let output = match target {
                            PackageTarget::Windows => &mut self.package_windows_output,
                            PackageTarget::Linux => &mut self.package_linux_output,
                            PackageTarget::MacOS => &mut self.package_macos_output,
                            PackageTarget::Android => &mut self.package_android_output,
                            PackageTarget::AndroidRuntime => &mut self.package_android_runtime_output,
                            PackageTarget::AndroidTv => &mut self.package_android_tv_output,
                            PackageTarget::Web => &mut self.package_web_output,
                            PackageTarget::WebEditor => &mut self.package_web_editor_output,
                            PackageTarget::SteamDeck => &mut self.package_steamdeck_output,
                            PackageTarget::RaspberryPi => &mut self.package_raspberry_pi_output,
                        };
                        ui.label(if matches!(target, PackageTarget::Android | PackageTarget::AndroidRuntime | PackageTarget::AndroidTv) { "APK output folder (separate from Gradle project)" } else { "Output folder" });
                        ui.add(egui::TextEdit::singleline(output).desired_width(f32::INFINITY));
                        ui.small("Relative paths are resolved from the Voodoo Rust workspace root.");
                        if let Err(e) = package_path_status(output) {
                            ui.colored_label(egui::Color32::YELLOW, e);
                        } else {
                            ui.colored_label(egui::Color32::LIGHT_GREEN, "Output path looks valid (folder will be created)");
                        }
                        ui.separator();
                        match target {
                            PackageTarget::Windows => {
                                ui.label("Windows x64 · Cargo release profile");
                                ui.label("Application name");
                                ui.add(egui::TextEdit::singleline(&mut self.package_windows_app_name).desired_width(f32::INFINITY).hint_text("My Game"));
                                ui.small("Used for the packaged EXE filename, window title and desktop shortcut.");
                                ui.checkbox(&mut self.package_use_jolt, "Compile with Jolt Physics (jolt-cpp)");
                                if self.package_use_jolt {
                                    if let Err(e) = self.package_config.validate_jolt() {
                                        ui.colored_label(egui::Color32::YELLOW, e);
                                    } else {
                                        ui.colored_label(egui::Color32::LIGHT_GREEN, "Jolt path valid");
                                    }
                                }
                            }
                            PackageTarget::Linux => {
                                ui.label("Linux x86_64 · Cargo release profile");
                                ui.checkbox(&mut self.package_use_jolt, "Compile with Jolt Physics (jolt-cpp)");
                                ui.horizontal(|ui| {
                                    if ui.button("Validate toolchain").clicked() {
                                        match linux_package_toolchain_status() {
                                            Ok(()) => {
                                                self.can_build_linux = true;
                                                self.linux_toolchain_status = "Linux packaging toolchain ready.".into();
                                            }
                                            Err(error) => {
                                                self.can_build_linux = false;
                                                self.linux_toolchain_status = error;
                                            }
                                        }
                                    }
                                    if self.can_build_linux {
                                        ui.colored_label(egui::Color32::LIGHT_GREEN, "Ready");
                                    } else {
                                        ui.colored_label(egui::Color32::YELLOW, "Not ready");
                                    }
                                });
                                if self.can_build_linux {
                                    ui.label(self.linux_toolchain_status.as_str());
                                } else {
                                    ui.colored_label(egui::Color32::YELLOW, self.linux_toolchain_status.as_str());
                                }
                                ui.small("Windows cross-build requires x86_64-linux-gnu-gcc and the Rust x86_64-unknown-linux-gnu target.");
                                ui.small("Builds a standalone Linux binary and copies assets/ into the package folder.");
                            }
                            PackageTarget::MacOS => {
                                ui.label("macOS · Cargo release profile + .app bundle");
                                ui.checkbox(&mut self.package_use_jolt, "Compile with Jolt Physics (jolt-cpp)");
                                if !self.can_build_macos {
                                    ui.colored_label(egui::Color32::YELLOW, "Requires running the editor on macOS with Xcode SDK tools.");
                                }
                                ui.small("Creates VoodooRust.app with Info.plist and bundled assets/.");
                            }
                            PackageTarget::Android | PackageTarget::AndroidRuntime | PackageTarget::AndroidTv => {
                                ui.label(match target {
                                    PackageTarget::AndroidTv => "Standalone Android TV Runtime APK · Leanback + cargo-ndk + Gradle",
                                    PackageTarget::AndroidRuntime => "Standalone game APK · Runtime cdylib + Gradle",
                                    _ => "Android Editor APK · cargo-ndk + Gradle",
                                });
                                match self.package_config.validate_ndk() {
                                    Ok(_) => { ui.colored_label(egui::Color32::LIGHT_GREEN, "Android NDK ready"); }
                                    Err(e) => { ui.colored_label(egui::Color32::YELLOW, e); }
                                }
                                if target == PackageTarget::AndroidRuntime {
                                    ui.label("ABI: arm64-v8a (required for the standalone Runtime APK)");
                                    ui.label("Application ID suffix");
                                    ui.add(egui::TextEdit::singleline(&mut self.package_config.android_runtime_package_suffix)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("mygame"));
                                    // Keep the label response out of the surrounding UI block's return value.
                                    match self.package_config.validate_android_runtime_application_id() {
                                        Ok(application_id) => ui.colored_label(egui::Color32::LIGHT_GREEN, format!("Application ID: {application_id}")),
                                        Err(error) => ui.colored_label(egui::Color32::YELLOW, error),
                                    };
                                } else if target == PackageTarget::AndroidTv {
                                    egui::ComboBox::from_id_salt("android_tv_abi_selection")
                                        .selected_text(match self.package_android_tv_abi_selection {
                                            1 => "32-bit ARM only (armeabi-v7a)",
                                            2 => "64-bit ARM only (arm64-v8a)",
                                            _ => "Both 32-bit + 64-bit ARM (recommended)",
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(&mut self.package_android_tv_abi_selection, 0, "Both 32-bit + 64-bit ARM (recommended)");
                                            ui.selectable_value(&mut self.package_android_tv_abi_selection, 1, "32-bit ARM only (armeabi-v7a)");
                                            ui.selectable_value(&mut self.package_android_tv_abi_selection, 2, "64-bit ARM only (arm64-v8a)");
                                        });
                                    ui.small("Android selects the matching native library at install time. Both ABIs can ship in one APK.");
                                    ui.small("Your connected TV reports armeabi-v7a, so it requires the 32-bit option.");
                                } else {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(&mut self.package_android_arm64, "arm64-v8a");
                                        ui.checkbox(&mut self.package_android_armv7, "armeabi-v7a");
                                    });
                                }
                                ui.checkbox(&mut self.package_use_jolt, "Compile with Jolt Physics (jolt-cpp)");
                                if self.package_use_jolt {
                                    match self.package_config.validate_jolt() {
                                        Ok(_) => {
                                            ui.colored_label(egui::Color32::LIGHT_GREEN, "Jolt source path valid");
                                            if target == PackageTarget::AndroidRuntime {
                                                ui.small("Builds Jolt for arm64-v8a and links it into the standalone Runtime.");
                                            }
                                        }
                                        Err(error) => {
                                            ui.colored_label(egui::Color32::YELLOW, error);
                                        }
                                    }
                                }
                                if target == PackageTarget::AndroidRuntime {
                                    ui.colored_label(egui::Color32::LIGHT_GREEN, "Uses the standalone voodoo-runtime launcher — no Editor UI.");
                                    ui.small("Currently packages ARM64 (arm64-v8a) only. The open project and its registered assets are staged into the APK.");
                                }
                                ui.separator();
                                if target == PackageTarget::Android {
                                    ui.checkbox(&mut self.package_android_signing, "Create and sign Google Play AAB");
                                } else if target == PackageTarget::AndroidTv {
                                    ui.add_enabled(false, egui::Checkbox::new(
                                        &mut self.package_android_signing,
                                        "Google Play AAB (TV release signing not configured)",
                                    ));
                                }
                                if target == PackageTarget::Android && self.package_android_signing {
                                    ui.label(format!("Gradle project: {}", self.package_config.android_gradle_project));
                                    ui.label(format!("Keystore: {}", self.package_config.android_keystore_path));
                                    ui.label(format!("Alias: {}", self.package_config.android_key_alias));
                                    ui.horizontal(|ui| {
                                        ui.label("Keystore password");
                                        ui.add(egui::TextEdit::singleline(&mut self.package_android_password)
                                            .password(true)
                                            .desired_width(190.0));
                                    });
                                    ui.small("Builds app:bundleRelease and signs the resulting .aab for Google Play.");
                                } else if target == PackageTarget::AndroidTv {
                                    ui.colored_label(egui::Color32::LIGHT_GREEN, "Uses the standalone Runtime with a dedicated Leanback launcher.");
                                    ui.small("Builds an independent Android TV APK from the open project. No Editor UI is included.");
                                } else if target == PackageTarget::AndroidRuntime {
                                    ui.small("Builds a separate debug game APK from the currently open project. No Editor package or Editor UI is included.");
                                } else {
                                    ui.small("Builds a debug APK by default. Enable signing to create a Google Play AAB.");
                                }
                            }
                            PackageTarget::Web | PackageTarget::WebEditor => {
                                ui.label("WebAssembly · wasm32-unknown-emscripten · wasm-release");
                                if target == PackageTarget::WebEditor {
                                    ui.small("Editor browser build · isolated Cargo cache: target/web-editor");
                                }
                                match self.package_config.validate_emsdk() {
                                    Ok(_) => { ui.colored_label(egui::Color32::LIGHT_GREEN, "Emscripten SDK ready"); }
                                    Err(e) => { ui.colored_label(egui::Color32::YELLOW, e); }
                                }
                                if target == PackageTarget::Web {
                                    ui.add_enabled(
                                        self.package_use_jolt,
                                        egui::Checkbox::new(
                                            &mut self.package_run_web_worker,
                                            "Run in webworker",
                                        ),
                                    )
                                    .on_hover_text(
                                        "Runs the Web Runtime Jolt world in a dedicated browser worker. Requires Jolt Physics.",
                                    );
                                    if !self.package_use_jolt {
                                        ui.small("Enable Jolt Physics to use worker-owned HTML5 physics.");
                                    } else {
                                        ui.small("Physics simulation runs in a dedicated worker; rendering and Visual Script remain on the main thread.");
                                    }
                                    ui.checkbox(&mut self.package_use_jolt, "Compile Web Runtime with Jolt Physics (Emscripten)");
                                    if self.package_use_jolt {
                                        match self.package_config.validate_jolt() {
                                            Ok(_) => {
                                                ui.colored_label(egui::Color32::LIGHT_GREEN, "Jolt source path valid");
                                                ui.small("Build web/build-jolt-wasm.ps1 first; it must produce Build/WASM_Distribution/libJolt.a.");
                                            }
                                            Err(error) => {
                                                ui.colored_label(egui::Color32::YELLOW, error);
                                            }
                                        }
                                    }
                                }
                            }
                            PackageTarget::SteamDeck => {
                                ui.label("Steam Deck / Linux x86_64 · Cargo release profile");
                                ui.checkbox(&mut self.package_use_jolt, "Compile with Jolt Physics (jolt-cpp)");
                                ui.small("Builds a Linux x86_64 executable and copies assets/ into the package folder.");
                            }
                            PackageTarget::RaspberryPi => {
                                ui.label("Raspberry Pi 4/5 · aarch64-unknown-linux-gnu");
                                ui.checkbox(&mut self.package_use_jolt, "Compile with Jolt Physics (jolt-cpp)");
                                ui.small("Requires the aarch64-linux-gnu-gcc cross-compiler and the Rust aarch64-unknown-linux-gnu target.");
                                ui.small("Builds a 64-bit Linux executable and copies assets/ into the package folder.");
                            }
                        }
                        if !self.package_status.is_empty() {
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label("Build output");
                                if ui.button("Copy output").clicked() {
                                    ui.ctx().copy_text(self.package_status.clone());
                                }
                            });
                            egui::ScrollArea::vertical()
                                .max_height(140.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&self.package_status).monospace(),
                                        )
                                        .selectable(true),
                                    );
                                });
                        }
                        let (android_apk_output, android_apk_name) = match target {
                            PackageTarget::AndroidRuntime => (&self.package_android_runtime_output, "voodoo-runtime-debug.apk"),
                            PackageTarget::AndroidTv => (&self.package_android_tv_output, "voodoo-android-tv-debug.apk"),
                            _ => (&self.package_android_output, "voodoo-debug.apk"),
                        };
                        let android_apk_path = {
                            let output_dir = PathBuf::from(android_apk_output.trim());
                            let output_dir = if output_dir.is_absolute() {
                                output_dir
                            } else {
                                package_workspace_root().join(output_dir)
                            };
                            output_dir.join(android_apk_name)
                        };
                        if matches!(target, PackageTarget::Android | PackageTarget::AndroidRuntime | PackageTarget::AndroidTv) {
                            ui.separator();
                            ui.heading("USB Device Deployment");
                            ui.horizontal(|ui| {
                                if ui.add_enabled(!self.adb_task_running, egui::Button::new("Check devices")).clicked() {
                                    self.start_adb_device_scan();
                                }
                                if self.adb_task_running {
                                    ui.spinner();
                                }
                            });
                            let authorized_devices: Vec<String> = self.adb_devices
                                .iter()
                                .filter(|device| device.state == "device")
                                .map(|device| {
                                    match &device.model {
                                        Some(model) => format!("{} · {}", device.serial, model),
                                        None => device.serial.clone(),
                                    }
                                })
                                .collect();
                            egui::ComboBox::from_id_salt("android_adb_device")
                                .selected_text(if self.adb_selected_device.is_empty() {
                                    "Select connected device".to_owned()
                                } else {
                                    self.adb_devices.iter()
                                        .find(|device| device.serial == self.adb_selected_device)
                                        .map(|device| match &device.model {
                                            Some(model) => format!("{} · {}", device.serial, model),
                                            None => device.serial.clone(),
                                        })
                                        .unwrap_or_else(|| self.adb_selected_device.clone())
                                })
                                .show_ui(ui, |ui| {
                                    for device in self.adb_devices.iter().filter(|device| device.state == "device") {
                                        let label = match &device.model {
                                            Some(model) => format!("{} · {}", device.serial, model),
                                            None => device.serial.clone(),
                                        };
                                        ui.selectable_value(&mut self.adb_selected_device, device.serial.clone(), label);
                                    }
                                    for device in self.adb_devices.iter().filter(|device| device.state != "device") {
                                        ui.add_enabled(false, egui::Label::new(format!("{} · {}", device.serial, device.state)));
                                    }
                                });
                            ui.add_enabled_ui(
                                android_apk_path.is_file() && !self.adb_task_running && !self.adb_selected_device.is_empty(),
                                |ui| {
                                    if ui.button("Install & Launch on Device").clicked() {
                                        self.start_android_apk_deploy(target);
                                    }
                                },
                            );
                            if !android_apk_path.is_file() {
                                ui.small("Build the APK first to enable device installation.");
                            }
                            ui.label(egui::RichText::new(&self.adb_status).small());
                            ui.small("Requires Android USB debugging. Accept the RSA authorization prompt on the device.");
                            if !authorized_devices.is_empty() {
                                ui.small(format!("Authorized: {}", authorized_devices.join(", ")));
                            }
                        }
                        ui.separator();
                        let target_supported = match target {
                            PackageTarget::Linux => self.can_build_linux,
                            PackageTarget::MacOS => self.can_build_macos,
                            _ => true,
                        };
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!self.package_build_running && target_supported, egui::Button::new("Build")).clicked() {
                                self.pending_package_build = Some(target);
                            }
                            if self.package_build_running {
                                ui.spinner();
                                ui.label("Build running…");
                            }
                            if ui.button("Close").clicked() {
                                close_clicked = true;
                            }
                        });
                    });
                if !open || close_clicked {
                    self.package_target_popup = None;
                }
            }

            if self.show_customize_editor_popup {
                let mut open = self.show_customize_editor_popup;
                let mut close_clicked = false;
                let mut appearance_changed = false;
                egui::Window::new("Customize Editor")
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .default_width(390.0)
                    .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::same(16.0)))
                    .show(ctx, |ui| {
                        ui.heading("Editor Appearance");
                        ui.label("Customize the editor interface. Changes apply immediately.");
                        ui.separator();

                        ui.label("Color Theme");
                        egui::ComboBox::from_id_salt("editor_theme_choice")
                            .selected_text(&self.editor_theme)
                            .show_ui(ui, |ui| {
                                for theme in ["Dark", "Light", "Red", "Sky Blue"] {
                                    if ui.selectable_value(&mut self.editor_theme, theme.into(), theme).changed() {
                                        self.editor_accent_rgb = match theme {
                                            "Light" => [45, 105, 190],
                                            "Red" => [205, 55, 75],
                                            "Sky Blue" => [45, 155, 220],
                                            _ => [90, 125, 185],
                                        };
                                        appearance_changed = true;
                                    }
                                }
                            });

                        ui.add_space(8.0);
                        ui.label("Interface Font");
                        egui::ComboBox::from_id_salt("editor_font_choice")
                            .selected_text(&self.editor_font)
                            .show_ui(ui, |ui| {
                                for font in ["Proportional", "Monospace"] {
                                    if ui.selectable_value(&mut self.editor_font, font.into(), font).changed() {
                                        appearance_changed = true;
                                    }
                                }
                            });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label("Font Size");
                            if ui.add(egui::Slider::new(&mut self.editor_font_size, 9.0..=32.0).suffix(" px")).changed() {
                                appearance_changed = true;
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label("Custom Accent Color");
                            let mut color = egui::Color32::from_rgb(
                                self.editor_accent_rgb[0], self.editor_accent_rgb[1], self.editor_accent_rgb[2],
                            );
                            if ui.color_edit_button_srgba(&mut color).changed() {
                                self.editor_accent_rgb = [color.r(), color.g(), color.b()];
                                appearance_changed = true;
                            }
                        });
                        ui.label("Choose any accent color; it is saved automatically.");

                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("Reset Defaults").clicked() {
                                self.editor_theme = "Dark".into();
                                self.editor_font = "Proportional".into();
                                self.editor_font_size = 14.0;
                                self.editor_accent_rgb = [90, 125, 185];
                                appearance_changed = true;
                            }
                            if ui.button("Close").clicked() {
                                close_clicked = true;
                            }
                        });
                    });
                if close_clicked {
                    open = false;
                }
                self.show_customize_editor_popup = open;

                if appearance_changed {
                    apply_editor_appearance(
                        ctx,
                        &self.editor_theme,
                        &self.editor_font,
                        self.editor_font_size,
                        self.editor_accent_rgb,
                    );
                    save_editor_appearance(&EditorAppearanceConfig {
                        theme: self.editor_theme.clone(),
                        font: self.editor_font.clone(),
                        font_size: self.editor_font_size,
                        accent_rgb: self.editor_accent_rgb,
                    });
                }
            }

            if self.show_render_info_popup {
                let mut open = self.show_render_info_popup;
                egui::Window::new("Render info")
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .default_width(320.0)
                    .show(ctx, |ui| {
                        draw_render_info(ui, &self.renderer.stats);
                    });
                self.show_render_info_popup = open;
            }

            if self.show_about_popup {
                let mut open = self.show_about_popup;
                let mut close_clicked = false;
                let about_emblem = self.package_icon_id(
                    ctx,
                    "about-skull-emblem",
                    include_bytes!("../../../assets/Voodoo Rust Skull Emblem.png"),
                );
                egui::Window::new("About Voodoo Rust")
                    .open(&mut open)
                    .resizable(false)
                    .default_width(440.0)
                    .show(ctx, |ui| {
                        if let Some(texture) = about_emblem {
                            ui.vertical_centered(|ui| {
                                ui.add(egui::Image::new((texture, egui::vec2(360.0, 300.0))));
                            });
                        }
                        ui.heading("Voodoo Editor");
                        ui.label("Version 0.5.0 — Rust + WebGPU / Emdawn 3D Engine & Editor");
                        ui.label(format!("Author: {}", env!("CARGO_PKG_AUTHORS")));
                        ui.separator();
                        ui.label("Architecture:");
                        ui.small("• Flat SoA ECS Scene, Lights & Planar Water entities");
                        ui.small("• RHI GPU-Driven Forward/Deferred Pipeline (Hi-Z, PCSS, SSR, Bloom)");
                        ui.small("• Visual Scripting Bytecode VM & WGSL Node Graph (naga)");
                        ui.small("• Custom Kinematic AABB Solver & Rigid-Body Physics");
                        ui.small("• Web client run physics in a dedicated worker thread (Jolt WASM)");
                        ui.separator();
                        ui.label("Controls:");
                        ui.small("• Right-Drag: Orbit Camera | Scroll: Zoom");
                        ui.small("• Select: Click an object in the 3D viewport or Scene Hierarchy; drag X/Y/Z gizmo handles");
                        ui.small("• Undo / Redo: Ctrl+Z / Ctrl+Y (or Edit menu)");
                        ui.separator();
                        ui.label("Licenses & Asset Attribution:");
                        ui.small("• Engine Source: Apache-2.0 License");
                        ui.small("• API Docs: https://voodoo-editor.onrender.com/");
                        ui.small("• Editor source: https://github.com/zlatnaspirala/voodoo-editor");
                        ui.small(" ------------------------------");
                        ui.small("• Mixamo (mixamo.com): Character models & animation clips in assets/ are royalty-free assets provided by Adobe Mixamo under the Adobe General Terms of Use / Mixamo License (attribution: mixamo.com). Do not redistribute raw Mixamo source files as standalone stock assets.");
                        ui.separator();
                        if ui.button("Close").clicked() {
                            close_clicked = true;
                        }
                    });
                self.show_about_popup = open && !close_clicked;
            }

            self.subscript_window.draw(
                ctx,
                &mut self.scene,
                &mut self.entity_sub_scripts,
                &self.assets,
                &mut self.physics,
                &mut self.entity_physics_desc,
                &self.mesh_buckets,
                &mut self.controllers,
            );

            let viewport_rect = node_viewport_rect.unwrap_or_else(|| ctx.available_rect());
            let screen_rect = ctx.screen_rect();
            viewport_rect_out = Some(viewport_rect);
            screen_rect_out = Some(screen_rect);
            // The transform gizmo is an editor-only overlay. Keep calling it during
            // Play with no selection so any in-progress hover/drag state is cleared.
            let gizmo_selection = if self.node_canvas.script_running {
                None
            } else {
                self.hierarchy.selected_entity
            };
            if !self.subscript_window.is_open && self.gizmo.draw_and_interact(
                ctx,
                viewport_rect,
                screen_rect,
                gizmo_selection,
                &mut self.scene,
                &mut self.physics,
            ) {
                self.project.dirty = true;
                self.has_uncommitted_edit = true;
            }

            if !self.subscript_window.is_open && self.ui_canvas.enabled && !self.ui_canvas.elements.is_empty() {
                egui::Area::new(egui::Id::new("game_ui_overlay_area"))
                    .order(egui::Order::Middle)
                    .fixed_pos(viewport_rect.min)
                    .show(ctx, |ui| {
                        let overlay_clip = ui.clip_rect().intersect(viewport_rect);
                        ui.set_clip_rect(overlay_clip);
                        let (ui_event, clicked_ui_id) = self.ui_canvas.draw_overlay(
                            ui,
                            viewport_rect,
                            self.node_canvas.script_running,
                            self.hierarchy.selected_ui_element,
                            &mut self.ui_abs_rects_scratch,
                        );
                        if let Some(id) = clicked_ui_id {
                            self.hierarchy.selected_ui_element = Some(id);
                            self.hierarchy.selected_entity = None;
                        }
                        if let Some(ev) = ui_event {
                            self.pending_ui_events.push(ev);
                        }
                    });
            }

            if let Some(ref mut h) = hud_hook {
                h(self, ctx);
            }
        });
        self.hud_hook = hud_hook;

        if !self.pending_ui_events.is_empty() {
            let ui_events = std::mem::take(&mut self.pending_ui_events);
            for ev in ui_events {
                match ev {
                    UiInteractionEvent::Clicked { name, .. } => {
                        self.dispatch_ui_script_event(rhi, dt, name, true, 1.0, 1);
                    }
                    UiInteractionEvent::Toggled { name, is_on, .. } => {
                        self.dispatch_ui_script_event(
                            rhi,
                            dt,
                            name,
                            is_on,
                            if is_on { 1.0 } else { 0.0 },
                            2,
                        );
                    }
                    UiInteractionEvent::SliderChanged { name, value, .. } => {
                        self.dispatch_ui_script_event(rhi, dt, name, value > 0.5, value, 3);
                    }
                }
            }
        }

        if self.node_canvas.play_requested {
            self.node_canvas.play_requested = false;
            self.script_runtime_baseline = Some(self.scene.entities.keys().collect());
            // Snapshot every existing entity's local TRS and parent before gameplay.
            // Runtime physics/scripts may freely mutate these values until Stop.
            self.script_runtime_transform_baseline = Some(
                self.scene.entities.keys()
                    .filter_map(|entity| {
                        self.scene.transforms.local(entity).map(|transform| {
                            (entity, self.scene.transforms.parent(entity), transform)
                        })
                    })
                    .collect(),
            );
            self.script_runtime_light_baseline = Some(self.scene.lights.keys().collect());
            self.script_runtime_probe_baseline = Some(self.scene.probes.keys().collect());
            self.script_vm = ScriptVm::new();
            self.on_start_dispatched = false;
            voodoo_runtime::reset_sub_script_runtime(
                &mut self.entity_sub_script_vms,
                &mut self.sub_scripts_dispatched_loaded,
            );
            self.node_canvas.script_running = true;
            self.node_canvas.script_status = "VM running".into();
            let fluid_entities: Vec<(u64, voodoo_runtime::fluid::FluidSettings)> =
                self.entity_fluid_settings.iter().filter_map(|(entity, settings)| {
                    self.scene.transforms.slot_of(*entity).map(|slot| (slot as u64, settings.clone()))
                }).collect();
            for (key, settings) in fluid_entities {
                if let Err(error) = self.fluid_runtime.attach(rhi, &mut self.renderer, key, &settings) {
                    log::warn!("[Fluid] Could not start simulation entity {key}: {error:?}");
                }
            }
        }
        if self.node_canvas.stop_requested {
            // Restore original render instances before the Play-baseline cleanup
            // despawns every generated fracture fragment entity.
            self.fracture_runtime.restore_all(&mut self.scene);
            self.fracture_debris.clear(&mut self.scene);
            self.projectile_runtime.clear(&mut self.scene, &mut self.physics);
            self.fluid_runtime.clear(rhi, &mut self.renderer);
            self.node_canvas.stop_requested = false;
            self.node_canvas.script_running = false;
            self.script_vm = ScriptVm::new();
            self.on_start_dispatched = false;
            voodoo_runtime::reset_sub_script_runtime(
                &mut self.entity_sub_script_vms,
                &mut self.sub_scripts_dispatched_loaded,
            );
            if let Some(baseline) = self.script_runtime_baseline.take() {
                let baseline: std::collections::HashSet<EntityId> = baseline.into_iter().collect();
                let spawned: Vec<EntityId> = self.scene.entities.keys()
                    .filter(|entity| !baseline.contains(entity))
                    .collect();
                for entity in spawned {
                    self.despawn_entity_full(rhi, entity);
                }
                self.imported_animations.retain(|(_, entities, _, _, _, _, _)| {
                    entities.iter().any(|entity| self.scene.entities.contains_key(*entity))
                });
            }
            if let Some(baseline) = self.script_runtime_transform_baseline.take() {
                // Restore hierarchy first, then local TRS, so parented objects return
                // to the same edit-mode world transforms they had before Play.
                for (entity, parent, _) in &baseline {
                    if self.scene.entities.contains_key(*entity) {
                        let valid_parent = parent.filter(|parent| self.scene.entities.contains_key(*parent));
                        self.scene.set_parent(*entity, valid_parent);
                    }
                }
                for (entity, _, transform) in &baseline {
                    if self.scene.entities.contains_key(*entity) {
                        self.scene.transforms.set_local(*entity, *transform);
                    }
                }
                self.scene.transforms.propagate();

                // Rebuild scaled colliders when necessary, teleport every surviving
                // body to its restored world transform, and clear stale runtime velocity.
                for (entity, _, _) in &baseline {
                    if !self.scene.entities.contains_key(*entity) || !self.physics.has_body(*entity) {
                        continue;
                    }
                    let Some(world) = self.scene.transforms.world(*entity) else { continue; };
                    let (scale, rotation, translation) = world.to_scale_rotation_translation();
                    self.physics.sync_body_transform(
                        *entity,
                        Transform { translation, rotation, scale },
                    );
                    self.physics.teleport_body(*entity, translation, rotation);
                }
            }
            if let Some(baseline) = self.script_runtime_light_baseline.take() {
                let baseline: std::collections::HashSet<LightId> = baseline.into_iter().collect();
                let spawned: Vec<LightId> = self.scene.lights.keys()
                    .filter(|light| !baseline.contains(light))
                    .collect();
                for light in spawned { self.scene.lights.remove(light); }
            }
            if let Some(baseline) = self.script_runtime_probe_baseline.take() {
                let baseline: std::collections::HashSet<ProbeId> = baseline.into_iter().collect();
                let spawned: Vec<ProbeId> = self.scene.probes.keys()
                    .filter(|probe| !baseline.contains(probe))
                    .collect();
                for probe in spawned { self.scene.probes.remove(probe); }
            }
            self.scene.update_transforms(0.0);
            self.node_canvas.script_status = "VM stopped — runtime objects removed".into();
        }

        let fallback_rect = self.egui_ctx.screen_rect();
        let viewport_rect = viewport_rect_out.unwrap_or(fallback_rect);
        let screen_rect = screen_rect_out.unwrap_or(fallback_rect);
        let pointer_in_viewport = self.pointer_pos.map_or(false, |pos| {
            viewport_rect.contains(pos)
                && !self.egui_ctx.wants_pointer_input()
                && !self.gizmo.is_interacting()
        });
        if pointer_in_viewport
            && !self.node_canvas.script_running
            && self.cinematic_preview_previous_controller.is_none()
            && editor_zoom_delta.abs() > f32::EPSILON
        {
            let zoom = editor_zoom_delta.clamp(-20.0, 20.0) * 0.65;
            self.editor_camera.position += self.editor_camera.forward() * zoom;
            self.scene.camera.position = self.editor_camera.position;
        }
        let current_hit = if pointer_in_viewport {
            self.pointer_pos
                .and_then(|pos| pick_scene_mesh(&self.scene, pos, screen_rect))
        } else {
            None
        };

        if primary_clicked && pointer_in_viewport {
            if self.node_canvas.script_running && self.controllers.active == ControllerKind::FirstPerson {
                let controller_entity = self.entity_sub_scripts.iter()
                    .find(|(_, sub_script)| sub_script.is_controller)
                    .map(|(entity, _)| *entity);
                self.projectile_runtime.fire_controller(
                    controller_entity,
                    &mut self.scene,
                    &mut self.physics,
                    &mut self.renderer,
                    rhi,
                );
                let _ = self.projectile_runtime.take_pending_worker_registrations();
            }
            if let Some(hit) = current_hit {
                if self.node_canvas.script_running {
                    // In Play, a viewport click remains a gameplay On Ray Hit event.
                    self.dispatch_pointer_script_event(rhi, dt, EventKind::OnRayHit, hit, false);
                } else {
                    // In Edit mode, the same scene hit-test drives editor selection.
                    // The hierarchy and inspector already read this shared selection.
                    self.hierarchy.selected_entity = Some(hit.0);
                    self.hierarchy.selected_ui_element = None;
                }
            }
        }

        let previous_hit = self.last_hovered;
        if previous_hit.map(|hit| hit.0) != current_hit.map(|hit| hit.0) {
            if let Some(hit) = previous_hit {
                self.dispatch_pointer_script_event(rhi, dt, EventKind::OnHover, hit, false);
            }
            if let Some(hit) = current_hit {
                self.dispatch_pointer_script_event(rhi, dt, EventKind::OnHover, hit, true);
            }
        }
        self.last_hovered = current_hit;

        self.keys.clear_just_pressed();

        if self.hierarchy.scene_modified {
            self.hierarchy.scene_modified = false;
            self.project.dirty = true;
            self.has_uncommitted_edit = true;
        }
        if self.node_canvas.modified {
            self.node_canvas.modified = false;
            if let Some(asset_path) = self.node_canvas.editing_material_asset.clone() {
                let graph_texture = shader_graph_base_color_texture(&self.node_canvas.shader_graph)
                    .and_then(|path| {
                        let Some(path) = path else { return Ok(None); };
                        let is_texture_asset = self.assets.entries.iter().any(|entry| {
                            entry.kind == AssetKind::Texture && entry.rel_path == path
                        });
                        if !is_texture_asset {
                            return Err(format!("Texture Sample references a missing texture asset: {path}"));
                        }
                        match self.assets.decode_texture(&path) {
                            Ok(Some(_)) => Ok(Some(path)),
                            Ok(None) => Err(format!("Texture Sample asset could not be read: {path}")),
                            Err(error) => Err(format!("Texture Sample asset could not be decoded ({path}): {error}")),
                        }
                    });
                match self.assets.load_material_document(&asset_path) {
                    Ok(Some(mut document)) => {
                        // Migrate documents written by the first bridge: it stored the
                        // graph override directly in textures.base_color. If that value
                        // matches the previously saved graph output, it is safe to restore
                        // the original untextured base color.
                        let previous_graph_texture = document.shader_graph.as_ref()
                            .and_then(|graph| shader_graph_base_color_texture(graph).ok())
                            .flatten();
                        if graph_texture.as_ref().is_ok_and(Option::is_none)
                            && previous_graph_texture.as_ref().is_some_and(|previous| {
                                document.textures.base_color.as_ref() == Some(previous)
                            })
                        {
                            document.textures.base_color = None;
                        }
                        document.shader_graph = Some(self.node_canvas.shader_graph.clone());
                        match self.assets.save_material_document(&asset_path, &document) {
                            Ok(()) => {
                                let material_ids: Vec<MaterialId> = self.hierarchy.material_assets
                                    .iter()
                                    .filter_map(|((_, material_id), path)| {
                                        (path == &asset_path).then_some(*material_id)
                                    })
                                    .collect();
                                if material_ids.is_empty() {
                                    self.project.status_message = format!(
                                        "Saved shader graph, but no live renderer material is linked to {asset_path}"
                                    );
                                } else if let Err(error) = &graph_texture {
                                    self.project.status_message = format!(
                                        "Saved shader graph, but Texture Sample is not active: {error}"
                                    );
                                } else {
                                    // The graph texture is a live override only. Keep the
                                    // material document's base-color slot as its source of
                                    // truth so disconnecting the graph restores it.
                                    let graph_texture_path = graph_texture.as_ref().ok()
                                        .and_then(|path| path.as_deref());
                                    let mut material_texture_changed = false;
                                    for material_id in material_ids.iter().copied() {
                                        let mut textures = self.hierarchy.material_textures
                                            .get(&material_id).cloned().unwrap_or_default();
                                        material_texture_changed |= set_graph_base_color_texture(
                                            &mut textures,
                                            graph_texture_path,
                                            document.textures.base_color.as_deref(),
                                        );
                                        self.hierarchy.material_textures.insert(material_id, textures);
                                    }
                                    // Atlas packing/upload is expensive and replaces GPU atlas
                                    // resources. Do it only when the effective material texture
                                    // assignment changes, never for unrelated graph edits.
                                    // upload_material_texture_atlas updates existing GpuMaterial
                                    // slots in place. Stable-size atlas uploads preserve cached bind
                                    // groups; a size change invalidates only bindings using the old view.
                                    if material_texture_changed {
                                        crate::ui::hierarchy::sync_material_texture_atlas(
                                            &mut self.renderer,
                                            rhi,
                                            &self.hierarchy.material_textures,
                                            &self.assets,
                                        );
                                    }

                                    // Constant/math graph outputs (including Mix Color) must be
                                    // pushed into every live material slot when the graph is
                                    // edited, not only when the material asset is first assigned.
                                    // Texture Sample uses the dedicated atlas compatibility bridge
                                    // above and is intentionally excluded from CPU evaluation.
                                    let graph_texture_path = graph_texture.as_ref().ok()
                                        .and_then(|path| path.as_deref());
                                    if graph_texture_path.is_none() {
                                        let mut graph_apply_error = None;
                                        for material_id in material_ids.iter().copied() {
                                            if let Err(error) = apply_static_material_graph(
                                                &mut self.renderer,
                                                rhi,
                                                material_id,
                                                &self.node_canvas.shader_graph,
                                            ) {
                                                graph_apply_error.get_or_insert(error);
                                            }
                                        }
                                        if let Some(error) = graph_apply_error {
                                            self.project.status_message = format!(
                                                "Saved material graph, but live PBR output was not applied: {error}"
                                            );
                                        } else {
                                            self.project.status_message = format!(
                                                "Material graph applied to {} live material slot(s)",
                                                material_ids.len()
                                            );
                                        }
                                    } else {
                                        self.project.status_message = format!(
                                            "Texture Sample applied as PBR base color on {} material slot(s): {}",
                                            material_ids.len(), graph_texture_path.unwrap_or_default()
                                        );
                                    }
                                }
                            }
                            Err(error) => self.project.status_message = error,
                        }
                    }
                    Ok(None) => {
                        self.project.status_message = format!("Material asset not found: {asset_path}");
                    }
                    Err(error) => self.project.status_message = error,
                }
            } else {
                self.project.dirty = true;
            }
            self.has_uncommitted_edit = true;
        }

        // Apply graph context changes only after the dirty graph above has been persisted.
        if self.node_canvas.pending_close_material_graph {
            self.node_canvas.pending_close_material_graph = false;
            self.node_canvas.end_material_graph_edit();
        } else if let Some(asset_path) = self.node_canvas.pending_material_graph_switch.take() {
            if self.node_canvas.editing_material_asset.as_deref() != Some(asset_path.as_str()) {
                match self.assets.load_material_document(&asset_path) {
                    Ok(Some(document)) => {
                        self.node_canvas.begin_material_graph_edit(
                            asset_path.clone(),
                            document.shader_graph,
                        );
                        self.show_panels = true;
                        self.show_node_canvas = true;
                        self.project.status_message =
                            format!("Editing selected object material: {asset_path}");
                    }
                    Ok(None) => {
                        self.project.status_message =
                            format!("Material asset not found: {asset_path}");
                    }
                    Err(error) => self.project.status_message = error,
                }
            }
        }

        if let Some(kind) = self.hierarchy.pending_spawn_object.take() {
            self.spawn_editor_primitive(rhi, kind);
            self.project.dirty = true;
            self.has_uncommitted_edit = true;
        }

        if let Some(name) = self.hierarchy.pending_spawn_geometry.take() {
            self.spawn_editor_geometry(rhi, &name);
            self.project.dirty = true;
            self.has_uncommitted_edit = true;
        }

        if let Some(eid) = self.hierarchy.pending_create_subscript.take() {
            let root_name = self
                .scene
                .entities
                .get(eid)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| "Object".into());
            let ss = SubScriptData::new(&root_name, false);
            if let Ok(prog) = compile_visual_script(&ss.graph) {
                self.entity_compiled_sub_scripts.insert(eid, prog);
                self.entity_sub_script_vms.insert(eid, ScriptVm::new());
            }
            self.entity_sub_scripts.insert(eid, ss.clone());
            self.subscript_window.open_for_entity(eid, &ss);
            self.project.dirty = true;
            self.has_uncommitted_edit = true;
        }

        if let Some(eid) = self.hierarchy.pending_open_subscript.take() {
            if let Some(ss) = self.entity_sub_scripts.get(&eid).cloned() {
                self.subscript_window.open_for_entity(eid, &ss);
            }
        }

        if let Some(eid) = self.hierarchy.pending_delete_entity.take() {
            self.despawn_entity_full(rhi, eid);
            self.hierarchy.selected_entity = self.scene.entities.keys().next();
            self.project.dirty = true;
            self.has_uncommitted_edit = true;
        }

        if let Some(kind) = self.subscript_window.pending_add_child.take() {
            if let Some(root_eid) = self.subscript_window.active_root_entity {
                let root_name = self
                    .scene
                    .entities
                    .get(root_eid)
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| "Root".into());
                let child_count = self.scene.children_of(root_eid).len() + 1;
                let offset = Vec3::new((child_count as f32 * 1.5) - 1.5, 1.25, 0.0);
                let tr = Transform::from_position(offset);

                match kind {
                    PendingSpawnKind::SceneEntity => {
                        let name = format!("{root_name}_ChildEntity_{child_count}");
                        let eid = self.scene.spawn_entity(&name, tr, Some(root_eid));
                        self.entity_primitives.insert(eid, SavedPrimitiveKind::SceneEntity);
                        self.subscript_window.selected_child = Some(eid);
                    }
                    PendingSpawnKind::CameraTarget => {
                        let name = format!("{root_name}_ChildCamera_{child_count}");
                        let eid = self.scene.spawn_entity(&name, tr, Some(root_eid));
                        self.entity_primitives.insert(eid, SavedPrimitiveKind::SceneEntity);
                        self.scene.attach_scene_camera(eid, SceneCameraData {
                            target: format!("{}_camera_{child_count}", root_name.to_ascii_lowercase().replace(' ', "_")),
                            ..Default::default()
                        });
                        self.subscript_window.selected_child = Some(eid);
                    }
                    PendingSpawnKind::Cube => {
                        let name = format!("{root_name}_ChildCube_{child_count}");
                        let eid = self.scene.spawn_entity(&name, tr, Some(root_eid));
                        self.entity_primitives.insert(eid, SavedPrimitiveKind::Box);
                        let b = create_box(Vec3::splat(0.75));
                        let mesh = self.renderer.geometry.push_geometry(&b);
                        self.mesh_hull_points
                            .insert(mesh, b.vertices.iter().map(|v| v.position).collect());
                        self.mesh_buckets.insert(mesh, b.clone());
                let mat = self.renderer.push_material(
                            rhi,
                            &PbrMaterialAsset {
                                name: format!("{name}_Mat"),
                                base_color: [0.35, 0.75, 0.95, 1.0],
                                metallic: 0.2,
                                roughness: 0.4,
                                emissive: [0.0; 3],
                                ior: 1.5,
                                transmission: 0.0,
                            },
                        );
                        self.scene.attach_mesh(eid, mesh, mat, b.bounds);
                        let desc = BodyDesc {
                            shape: BodyShape::Box {
                                half_extents: Vec3::splat(0.75),
                            },
                            motion: MotionType::Kinematic,
                            mass: 2.0,
                            restitution: 0.3,
                        };
                        self.physics.add_body(eid, tr, desc.clone());
                        self.entity_physics_desc.insert(eid, desc);
                        self.subscript_window.selected_child = Some(eid);
                    }
                    PendingSpawnKind::Sphere => {
                        let name = format!("{root_name}_ChildSphere_{child_count}");
                        let eid = self.scene.spawn_entity(&name, tr, Some(root_eid));
                        self.entity_primitives
                            .insert(eid, SavedPrimitiveKind::Sphere);
                        let b = create_pbr_sphere(0.85, 24, 32);
                        let mesh = self.renderer.geometry.push_geometry(&b);
                        self.mesh_hull_points
                            .insert(mesh, b.vertices.iter().map(|v| v.position).collect());
                        self.mesh_buckets.insert(mesh, b.clone());
                        let mat = self.renderer.push_material(
                            rhi,
                            &PbrMaterialAsset {
                                name: format!("{name}_Mat"),
                                base_color: [0.95, 0.45, 0.35, 1.0],
                                metallic: 0.3,
                                roughness: 0.3,
                                emissive: [0.0; 3],
                                ior: 1.5,
                                transmission: 0.0,
                            },
                        );
                        self.scene.attach_mesh(eid, mesh, mat, b.bounds);
                        let desc = BodyDesc {
                            shape: BodyShape::Sphere { radius: 0.85 },
                            motion: MotionType::Kinematic,
                            mass: 2.0,
                            restitution: 0.4,
                        };
                        self.physics.add_body(eid, tr, desc.clone());
                        self.entity_physics_desc.insert(eid, desc);
                        self.subscript_window.selected_child = Some(eid);
                    }
                    PendingSpawnKind::Text3D => {
                        let name = format!("{root_name}_ChildText_{child_count}");
                        // Spawn the child first so its mesh and Text3D component share the same entity.
                        let eid = self.scene.spawn_entity(&name, tr, Some(root_eid));
                        let data = Text3DData::default();
                        let bucket = create_text_3d(&data.text, data.cell_size, data.depth, data.spacing);
                        let mesh = self.renderer.geometry.push_geometry(&bucket);
                        self.mesh_hull_points.insert(mesh, bucket.vertices.iter().map(|v| v.position).collect());
                        self.mesh_buckets.insert(mesh, bucket.clone());
                        let material = self.renderer.push_material(rhi, &PbrMaterialAsset {
                            name: format!("{name}_Mat"),
                            base_color: [0.92, 0.78, 0.42, 1.0],
                            metallic: 0.35,
                            roughness: 0.28,
                            emissive: [0.0; 3],
                            ior: 1.5,
                            transmission: 0.0,
                        });
                        self.scene.attach_mesh(eid, mesh, material, bucket.bounds);
                        self.scene.attach_text_3d(eid, data);
                        self.entity_primitives.insert(eid, SavedPrimitiveKind::Text3D);
                        self.subscript_window.selected_child = Some(eid);
                    }
                    PendingSpawnKind::FluidSimulation => {
                        let name = format!("{root_name}_ChildFluid_{child_count}");
                        let eid = self.scene.spawn_entity(&name, tr, Some(root_eid));
                        self.entity_primitives.insert(eid, SavedPrimitiveKind::FluidSimulation);
                        let mut settings = voodoo_runtime::fluid::FluidSettings::default();
                        settings.particle_count = 512;
                        settings.max_particles = 2048;
                        self.entity_fluid_settings.insert(eid, settings.clone());
                        self.subscript_window.selected_child = Some(eid);
                    }
                    PendingSpawnKind::PlanarWater => {
                        let name = format!("{root_name}_ChildWater_{child_count}");
                        let eid = self.scene.spawn_entity(&name, tr, Some(root_eid));
                        self.entity_primitives
                            .insert(eid, SavedPrimitiveKind::PlanarWater);
                        self.subscript_window.selected_child = Some(eid);
                    }
                }
                self.scene.transforms.propagate();
                self.project.dirty = true;
                self.has_uncommitted_edit = true;
            }
        }

        if self.subscript_window.pending_add_child_light {
            self.subscript_window.pending_add_child_light = false;
            if let Some(root_eid) = self.subscript_window.active_root_entity {
                let root_name = self
                    .scene
                    .entities
                    .get(root_eid)
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| "Root".into());
                let child_count = self.scene.children_of(root_eid).len() + 1;
                let light = LightData {
                    kind: LightKind::Point,
                    position: Vec3::new(0.0, 2.5, 0.0),
                    color: Vec3::new(1.0, 0.85, 0.5),
                    intensity: 7.5,
                    range: 22.0,
                    casts_shadows: false,
                    ..Default::default()
                };
                let eid = self
                    .scene
                    .spawn_light(format!("{root_name}_ChildLight_{child_count}"), light);
                self.scene.set_parent(eid, Some(root_eid));
                self.scene
                    .transforms
                    .set_local(eid, Transform::from_position(Vec3::new(0.0, 2.5, 0.0)));
                self.entity_primitives
                    .insert(eid, SavedPrimitiveKind::Light);
                self.subscript_window.selected_child = Some(eid);
                self.scene.transforms.propagate();
                self.project.dirty = true;
                self.has_uncommitted_edit = true;
            }
        }

        if let Some(child_eid) = self.subscript_window.pending_delete_child.take() {
            self.despawn_entity_full(rhi, child_eid);
            self.subscript_window.selected_child = self.subscript_window.active_root_entity;
            self.project.dirty = true;
            self.has_uncommitted_edit = true;
        }

        if self.subscript_window.pending_compile {
            self.subscript_window.pending_compile = false;
            if let Some(root_eid) = self.subscript_window.active_root_entity {
                if let Some(ss) = self.entity_sub_scripts.get(&root_eid) {
                    match compile_visual_script(&ss.graph) {
                        Ok(program) => {
                            self.entity_compiled_sub_scripts.insert(root_eid, program);
                            self.project.status_message = "Sub-script compiled and installed.".into();
                        }
                        Err(error) => {
                            self.entity_compiled_sub_scripts.remove(&root_eid);
                            self.entity_sub_script_vms.remove(&root_eid);
                            self.sub_scripts_dispatched_loaded.remove(&root_eid);
                            self.project.status_message = format!("Sub-script compile failed; execution disabled: {error}");
                        }
                    }
                }
            }
        }

        if self.subscript_window.pending_close {
            self.subscript_window.pending_close = false;
            self.subscript_window.is_open = false;
            if let Some(root_eid) = self.subscript_window.active_root_entity.take() {
                if let Some(ss) = self.entity_sub_scripts.get_mut(&root_eid) {
                    ss.graph = self.subscript_window.node_canvas.script_graph.clone();
                    match compile_visual_script(&ss.graph) {
                        Ok(program) => {
                            self.entity_compiled_sub_scripts.insert(root_eid, program);
                        }
                        Err(error) => {
                            self.entity_compiled_sub_scripts.remove(&root_eid);
                            self.entity_sub_script_vms.remove(&root_eid);
                            self.sub_scripts_dispatched_loaded.remove(&root_eid);
                            self.project.status_message = format!("Sub-script compile failed; execution disabled: {error}");
                        }
                    }
                }
            }
        }

        match std::mem::replace(&mut self.pending_asset_action, AssetsPanelAction::None) {
            AssetsPanelAction::None => {}
            AssetsPanelAction::ProjectileAssetsChanged => {
                self.project.dirty = true;
                self.has_uncommitted_edit = true;
            }
            AssetsPanelAction::CreateProjectileAsset => {
                let id = self.projectile_assets.iter()
                    .map(|asset| asset.id)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1)
                    .max(1);
                let mut asset = SavedProjectileAsset::default();
                asset.id = id;
                asset.name = format!("Projectile {id}");
                self.projectile_assets.push(asset);
                self.project.dirty = true;
                self.has_uncommitted_edit = true;
            }
            AssetsPanelAction::SelectCinematicPath(path_id) => {
                if let Some(current) = self.cinematic_paths.iter_mut()
                    .find(|asset| asset.id == self.active_cinematic_path_id) {
                    current.path = self.controllers.cinematic.path.clone();
                }
                if let Some(selected) = self.cinematic_paths.iter()
                    .find(|asset| asset.id == path_id) {
                    self.controllers.cinematic.path = selected.path.clone();
                    self.active_cinematic_path_id = path_id;
                    self.controllers.cinematic.stop();
                    self.show_cinematic_path_popup = true;
                }
            }
            AssetsPanelAction::SpawnAsset(rel_path) => {
                self.spawn_asset_into_scene(rhi, &rel_path);
                self.project.dirty = true;
                self.has_uncommitted_edit = true;
            }
            AssetsPanelAction::AddScriptNode(rel_path, kind) => {
                let offset = self.node_canvas.script_graph.nodes.len() as f32 * 26.0;
                let pos = [240.0 + (offset % 300.0), 80.0 + (offset % 160.0)];
                let (sk, path_pin_idx) = match kind {
                    AssetKind::TerrainJson => (voodoo_graph::ScriptNodeKind::AddJsonTerrain, 1usize),
                    AssetKind::Texture => (voodoo_graph::ScriptNodeKind::SetTexture, 2usize),
                    AssetKind::AnimBvh => (voodoo_graph::ScriptNodeKind::LoadBvhAnim, 2usize),
                    AssetKind::ModelPly => (voodoo_graph::ScriptNodeKind::AddPlySplat, 1usize),
                    _ => (voodoo_graph::ScriptNodeKind::AddGlb, 1usize),
                };
                let nid = voodoo_graph::add_script_node(&mut self.node_canvas.script_graph, sk, pos);
                if let Some(n) = self.node_canvas.script_graph.node_mut(nid) {
                    if let Some(pin) = n.inputs.get_mut(path_pin_idx) {
                        pin.default_value = voodoo_graph::PinDefault::String(rel_path);
                    }
                }
                self.node_canvas.active_tab = GraphEditorTab::VisualScript;
                self.node_canvas.recompile_script();
                self.node_canvas.modified = true;
                self.show_panels = true;
                self.show_node_canvas = true;
                self.project.dirty = true;
                self.has_uncommitted_edit = true;
            }
        }

        if self.has_uncommitted_edit && !self.gizmo.is_dragging() && !self.egui_ctx.is_using_pointer()
        {
            self.commit_undo_step();
        }

        if self.pending_undo {
            self.pending_undo = false;
            self.perform_undo(rhi);
        }
        if self.pending_redo {
            self.pending_redo = false;
            self.perform_redo(rhi);
        }
        if self.pending_new_project {
            self.pending_new_project = false;
            self.reset_to_new_project(rhi);
        }
        if self.pending_save_project {
            self.pending_save_project = false;
            self.save_current_project();
        }
        if self.pending_build_package {
            self.pending_build_package = false;
            self.build_package_bundle();
        }
        if let Some(target) = self.pending_package_build.take() {
            self.start_platform_package_build(target);
        }
        if let Some(path) = self.pending_load_path.take() {
            self.load_project_from_path(rhi, &path);
        }

        if self.hierarchy.pending_terrain_export {
            self.hierarchy.pending_terrain_export = false;
            let mut doc = build_blocking_volumes_document(
                self.hierarchy.terrain_preset,
                self.hierarchy.terrain_height_scale,
            );
            for (idx, inst) in self.scene.instances.iter().enumerate() {
                let Some(meta) = self.scene.entities.get(inst.entity) else {
                    continue;
                };
                if meta.name.contains("Terrain") || meta.name.contains("Ground") || meta.name == "Floor" {
                    continue;
                }
                let tr = self.scene.transforms.local(inst.entity).unwrap_or_default();
                let (rx, ry, rz) = tr.rotation.to_euler(EulerRot::XYZ);
                let r = inst.local_bounds.radius.max(0.5);
                doc.volumes.push(VolumeJson {
                    id: format!("vol_voodoo_{idx}"),
                    name: meta.name.clone(),
                    category: "solid".into(),
                    position: tr.translation.to_array(),
                    rotation_deg: [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()],
                    rotation_rad: [rx, ry, rz],
                    scale: tr.scale.to_array(),
                    half_extents: [r, r, r],
                    local_min: [-r, -r, -r],
                    local_max: [r, r, r],
                    ambient_color: RgbColorJson::default(),
                    is_blend: false,
                    blend_alpha: 0.5,
                    physics: VolumePhysicsJson::default(),
                });
            }
            doc.count = doc.volumes.len();
            match export_blocking_volumes_json(&doc) {
                Ok(json) => {
                    self.hierarchy.terrain_json = json;
                    self.hierarchy.terrain_status =
                        format!("Exported {} vols, {} terrains", doc.count, doc.terrain_count);
                }
                Err(e) => self.hierarchy.terrain_status = format!("Error: {e}"),
            }
        }

        if let Some(doc) = self.hierarchy.pending_terrain_spawn.take() {
            spawn_blocking_volumes_document(
                rhi,
                &mut self.renderer,
                &mut self.scene,
                &mut self.physics,
                &mut self.mesh_hull_points,
                &mut self.mesh_buckets,
                &doc,
            );
        }

        // 4. Render 3D scene + egui overlay on single GPU command encoder
        let Ok(surface_view) = rhi.acquire_surface_view() else {
            return egui::PlatformOutput::default();
        };
        let mut encoder = rhi.create_command_encoder("VoodooFrame");
        if let Some(mut hook) = self.gpu_compute_hook.take() {
            hook(self, rhi, encoder.as_mut(), dt);
            self.gpu_compute_hook = Some(hook);
        }
        self.fluid_runtime.record_frame(rhi, &mut self.renderer, encoder.as_mut(), dt, self.node_canvas.script_running);
        self.renderer
            .render_frame(rhi, &self.scene, surface_view, encoder.as_mut());

        self.egui_renderer
            .update_textures(rhi, &full_output.textures_delta);
        let primitives = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        self.egui_renderer.render(
            rhi,
            encoder.as_mut(),
            surface_view,
            &primitives,
            [w, h],
            full_output.pixels_per_point,
        );

        rhi.submit_and_present(encoder, surface_view);
        full_output.platform_output
    }


    fn spawn_editor_geometry(&mut self,rhi:&mut dyn RhiDevice,name:&str) {
        let bucket=create_named_geometry(name);
        let mesh=self.renderer.geometry.push_geometry(&bucket);
        self.mesh_hull_points.insert(mesh,bucket.vertices.iter().map(|v|v.position).collect());
        self.mesh_buckets.insert(mesh,bucket.clone());
        let material=self.renderer.push_material(rhi,&PbrMaterialAsset{
            name:format!("{name}_Material"),base_color:[0.72,0.80,0.94,1.0],
            metallic:0.18,roughness:0.38,emissive:[0.0;3],ior:1.5,transmission:0.0,
        });
        let index=self.scene.entities.len();
        let transform=Transform::from_position(Vec3::new(0.0,2.5,0.0));
        let entity=self.scene.spawn_entity(format!("{name}_{index}"),transform,None);
        self.scene.attach_mesh(entity,mesh,material,bucket.bounds);
        self.hierarchy.selected_entity=Some(entity);
    }

    fn spawn_editor_primitive(&mut self, rhi: &mut dyn RhiDevice, kind: PendingSpawnKind) {
        match kind {
            PendingSpawnKind::SceneEntity => {
                let index = self.scene.entities.len();
                let transform = Transform::from_position(Vec3::ZERO);
                let entity = self.scene.spawn_entity(format!("SceneEntity_{index}"), transform, None);
                self.entity_primitives.insert(entity, SavedPrimitiveKind::SceneEntity);
                self.hierarchy.selected_entity = Some(entity);
            }
            PendingSpawnKind::CameraTarget => {
                let index = self.scene.entities.len();
                let name = format!("CameraTarget_{index}");
                let target = format!("camera_target_{index}");
                let transform = Transform::from_position(Vec3::ZERO);
                let entity = self.scene.spawn_entity(&name, transform, None);
                self.entity_primitives.insert(entity, SavedPrimitiveKind::SceneEntity);
                self.scene.attach_scene_camera(entity, SceneCameraData {
                    target,
                    ..Default::default()
                });
                self.hierarchy.selected_entity = Some(entity);
                self.project.status_message = format!("Created scene camera target '{name}'. Configure its transform and camera settings in the scene.");
            }
            PendingSpawnKind::Text3D => {
                let index = self.scene.entities.len();
                let name = format!("Text3D_{index}");
                let data = Text3DData::default();
                let bucket = create_text_3d(&data.text, data.cell_size, data.depth, data.spacing);
                let mesh = self.renderer.geometry.push_geometry(&bucket);
                self.mesh_hull_points.insert(mesh, bucket.vertices.iter().map(|v| v.position).collect());
                self.mesh_buckets.insert(mesh, bucket.clone());
                let material = self.renderer.push_material(rhi, &PbrMaterialAsset {
                    name: format!("{name}_Mat"),
                    base_color: [0.92, 0.78, 0.42, 1.0],
                    metallic: 0.35,
                    roughness: 0.28,
                    emissive: [0.0; 3],
                    ior: 1.5,
                    transmission: 0.0,
                });
                let transform = Transform::from_position(Vec3::new(0.0, 1.5, 0.0));
                let entity = self.scene.spawn_entity(&name, transform, None);
                self.scene.attach_mesh(entity, mesh, material, bucket.bounds);
                self.scene.attach_text_3d(entity, data);
                self.entity_primitives.insert(entity, SavedPrimitiveKind::Text3D);
                self.hierarchy.selected_entity = Some(entity);
                self.project.status_message = format!("Created editable 3D text '{name}'. Edit its content in the hierarchy inspector.");
            }
            PendingSpawnKind::FluidSimulation => {
                let index = self.scene.entities.len();
                let name = format!("FluidSimulation_{index}");
                let entity = self.scene.spawn_entity(
                    &name,
                    Transform::from_position(Vec3::ZERO),
                    None,
                );
                self.entity_primitives.insert(entity, SavedPrimitiveKind::FluidSimulation);
                let mut settings = voodoo_runtime::fluid::FluidSettings::default();
                settings.particle_count = 512;
                settings.max_particles = 2048;
                self.entity_fluid_settings.insert(entity, settings.clone());
                self.hierarchy.selected_entity = Some(entity);
                self.project.status_message = format!(
                    "Created Fluid Simulation '{name}'. Press Play to initialize its GPU solver; particle state is transient."
                );
            }
            PendingSpawnKind::PlanarWater => {
                let eid = self.scene.spawn_water_plane(WaterPlaneData::default());
                self.entity_primitives
                    .insert(eid, SavedPrimitiveKind::PlanarWater);
                self.hierarchy.selected_entity = Some(eid);
            }
            PendingSpawnKind::Cube => {
                let b = create_box(Vec3::splat(0.75));
                let mesh = self.renderer.geometry.push_geometry(&b);
                self.mesh_hull_points
                    .insert(mesh, b.vertices.iter().map(|v| v.position).collect());
                self.mesh_buckets.insert(mesh, b.clone());
                let mat = self.renderer.push_material(
                    rhi,
                    &PbrMaterialAsset {
                        name: "CubeMat".into(),
                        base_color: [0.82, 0.85, 0.90, 1.0],
                        metallic: 0.25,
                        roughness: 0.35,
                        emissive: [0.0; 3],
                        ior: 1.5,
                        transmission: 0.0,
                    },
                );
                let idx = self.scene.entities.len();
                let tr = Transform::from_position(Vec3::new(0.0, 2.5, 0.0));
                let eid = self.scene.spawn_entity(format!("Cube_{idx}"), tr, None);
                self.scene.attach_mesh(eid, mesh, mat, b.bounds);
                self.entity_primitives.insert(eid, SavedPrimitiveKind::Box);
                let body = BodyDesc {
                    shape: BodyShape::Box {
                        half_extents: Vec3::splat(0.75),
                    },
                    motion: MotionType::Dynamic,
                    mass: 1.0,
                    restitution: 0.3,
                };
                self.physics.add_body(eid, tr, body.clone());
                self.entity_physics_desc.insert(eid, body);
                let sub_script = SubScriptData::new(&format!("Cube_{idx}"), false);
                if let Ok(program) = compile_visual_script(&sub_script.graph) {
                    self.entity_compiled_sub_scripts.insert(eid, program);
                    self.entity_sub_script_vms.insert(eid, ScriptVm::new());
                }
                self.entity_sub_scripts.insert(eid, sub_script);
                self.hierarchy.selected_entity = Some(eid);
            }
            PendingSpawnKind::Sphere => {
                let b = create_pbr_sphere(1.0, 24, 36);
                let mesh = self.renderer.geometry.push_geometry(&b);
                self.mesh_hull_points
                    .insert(mesh, b.vertices.iter().map(|v| v.position).collect());
                self.mesh_buckets.insert(mesh, b.clone());
                let mat = self.renderer.push_material(
                    rhi,
                    &PbrMaterialAsset {
                        name: "SphereMat".into(),
                        base_color: [0.75, 0.85, 0.96, 1.0],
                        metallic: 0.65,
                        roughness: 0.22,
                        emissive: [0.0; 3],
                        ior: 1.5,
                        transmission: 0.0,
                    },
                );
                let idx = self.scene.entities.len();
                let tr = Transform::from_position(Vec3::new(0.0, 2.5, 0.0));
                let eid = self.scene.spawn_entity(format!("Sphere_{idx}"), tr, None);
                self.scene.attach_mesh(eid, mesh, mat, b.bounds);
                self.entity_primitives
                    .insert(eid, SavedPrimitiveKind::Sphere);
                self.hierarchy.selected_entity = Some(eid);
            }
        }
    }

    fn reset_to_new_project(&mut self, rhi: &mut dyn RhiDevice) {
        self.fluid_runtime.clear(rhi, &mut self.renderer);
        self.scene = Scene::new();
        self.physics.clear();
        self.imported_animations.clear();
        self.character_rigs.clear();
        self.hierarchy_hidden_entities.clear();
        self.entity_primitives.clear();
        self.entity_fluid_settings.clear();
        self.entity_physics_desc.clear();
        self.hierarchy.soft_body_settings.clear();
        self.hierarchy.destruction_meshes.clear();
        self.soft_bodies = SoftBodyRuntimeSystem::default();
        self.entity_sub_scripts.clear();
        self.entity_compiled_sub_scripts.clear();
        self.entity_sub_script_vms.clear();
        self.sub_scripts_dispatched_loaded.clear();
        self.node_canvas.set_shader_graph(voodoo_graph::demo_shader_graph());
        self.node_canvas.set_script_graph(voodoo_graph::NodeGraph::new());
        self.node_canvas.set_script_variables(Vec::new(), 1);
        self.node_canvas.modified = false;
        self.on_start_dispatched = false;

        let floor_b = create_plane(28.0, 16);
        let floor_mesh = self.renderer.geometry.push_geometry(&floor_b);
        self.mesh_hull_points.insert(
            floor_mesh,
            floor_b.vertices.iter().map(|v| v.position).collect(),
        );
        self.mesh_buckets.insert(floor_mesh, floor_b.clone());
        let stone_mat = self.renderer.push_material(
            rhi,
            &PbrMaterialAsset {
                name: "DarkBasalt".into(),
                base_color: [0.16, 0.18, 0.22, 1.0],
                metallic: 0.08,
                roughness: 0.42,
                emissive: [0.0; 3],
                ior: 1.5,
                transmission: 0.0,
            },
        );
        let ground_tr = Transform::from_position(Vec3::new(0.0, -0.2, 0.0));
        let ground = self.scene.spawn_entity("GroundStage", ground_tr, None);
        self.scene
            .attach_mesh(ground, floor_mesh, stone_mat, floor_b.bounds);
        let ground_body = BodyDesc {
            shape: BodyShape::Box {
                half_extents: Vec3::new(14.0, 0.2, 14.0),
            },
            motion: MotionType::Static,
            mass: 0.0,
            restitution: 0.0,
        };
        self.physics.add_body(ground, ground_tr, ground_body.clone());
        self.entity_physics_desc.insert(ground, ground_body);
        self.entity_primitives
            .insert(ground, SavedPrimitiveKind::Plane);

        self.scene.lights.clear();
        let sun_eid = self.scene.spawn_light("SunLight", LightData::default());
        self.entity_primitives
            .insert(sun_eid, SavedPrimitiveKind::Light);

        self.hierarchy.selected_entity = Some(ground);
        self.project.name = "Untitled".into();
        self.project.file_path = None;
        self.project.dirty = false;
        self.project.status_message = "New unsaved project".into();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.undo_baseline = self.capture_snapshot().ok();
        self.has_uncommitted_edit = false;
    }

    fn spawn_asset_into_scene(&mut self, rhi: &mut dyn RhiDevice, rel_path: &str) {
        let lower = rel_path.to_ascii_lowercase();
        if lower.ends_with(".json") {
            let Some(json_str) = self.assets.read_text(rel_path) else {
                self.project.status_message = format!("Failed reading assets/{rel_path}");
                return;
            };
            let Ok(doc) = import_blocking_volumes_json(&json_str) else {
                self.project.status_message = format!("Invalid terrain JSON: {rel_path}");
                return;
            };
            let slot = spawn_blocking_volumes_document(
                rhi,
                &mut self.renderer,
                &mut self.scene,
                &mut self.physics,
                &mut self.mesh_hull_points,
                &mut self.mesh_buckets,
                &doc,
            );
            if slot < self.scene.transforms.len() {
                self.hierarchy.selected_entity = Some(self.scene.transforms.entity_at_slot(slot));
            }
            self.project.status_message = format!("Spawned {rel_path}");
            return;
        }

        let cache_key = rel_path.trim().to_ascii_lowercase();
        if !self.imported_asset_cache.contains_key(&cache_key) {
            let Some(bytes) = self.assets.read_bytes(rel_path) else {
                self.project.status_message = format!("Failed reading assets/{rel_path}");
                return;
            };
            let Ok(imported) = decode_model_bytes(rel_path, &bytes) else {
                self.project.status_message = format!("Failed decoding assets/{rel_path}");
                return;
            };
            let mat_ids: Vec<_> = imported
                .materials
                .iter()
                .map(|m| self.renderer.push_material(rhi, m))
                .collect();
            let mesh_ids: Vec<_> = imported
                .meshes
                .iter()
                .map(|m| {
                    let id = self.renderer.geometry.push_geometry(&m.geometry);
                    self.mesh_hull_points.insert(
                        id,
                        m.geometry.vertices.iter().map(|v| v.position).collect(),
                    );
                    self.mesh_buckets.insert(id, m.geometry.clone());
                    id
                })
                .collect();
            let splat_ids: Vec<_> = imported
                .splats
                .iter()
                .map(|s| self.renderer.splats.push_cloud(&s.splats, s.bounds))
                .collect();
            self.imported_asset_cache.insert(
                cache_key.clone(),
                CachedModelAsset {
                    imported,
                    mesh_ids,
                    splat_ids,
                    mat_ids,
                },
            );
        }
        if let Some(cached) = self.imported_asset_cache.get(&cache_key) {
            for (mesh_index, mesh_id) in cached.mesh_ids.iter().enumerate() {
                self.mesh_asset_refs.insert(*mesh_id, SavedGeometryRef {
                    asset: asset_reference_path(rel_path),
                    mesh_index: Some(mesh_index),
                });
            }
            let mut node_entities: Vec<Option<EntityId>> =
                vec![None; cached.imported.nodes.len()];
            for (idx, node) in cached.imported.nodes.iter().enumerate() {
                let parent_eid = node
                    .parent
                    .and_then(|p| node_entities.get(p).copied().flatten());
                let eid = self.scene.spawn_entity(&node.name, node.transform, parent_eid);
                node_entities[idx] = Some(eid);
                for &mi in &node.mesh_indices {
                    let mesh_id = cached.mesh_ids[mi];
                    let mat_id = cached.mat_ids
                        [cached.imported.meshes[mi].material_index.min(cached.mat_ids.len() - 1)];
                    let bounds = cached.imported.meshes[mi].geometry.bounds;
                    self.scene.attach_mesh(eid, mesh_id, mat_id, bounds);
                }
                for &si in &node.splat_indices {
                    let splat_id = cached.splat_ids[si];
                    let bounds = cached.imported.splats[si].bounds;
                    self.scene.attach_splat(eid, splat_id, bounds);
                }
            }
            for (idx, node) in cached.imported.nodes.iter().enumerate() {
                if node.parent.is_some() {
                    if let Some(Some(eid)) = node_entities.get(idx) {
                        self.hierarchy_hidden_entities.insert(*eid);
                    }
                }
            }
            let resolved_entities: Vec<EntityId> = node_entities
                .into_iter()
                .map(|e| e.unwrap_or_default())
                .collect();
            if !cached.imported.skins.is_empty() {
                let root_index = cached.imported.nodes.iter()
                    .position(|node| node.parent.is_none()).unwrap_or(0);
                if let Some(&root_entity) = resolved_entities.get(root_index) {
                    self.character_rigs.push(CharacterRigData::new(
                        root_entity,
                        resolved_entities.clone(),
                        cached.imported.nodes.clone(),
                        cached.imported.skins.clone(),
                        asset_reference_path(rel_path),
                    ));
                }
            }
            for (idx, l) in cached.imported.lights.iter().enumerate() {
                let eid = self.scene.spawn_light(format!("Light_{idx}"), *l);
                self.entity_primitives
                    .insert(eid, SavedPrimitiveKind::Light);
            }
            for clip in &cached.imported.animations {
                self.imported_animations
                    .push((clip.clone(), resolved_entities.clone(), true, 0.0, 1.0, 0.0, true));
            }
        }
        if let Some((last_id, _)) = self
            .scene
            .entities
            .iter()
            .filter(|(id, _)| !self.hierarchy_hidden_entities.contains(id))
            .last()
        {
            self.hierarchy.selected_entity = Some(last_id);
        }
        self.project.status_message = format!("Spawned {rel_path}");
    }

    fn commit_undo_step(&mut self) {
        let current = match self.capture_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => { self.project.status_message = error; return; }
        };
        if let Some(prev) = self.undo_baseline.replace(current) {
            self.undo_stack.push(prev);
            if self.undo_stack.len() > 40 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
        self.has_uncommitted_edit = false;
    }

    fn perform_undo(&mut self, rhi: &mut dyn RhiDevice) {
        if self.has_uncommitted_edit {
            self.commit_undo_step();
        }
        let Some(prev) = self.undo_stack.last().cloned() else {
            return;
        };
        let current = match self.capture_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => { self.project.status_message = error; return; }
        };
        self.undo_stack.pop();
        self.redo_stack.push(current);
        self.restore_snapshot(rhi, &prev, true);
        self.undo_baseline = Some(prev);
        self.has_uncommitted_edit = false;
        self.project.status_message = format!("Undo ({} left)", self.undo_stack.len());
    }

    fn perform_redo(&mut self, rhi: &mut dyn RhiDevice) {
        let Some(next) = self.redo_stack.last().cloned() else {
            return;
        };
        let current = match self.capture_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => { self.project.status_message = error; return; }
        };
        self.redo_stack.pop();
        self.undo_stack.push(current);
        self.restore_snapshot(rhi, &next, true);
        self.undo_baseline = Some(next);
        self.has_uncommitted_edit = false;
        self.project.status_message = format!("Redo ({} left)", self.redo_stack.len());
    }

    fn build_package_bundle(&mut self) {
        let doc = match self.capture_snapshot() {
            Ok(doc) => doc,
            Err(error) => { self.package_status = format!("Could not save project geometry assets: {error}"); return; }
        };
        let safe_name = ProjectState::sanitize_name(&doc.project_name);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let base = if self.package_output_dir.trim().is_empty() {
                "packages"
            } else {
                self.package_output_dir.trim()
            };
            let pkg_dir = std::path::PathBuf::from(base).join(&safe_name);
            if let Err(e) = std::fs::create_dir_all(&pkg_dir) {
                self.package_status = format!("Failed creating {}: {e}", pkg_dir.display());
                return;
            }
            let proj_file = pkg_dir.join(format!("{safe_name}.voodoo.json"));
            match serde_json::to_string_pretty(&doc) {
                Ok(json) => {
                    if let Err(e) = std::fs::write(&proj_file, json) {
                        self.package_status = format!("Failed writing {}: {e}", proj_file.display());
                        return;
                    }
                }
                Err(e) => {
                    self.package_status = format!("Serialize error: {e}");
                    return;
                }
            }
            let mut copied_assets = 0usize;
            let mut asset_list = Vec::new();
            if self.package_include_assets {
                let assets_root = pkg_dir.join("assets");
                for entry in &self.assets.entries {
                    if let Some(bytes) = self.assets.read_bytes(&entry.rel_path) {
                        let dst = assets_root.join(&entry.rel_path);
                        if let Some(parent) = dst.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        if std::fs::write(&dst, bytes).is_ok() {
                            copied_assets += 1;
                            asset_list.push(entry.rel_path.clone());
                        }
                    }
                }
            }
            let manifest = serde_json::json!({
                "engine": "voodoo-rust",
                "version": env!("CARGO_PKG_VERSION"),
                "project_name": safe_name,
                "project_file": format!("{safe_name}.voodoo.json"),
                "entity_count": doc.entities.len(),
                "light_count": doc.lights.len(),
                "bundled_assets": asset_list,
            });
            if let Ok(m_json) = serde_json::to_string_pretty(&manifest) {
                let _ = std::fs::write(pkg_dir.join("package.manifest.json"), m_json);
            }
            self.package_status = format!(
                "Packaged '{}' ({} assets) to {}",
                safe_name,
                copied_assets,
                pkg_dir.display()
            );
            self.project.status_message = format!("Packaged to {}", pkg_dir.display());
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = safe_name;
            self.package_status = "Desktop build required to write package files to disk.".into();
        }
    }

    pub fn capture_snapshot(&mut self) -> Result<SavedProjectFile, String> {
        // Every referenced mesh must resolve to an asset. Imported meshes reuse their
        // original model file; generated geometry is content-addressed under Assets/internal.
        let mesh_ids: Vec<MeshId> = self.scene.instances.iter().map(|instance| instance.mesh).collect();
        let mut wrote_internal_assets = false;
        for mesh_id in mesh_ids {
            if self.mesh_asset_refs.contains_key(&mesh_id) {
                continue;
            }
            let geometry = self.mesh_buckets.get(&mesh_id)
                .ok_or_else(|| format!("Cannot save mesh {:?}: CPU geometry is unavailable", mesh_id))?;
            let asset_data = serde_json::to_vec(&SavedMeshGeometry::from_bucket(geometry))
                .map_err(|error| format!("Could not serialize generated mesh {:?}: {error}", mesh_id))?;
            let asset_path = self.assets.save_internal_asset("meshes", "vmesh", &asset_data)?;
            wrote_internal_assets = true;
            self.mesh_asset_refs.insert(mesh_id, SavedGeometryRef {
                asset: asset_path,
                mesh_index: None,
            });
        }
        // Character rig data lives in content-addressed internal assets; the project
        // document stores only a compact reference on the character root.
        let mut character_profile_assets: HashMap<EntityId, String> = HashMap::new();
        for rig in &mut self.character_rigs {
            let profile_path = self.assets.save_character_profile(&rig.to_profile())?;
            rig.profile_asset = Some(profile_path.clone());
            character_profile_assets.insert(rig.root_entity, profile_path);
            wrote_internal_assets = true;
        }
        if wrote_internal_assets {
            self.assets.rescan();
        }

        let mut saved_entities = Vec::new();
        let mut saved_entity_indices: HashMap<EntityId, usize> = HashMap::new();
        let saved_mesh_geometries = Vec::new();
        // Keep stable per-snapshot mesh IDs for runtime caches and soft-body lookup.
        let mut mesh_geometry_indices: HashMap<MeshId, usize> = HashMap::new();
        let mut linked_lights = Vec::new();
        for (eid, meta) in &self.scene.entities {
            saved_entity_indices.insert(eid, saved_entities.len());
            let transform = self.scene.transforms.local(eid).unwrap_or_default();
            let inst_opt = self.scene.instances.iter().find(|i| i.entity == eid);
            let light_data = self.scene.light_of_entity(eid).and_then(|lid| {
                linked_lights.push(lid);
                self.scene.lights.get(lid).copied()
            });
            let primitive = if self.scene.water_entity == Some(eid) {
                SavedPrimitiveKind::PlanarWater
            } else if light_data.is_some() {
                SavedPrimitiveKind::Light
            } else {
                self.entity_primitives
                    .get(&eid)
                    .copied()
                    .unwrap_or(SavedPrimitiveKind::Empty)
            };
            let water = if self.scene.water_entity == Some(eid) {
                self.scene.water
            } else {
                None
            };
            let material_slots: Vec<SavedMeshMaterial> = self.scene.instances.iter()
                .filter(|instance| instance.entity == eid)
                .enumerate()
                .map(|(slot_index, instance)| {
                    let material = self.renderer.material_snapshot(instance.material)
                        .map(|(base_color, metallic, roughness, emissive)| SavedMaterial {
                            textures: self.hierarchy.material_textures.get(&instance.material).cloned().unwrap_or_default(),
                            video: None,
                            base_color,
                            metallic,
                            roughness,
                            emissive,
                        });
                    SavedMeshMaterial {
                        slot_index,
                        material,
                        material_asset: self.hierarchy.material_assets.get(&(eid, instance.material)).cloned(),
                    }
                })
                .collect();
            let mesh_slots: Vec<SavedMeshSlot> = self.scene.instances.iter()
                .filter(|instance| instance.entity == eid)
                .enumerate()
                .filter_map(|(slot_index, instance)| {
                    let _geometry = self.mesh_buckets.get(&instance.mesh)?;
                    let geometry_index = if let Some(index) = mesh_geometry_indices.get(&instance.mesh) {
                        *index
                    } else {
                        let index = mesh_geometry_indices.len();
                        mesh_geometry_indices.insert(instance.mesh, index);
                        index
                    };
                    let geometry_asset = self.mesh_asset_refs.get(&instance.mesh)?.clone();
                    let material = self.renderer.material_snapshot(instance.material)
                        .map(|(base_color, metallic, roughness, emissive)| SavedMaterial {
                            textures: self.hierarchy.material_textures.get(&instance.material).cloned().unwrap_or_default(),
                            video: None,
                            base_color,
                            metallic,
                            roughness,
                            emissive,
                        });
                    Some(SavedMeshSlot {
                        slot_index,
                        geometry_index,
                        geometry_asset: Some(geometry_asset),
                        material,
                        material_asset: self.hierarchy.material_assets.get(&(eid, instance.material)).cloned(),
                        vertex_anim: Some(instance.vertex_anim),
                        sprite: Some(instance.sprite),
                        cast_shadows: instance.cast_shadows,
                        visible: instance.visible,
                    })
                })
                .collect();
            // Keep the original single-material fields populated for older readers and projects.
            let material = material_slots.first().and_then(|slot| slot.material.clone());
            let material_asset = material_slots.first().and_then(|slot| slot.material_asset.clone());
            let physics = self.entity_physics_desc.get(&eid).map(|desc| {
                // Collider geometry always comes from the entity's parent/render mesh asset.
                // No collider-local geometry is written into the project document.
                let parent_geometry = mesh_slots.first()
                    .and_then(|slot| slot.geometry_asset.clone());
                let (shape_kind, half_extents, radius) = match &desc.shape {
                    BodyShape::Sphere { radius } => (1, [*radius; 3], *radius),
                    BodyShape::Box { half_extents } => (0, half_extents.to_array(), 0.75),
                    BodyShape::Plane { half_extents } => (2, [half_extents.x, 0.0, half_extents.y], 0.0),
                    BodyShape::TriangleMesh { .. } => {
                        if parent_geometry.is_some() { (4, [0.75; 3], 0.0) } else { (0, [0.75; 3], 0.75) }
                    }
                    BodyShape::ConvexHull { .. } => {
                        if parent_geometry.is_some() { (3, [0.75; 3], 0.75) } else { (0, [0.75; 3], 0.75) }
                    }
                };
                let motion = match self.physics.motion_type(eid).unwrap_or(desc.motion) {
                    MotionType::Static => 0,
                    MotionType::Kinematic => 1,
                    MotionType::Dynamic => 2,
                };
                SavedPhysics {
                    shape_kind, half_extents, radius, mesh_asset: parent_geometry,
                    mesh_vertices: Vec::new(), mesh_indices: Vec::new(),
                    motion, mass: desc.mass, restitution: desc.restitution,
                }
            });
            let parent_name = self
                .scene
                .parent(eid)
                .and_then(|pid| self.scene.entities.get(pid).map(|m| m.name.clone()));
            let sub_script = self.entity_sub_scripts.get(&eid).cloned();
            let network = self.scene.transforms.slot_of(eid)
                .map(|slot| SavedNetworkSettings {
                    mask: self.net.entity_sync_mask(slot as u32).0,
                    rate_hz: self.net.entity_sync_rate_hz(slot as u32),
                })
                .unwrap_or_default();
            let character_binding = self.character_rigs.iter().find_map(|rig| {
                let node_index = rig.node_entities.iter().position(|node_entity| *node_entity == eid)?;
                let root_index = saved_entity_indices.get(&rig.root_entity).copied()?;
                Some((node_index, root_index, (eid == rig.root_entity)
                    .then(|| character_profile_assets.get(&rig.root_entity).cloned()).flatten()))
            });
            saved_entities.push(SavedEntity {
                name: meta.name.clone(),
                active: meta.active,
                transform,
                primitive,
                water,
                light: light_data,
                material,
                material_asset,
                material_slots,
                mesh_slots,
                physics,
                projectile_launcher: self.hierarchy.projectile_launchers.get(&eid).cloned(),
                destruction_mesh: self.hierarchy.destruction_meshes.get(&eid).cloned(),
                character_rig_asset: character_binding.as_ref().and_then(|(_, _, asset)| asset.clone()),
                character_node_index: character_binding.as_ref().map(|(node_index, _, _)| *node_index),
                character_root_index: character_binding.as_ref().map(|(_, root_index, _)| *root_index),
                soft_body: self.hierarchy.soft_body_settings.get(&eid).cloned(),
                fluid: self.entity_fluid_settings.get(&eid).cloned(),
                network,
                scene_camera: self.scene.scene_camera(eid).cloned(),
                text_3d: self.scene.text_3d(eid).cloned(),
                vertex_anim: inst_opt.map(|i| i.vertex_anim),
                sprite: inst_opt.map(|i| i.sprite),
                parent_name,
                sub_script,
            });
        }

        let unlinked_lights: Vec<LightData> = self
            .scene
            .lights
            .iter()
            .filter(|(lid, _)| !linked_lights.contains(lid))
            .map(|(_, l)| *l)
            .collect();

        let saved_animations: Vec<SavedAnimationClip> = self.imported_animations
            .iter()
            .map(|(clip, entities, looping, _started_at, speed, _paused_elapsed, playing)| {
                SavedAnimationClip {
                    clip: clip.clone(),
                    node_entity_indices: entities.iter()
                        .map(|entity| saved_entity_indices.get(entity).copied())
                        .collect(),
                    looping: *looping,
                    speed: *speed,
                    playing: *playing,
                }
            })
            .collect();

        Ok(SavedProjectFile {
            version: 1,
            project_name: self.project.name.clone(),
            camera_mode: match self.controllers.active {
                ControllerKind::Orbit => 0,
                ControllerKind::FirstPerson => 1,
                ControllerKind::Ortho2D => 2,
                ControllerKind::ThirdPerson => 3,
                ControllerKind::FlyMachine => 4,
                ControllerKind::Platformer2D => 5,
                ControllerKind::Cinematic => 6,
            },
            cinematic_path: self.controllers.cinematic.path.clone(),
            projectile_assets: self.projectile_assets.clone(),
            cinematic_paths: {
                let mut paths = self.cinematic_paths.clone();
                if let Some(asset) = paths.iter_mut().find(|asset| asset.id == self.active_cinematic_path_id) {
                    asset.path = self.controllers.cinematic.path.clone();
                } else if !self.controllers.cinematic.path.keyframes.is_empty() {
                    paths.push(SavedCinematicPath::new(
                        if self.active_cinematic_path_id == 0 { 1 } else { self.active_cinematic_path_id },
                        "Cinematic Path",
                        self.controllers.cinematic.path.clone(),
                    ));
                }
                paths
            },
            camera_yaw: self.controllers.orbit.yaw,
            camera_pitch: self.controllers.orbit.pitch,
            camera_dist: self.controllers.orbit.distance,
            camera_target: self.controllers.orbit.target.to_array(),
            ortho_height: self.controllers.ortho_height,
            render: SavedRenderSettings {
                enable_hiz_occlusion: self.renderer.settings.enable_hiz_occlusion,
                enable_ssr: self.renderer.settings.enable_ssr,
                enable_contact_shadows: self.renderer.settings.enable_contact_shadows,
                enable_planar_water: self.renderer.settings.enable_planar_water,
                enable_postfx: self.renderer.settings.enable_postfx,
                enable_bloom: self.renderer.settings.enable_bloom,
                enable_fxaa: self.renderer.settings.enable_fxaa,
                enable_motion_blur: self.renderer.settings.enable_motion_blur,
                pcss_softness: self.renderer.settings.pcss_softness,
                bloom_strength: self.renderer.settings.bloom_strength,
                motion_blur_strength: self.renderer.settings.motion_blur_strength,
                exposure: self.renderer.settings.exposure,
                cull_meshlet64: self.renderer.settings.cull_mode == CullModeKind::Meshlet64,
            },
            entities: saved_entities,
            animations: saved_animations,
            mesh_geometries: saved_mesh_geometries,
            lights: unlinked_lights,
            probes: self.scene.probes.values().copied().collect(),
            shader_graph: serde_json::to_value(self.node_canvas.project_shader_graph()).unwrap_or(serde_json::Value::Null),
            script_graph: self.node_canvas.script_graph.clone(),
            script_variables: self.node_canvas.script_variables.clone(),
            next_script_variable_id: self.node_canvas.next_script_variable_id,
            ui_canvas: Some(self.ui_canvas.clone()),
        })
    }

    fn save_current_project(&mut self) {
        let doc = match self.capture_snapshot() {
            Ok(doc) => doc,
            Err(error) => { self.project.status_message = error; return; }
        };
        match doc.to_json() {
            Ok(json) => {
                if let Err(err) = self.project.save_json(&json) {
                    self.project.status_message = err;
                }
            }
            Err(err) => {
                self.project.status_message = err;
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn activate_video_material(
        &mut self,
        rhi: &mut dyn RhiDevice,
        material_id: MaterialId,
        asset_path: &str,
        video: Option<&voodoo_gltf::VideoMaterialAsset>,
    ) {
        use voodoo_gltf::VideoMaterialSource;

        let Some(video) = video else {
            self.renderer.set_material_video_enabled(rhi, material_id, false);
            self.renderer.set_material_camera_target(rhi, material_id, None);
            self.active_video_materials.retain(|id| *id != material_id);
            if self.active_video_materials.is_empty() {
                self.video_playback.take();
                self.active_video_asset = None;
            }
            return;
        };

        let stop_unused_source = |app: &mut Self, rhi: &mut dyn RhiDevice| {
            app.active_video_materials.retain(|id| *id != material_id);
            if app.active_video_materials.is_empty() {
                app.video_playback.take();
                app.active_video_asset = None;
            }
            app.renderer.set_material_video_enabled(rhi, material_id, false);
        };

        match video.source.as_ref() {
            Some(VideoMaterialSource::File { asset }) => {
                self.renderer.set_material_camera_target(rhi, material_id, None);
                if !video.autoplay || asset.trim().is_empty() {
                    stop_unused_source(self, rhi);
                    return;
                }
                let Some(root) = self.assets.root_dir.as_ref() else {
                    log::warn!("[EditorVideo] Cannot resolve '{asset}' because the project Assets directory is not open.");
                    stop_unused_source(self, rhi);
                    return;
                };
                let source_path = root.join(asset.replace('/', std::path::MAIN_SEPARATOR_STR));
                if !source_path.is_file() {
                    log::warn!("[EditorVideo] Video asset does not exist: {}", source_path.display());
                    stop_unused_source(self, rhi);
                    return;
                }
                // Include playback settings in source identity. Changing file OR loop mode
                // must create a fresh provider instead of leaving the previous stream alive.
                let source_key = format!("file:{}|loop={}", source_path.to_string_lossy(), video.looping);
                if self.active_video_asset.as_deref() != Some(source_key.as_str()) {
                    self.video_playback.take();
                    for previous in self.active_video_materials.drain(..) {
                        self.renderer.set_material_video_enabled(rhi, previous, false);
                    }
                    match crate::video_playback::VideoPlayback::start(source_path.clone(), video.looping) {
                        Ok(playback) => {
                            self.video_playback = Some(playback);
                            self.active_video_asset = Some(source_key);
                            self.video_first_frame_uploaded = false;
                            log::info!("[EditorVideo] Started native MP4 playback: {}", source_path.display());
                        }
                        Err(error) => {
                            self.active_video_asset = None;
                            log::error!("[EditorVideo] Could not start '{}': {error}", source_path.display());
                            self.renderer.set_material_video_enabled(rhi, material_id, false);
                            return;
                        }
                    }
                }
                self.renderer.set_material_video_enabled(rhi, material_id, true);
                if !self.active_video_materials.contains(&material_id) {
                    self.active_video_materials.push(material_id);
                }
                log::debug!("[EditorVideo] Material {material_id:?} uses video asset '{asset_path}'.");
            }
            Some(VideoMaterialSource::Webcam { device_id }) => {
                self.renderer.set_material_camera_target(rhi, material_id, None);
                if !video.autoplay {
                    stop_unused_source(self, rhi);
                    return;
                }
                let normalized_device = device_id.as_deref().map(str::trim).filter(|id| !id.is_empty());
                let source_key = format!("webcam:{}", normalized_device.unwrap_or("<default>"));
                if self.active_video_asset.as_deref() != Some(source_key.as_str()) {
                    self.video_playback.take();
                    for previous in self.active_video_materials.drain(..) {
                        self.renderer.set_material_video_enabled(rhi, previous, false);
                    }
                    match crate::video_playback::VideoPlayback::start_webcam(
                        normalized_device.map(str::to_owned),
                    ) {
                        Ok(playback) => {
                            self.video_playback = Some(playback);
                            self.active_video_asset = Some(source_key);
                            self.video_first_frame_uploaded = false;
                            log::info!("[EditorVideo] Started native webcam capture.");
                        }
                        Err(error) => {
                            self.active_video_asset = None;
                            log::error!("[EditorVideo] Could not start webcam: {error}");
                            self.renderer.set_material_video_enabled(rhi, material_id, false);
                            return;
                        }
                    }
                }
                self.renderer.set_material_video_enabled(rhi, material_id, true);
                if !self.active_video_materials.contains(&material_id) {
                    self.active_video_materials.push(material_id);
                }
            }
            Some(VideoMaterialSource::CameraRenderTarget { target }) => {
                stop_unused_source(self, rhi);
                self.renderer.set_material_camera_target(
                    rhi,
                    material_id,
                    Some(target.trim().to_owned()),
                );
                if target.trim().is_empty() {
                    log::warn!("[EditorVideo] Camera render target is empty for material {material_id:?}.");
                } else {
                    log::debug!("[EditorVideo] Material {material_id:?} samples scene camera target '{}'.", target.trim());
                }
            }
            None => {
                stop_unused_source(self, rhi);
                self.renderer.set_material_camera_target(rhi, material_id, None);
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn poll_video_frame(&mut self, rhi: &mut dyn RhiDevice) {
        let Some(playback) = self.video_playback.as_mut() else { return; };
        match playback.try_latest_frame() {
            Ok(Some(frame)) => {
                let uploaded = self.renderer.upload_video_frame(
                    rhi,
                    frame.width,
                    frame.height,
                    frame.sequence,
                    &frame.rgba8,
                );
                if uploaded {
                    if !self.video_first_frame_uploaded {
                        log::info!(
                            "[EditorVideo] First source frame uploaded to GPU ({}x{}).",
                            frame.width, frame.height
                        );
                        self.video_first_frame_uploaded = true;
                    }
                    log::trace!(
                        "[EditorVideo] Uploaded source frame {} ({}x{}).",
                        frame.sequence, frame.width, frame.height
                    );
                }
            }
            Ok(None) => {}
            Err(error) => {
                log::error!("[EditorVideo] Source stopped: {error}");
                self.video_playback.take();
                self.active_video_asset = None;
                for material in self.active_video_materials.drain(..) {
                    self.renderer.set_material_video_enabled(rhi, material, false);
                }
            }
        }
    }

    fn restore_mesh_material(
        &mut self,
        rhi: &mut dyn RhiDevice,
        entity: EntityId,
        saved_material: Option<&SavedMaterial>,
        material_asset: Option<&str>,
        restored_material_ids: &mut HashMap<String, MaterialId>,
    ) -> MaterialId {
        let asset_material = material_asset.and_then(|path| {
            self.assets.load_material_document(path).ok().flatten()
                .map(|document| (path.to_string(), document))
        });
        let fallback = SavedMaterial {
            textures: Default::default(),
            video: None,
            base_color: [0.8, 0.84, 0.9, 1.0],
            metallic: 0.3,
            roughness: 0.35,
            emissive: [0.0; 3],
        };
        let inline = saved_material.cloned().unwrap_or(fallback);
        let textures = asset_material.as_ref()
            .map(|(_, document)| document.textures.clone())
            .unwrap_or_else(|| inline.textures.clone());
        let material_id = if let Some((asset_path, document)) = asset_material.as_ref() {
            if let Some(existing) = restored_material_ids.get(asset_path) {
                *existing
            } else {
                let id = self.renderer.push_material(
                    rhi,
                    &PbrMaterialAsset {
                        name: document.name.clone(),
                        base_color: document.base_color_factor,
                        metallic: document.metallic_factor,
                        roughness: document.roughness_factor,
                        emissive: document.emissive_factor,
                        ior: 1.5,
                        transmission: 0.0,
                    },
                );
                restored_material_ids.insert(asset_path.clone(), id);
                id
            }
        } else {
            self.renderer.push_material(
                rhi,
                &PbrMaterialAsset {
                    name: format!("Entity_{entity:?}_Mat"),
                    base_color: inline.base_color,
                    metallic: inline.metallic,
                    roughness: inline.roughness,
                    emissive: inline.emissive,
                    ior: 1.5,
                    transmission: 0.0,
                },
            )
        };
        #[cfg(target_os = "windows")]
        if let Some((asset_path, document)) = asset_material.as_ref() {
            self.activate_video_material(rhi, material_id, asset_path, document.video.as_ref());
        }
        self.hierarchy.material_textures.entry(material_id).or_insert(textures);
        if let Some((asset_path, _)) = asset_material {
            self.hierarchy.material_assets.insert((entity, material_id), asset_path);
        }
        material_id
    }

    fn restore_snapshot(
        &mut self,
        rhi: &mut dyn RhiDevice,
        doc: &SavedProjectFile,
        preserve_project_meta: bool,
    ) {
        #[cfg(target_os = "windows")]
        {
            self.video_playback.take();
            for material in self.active_video_materials.drain(..) {
                self.renderer.set_material_video_enabled(rhi, material, false);
            }
            self.active_video_asset = None;
        }
        // Network tracks are keyed by transform-pool slot. Clear the previous
        // project's tracks before rebuilding the scene so reused slots cannot inherit flags.
        for (slot, _) in self.net.tracked_slots() {
            self.net.set_entity_sync(slot, NetEmitMask::NONE, 20.0);
        }
        // Clear component maps before rebuilding entities; restored attachments are inserted below.
        self.hierarchy.projectile_launchers.clear();
        self.hierarchy.destruction_meshes.clear();
        self.scene = Scene::new();
        self.mesh_hull_points.clear();
        self.mesh_buckets.clear();
        self.mesh_asset_refs.clear();
        self.imported_asset_cache.clear();
        self.hierarchy.material_textures.clear();
        self.hierarchy.material_assets.clear();
        self.hierarchy.pending_material_assignments.clear();
        self.hierarchy.pending_material_edits.clear();
        self.scene.lights.clear();
        self.scene.probes.clear();
        self.physics.clear();
        self.imported_animations.clear();
        self.hierarchy_hidden_entities.clear();
        self.entity_primitives.clear();
        self.entity_physics_desc.clear();
        self.hierarchy.soft_body_settings.clear();
        self.soft_bodies = SoftBodyRuntimeSystem::default();
        self.entity_sub_scripts.clear();
        self.entity_compiled_sub_scripts.clear();
        self.entity_sub_script_vms.clear();
        self.sub_scripts_dispatched_loaded.clear();

        for (idx, l) in doc.lights.iter().enumerate() {
            let eid = self.scene.spawn_light(format!("Light_{idx}"), *l);
            self.entity_primitives
                .insert(eid, SavedPrimitiveKind::Light);
        }
        for p in &doc.probes {
            self.scene.probes.insert(*p);
        }
        if self.scene.probes.is_empty() {
            self.scene.probes.insert(ReflectionProbeData::default());
        }

        let mut restored_material_ids: HashMap<String, MaterialId> = HashMap::new();
        let mut restored_mesh_ids: HashMap<usize, MeshId> = HashMap::new();
        let mut restored_asset_mesh_ids: HashMap<(String, Option<usize>), MeshId> = HashMap::new();
        let mut name_to_eid = HashMap::new();
        let mut restored_entity_ids = Vec::with_capacity(doc.entities.len());
        let mut first_entity = None;
        for se in &doc.entities {
            if se.primitive == SavedPrimitiveKind::PlanarWater {
                let mut w = se.water.unwrap_or_default();
                w.height = se.transform.translation.y;
                w.enabled = se.active;
                let eid = self.scene.spawn_water_plane(w);
                if let Some(meta) = self.scene.entities.get_mut(eid) {
                    meta.name = se.name.clone();
                    meta.active = se.active;
                }
                self.scene.transforms.set_local(eid, se.transform);
                self.entity_primitives
                    .insert(eid, SavedPrimitiveKind::PlanarWater);
                name_to_eid.insert(se.name.clone(), eid);
                restored_entity_ids.push(eid);
                if let Some(ss) = &se.sub_script {
                    self.entity_sub_scripts.insert(eid, ss.clone());
                    if let Ok(prog) = compile_visual_script(&ss.graph) {
                        self.entity_compiled_sub_scripts.insert(eid, prog);
                        self.entity_sub_script_vms.insert(eid, ScriptVm::new());
                    }
                }
                if first_entity.is_none() {
                    first_entity = Some(eid);
                }
                continue;
            }
            if se.primitive == SavedPrimitiveKind::Light {
                let l = se.light.unwrap_or_default();
                let eid = self.scene.spawn_light(&se.name, l);
                if let Some(meta) = self.scene.entities.get_mut(eid) {
                    meta.active = se.active;
                }
                self.scene.transforms.set_local(eid, se.transform);
                self.entity_primitives
                    .insert(eid, SavedPrimitiveKind::Light);
                name_to_eid.insert(se.name.clone(), eid);
                restored_entity_ids.push(eid);
                if let Some(ss) = &se.sub_script {
                    self.entity_sub_scripts.insert(eid, ss.clone());
                    if let Ok(prog) = compile_visual_script(&ss.graph) {
                        self.entity_compiled_sub_scripts.insert(eid, prog);
                        self.entity_sub_script_vms.insert(eid, ScriptVm::new());
                    }
                }
                if first_entity.is_none() {
                    first_entity = Some(eid);
                }
                continue;
            }

            let eid = self.scene.spawn_entity(&se.name, se.transform, None);
            if let Some(meta) = self.scene.entities.get_mut(eid) {
                meta.active = se.active;
            }
            if let Some(camera) = se.scene_camera.clone() {
                self.scene.attach_scene_camera(eid, camera);
            }
            if let Some(text) = se.text_3d.clone() {
                self.scene.attach_text_3d(eid, text);
            }
            if first_entity.is_none() {
                first_entity = Some(eid);
            }
            self.entity_primitives.insert(eid, se.primitive);
            if let Some(fluid) = se.fluid.clone() {
                self.entity_fluid_settings.insert(eid, fluid);
            }
            name_to_eid.insert(se.name.clone(), eid);
            restored_entity_ids.push(eid);
            if let Some(ss) = &se.sub_script {
                self.entity_sub_scripts.insert(eid, ss.clone());
                if let Ok(prog) = compile_visual_script(&ss.graph) {
                    self.entity_compiled_sub_scripts.insert(eid, prog);
                    self.entity_sub_script_vms.insert(eid, ScriptVm::new());
                }
            }

            if !se.mesh_slots.is_empty() {
                let mut mesh_slots = se.mesh_slots.clone();
                mesh_slots.sort_by_key(|slot| slot.slot_index);
                for slot in mesh_slots {
                    let (mesh, bounds) = if let Some(reference) = slot.geometry_asset.as_ref() {
                        let key = (reference.asset.clone(), reference.mesh_index);
                        if let Some(mesh) = restored_asset_mesh_ids.get(&key) {
                            let bounds = self.mesh_buckets.get(mesh)
                                .map(|bucket| bucket.bounds)
                                .unwrap_or_default();
                            (*mesh, bounds)
                        } else {
                            let bytes = self.assets.read_bytes(&reference.asset)
                                .ok_or_else(|| format!("Missing geometry asset {}", reference.asset));
                            let bucket_result: Result<GeometryBucket, String> = bytes.and_then(|bytes| {
                                let extension = Path::new(&reference.asset)
                                    .extension().and_then(|ext| ext.to_str()).unwrap_or("");
                                if extension.eq_ignore_ascii_case("vmesh") {
                                    let geometry: SavedMeshGeometry = serde_json::from_slice(&bytes)
                                        .map_err(|error| format!("Invalid geometry asset {}: {error}", reference.asset))?;
                                    Ok(geometry.into_bucket())
                                } else {
                                    let imported = decode_model_bytes(&reference.asset, &bytes)
                                        .map_err(|error| format!("Could not decode geometry asset {}: {error}", reference.asset))?;
                                    let mesh_index = reference.mesh_index.unwrap_or(0);
                                    imported.meshes.get(mesh_index)
                                        .map(|mesh| mesh.geometry.clone())
                                        .ok_or_else(|| format!("Geometry asset {} has no mesh at index {}", reference.asset, mesh_index))
                                }
                            });
                            let bucket = match bucket_result {
                                Ok(bucket) => bucket,
                                Err(error) => {
                                    log::error!("[ProjectLoad] Entity '{}': {error}", se.name);
                                    continue;
                                }
                            };
                            let mesh = self.renderer.geometry.push_geometry(&bucket);
                            self.mesh_hull_points.insert(
                                mesh,
                                bucket.vertices.iter().map(|vertex| vertex.position).collect(),
                            );
                            self.mesh_buckets.insert(mesh, bucket.clone());
                            self.mesh_asset_refs.insert(mesh, reference.clone());
                            restored_asset_mesh_ids.insert(key, mesh);
                            (mesh, bucket.bounds)
                        }
                    } else if let Some(saved_geometry) = doc.mesh_geometries.get(slot.geometry_index) {
                        if let Some(mesh) = restored_mesh_ids.get(&slot.geometry_index) {
                            let bounds = self.mesh_buckets.get(mesh)
                                .map(|bucket| bucket.bounds)
                                .unwrap_or_default();
                            (*mesh, bounds)
                        } else {
                            let bucket = saved_geometry.clone().into_bucket();
                            let mesh = self.renderer.geometry.push_geometry(&bucket);
                            self.mesh_hull_points.insert(
                                mesh,
                                bucket.vertices.iter().map(|vertex| vertex.position).collect(),
                            );
                            self.mesh_buckets.insert(mesh, bucket.clone());
                            restored_mesh_ids.insert(slot.geometry_index, mesh);
                            (mesh, bucket.bounds)
                        }
                    } else {
                        log::error!("[ProjectLoad] Entity '{}' mesh slot {} has no valid geometry asset or legacy geometry index {}",
                            se.name, slot.slot_index, slot.geometry_index);
                        continue;
                    };
                    let material = self.restore_mesh_material(
                        rhi,
                        eid,
                        slot.material.as_ref(),
                        slot.material_asset.as_deref(),
                        &mut restored_material_ids,
                    );
                    self.scene.attach_mesh(eid, mesh, material, bounds);
                    if let Some(instance) = self.scene.instances.last_mut() {
                        if let Some(vertex_anim) = slot.vertex_anim {
                            instance.vertex_anim = vertex_anim;
                        }
                        if let Some(sprite) = slot.sprite {
                            instance.sprite = sprite;
                        }
                        instance.cast_shadows = slot.cast_shadows;
                        instance.visible = slot.visible;
                    }
                }
            } else {
                // Legacy projects have no serialized geometry; reconstruct their known primitive.
                let geom = match se.primitive {
                    SavedPrimitiveKind::Sphere => Some(create_pbr_sphere(1.25, 32, 48)),
                    SavedPrimitiveKind::Box => Some(create_box(Vec3::splat(0.75))),
                    SavedPrimitiveKind::Plane => Some(create_plane(28.0, 16)),
                    SavedPrimitiveKind::Text3D => {
                        let text = se.text_3d.clone().unwrap_or_default();
                        Some(create_text_3d(&text.text, text.cell_size, text.depth, text.spacing))
                    }
                    SavedPrimitiveKind::Empty
                    | SavedPrimitiveKind::SceneEntity
                    | SavedPrimitiveKind::PlanarWater
                    | SavedPrimitiveKind::Light
                    | SavedPrimitiveKind::FluidSimulation => None,
                };
                if let Some(bucket) = geom {
                    let mesh = self.renderer.geometry.push_geometry(&bucket);
                    self.mesh_hull_points.insert(
                        mesh,
                        bucket.vertices.iter().map(|vertex| vertex.position).collect(),
                    );
                    self.mesh_buckets.insert(mesh, bucket.clone());
                    let primary_slot = se.material_slots.iter()
                        .find(|slot| slot.slot_index == 0);
                    let material_asset = primary_slot.and_then(|slot| slot.material_asset.as_deref())
                        .or(se.material_asset.as_deref());
                    let saved_material = primary_slot.and_then(|slot| slot.material.as_ref())
                        .or(se.material.as_ref());
                    let material = self.restore_mesh_material(
                        rhi,
                        eid,
                        saved_material,
                        material_asset,
                        &mut restored_material_ids,
                    );
                    self.scene.attach_mesh(eid, mesh, material, bucket.bounds);
                    if let Some(instance) = self.scene.instances.last_mut() {
                        if let Some(vertex_anim) = se.vertex_anim {
                            instance.vertex_anim = vertex_anim;
                        }
                        if let Some(sprite) = se.sprite {
                            instance.sprite = sprite;
                        }
                    }
                }
            }

            if let Some(sp) = se.physics.as_ref() {
                let parent_bucket = self.scene.instances.iter()
                    .find(|instance| instance.entity == eid)
                    .and_then(|instance| self.mesh_buckets.get(&instance.mesh));
                let parent_is_referenced = sp.mesh_asset.as_ref().is_some()
                    || se.mesh_slots.iter().any(|slot| slot.geometry_asset.is_some());
                let shape = match sp.shape_kind {
                    1 => BodyShape::Sphere { radius: sp.radius },
                    2 => BodyShape::Plane { half_extents: Vec2::new(sp.half_extents[0], sp.half_extents[2]) },
                    3 => {
                        let points = parent_bucket.map(|bucket| bucket.vertices.iter()
                            .map(|vertex| vertex.position).collect::<Vec<_>>()).unwrap_or_default();
                        if parent_is_referenced && has_usable_convex_hull(&points) {
                            BodyShape::ConvexHull { points, max_convex_radius: 0.05 }
                        } else {
                            log::warn!("[ProjectLoad] Convex collider on '{}' has no compatible parent mesh; using cube guard", se.name);
                            BodyShape::Box { half_extents: Vec3::splat(0.75) }
                        }
                    }
                    4 => {
                        if let Some(bucket) = parent_bucket.filter(|bucket| {
                            bucket.vertices.len() >= 3 && bucket.lod_indices[0].len() >= 3 && bucket.lod_indices[0].iter().all(|index| (*index as usize) < bucket.vertices.len())
                        }) {
                            BodyShape::TriangleMesh {
                                vertices: bucket.vertices.iter().map(|vertex| vertex.position).collect(),
                                indices: bucket.lod_indices[0].clone(),
                            }
                        } else if !sp.mesh_vertices.is_empty() && sp.mesh_indices.len() >= 3 {
                            // Compatibility path for projects saved before parent-asset colliders.
                            BodyShape::TriangleMesh { vertices: sp.mesh_vertices.clone(), indices: sp.mesh_indices.clone() }
                        } else {
                            log::warn!("[ProjectLoad] Mesh collider on '{}' has no compatible parent mesh; using cube guard", se.name);
                            BodyShape::Box { half_extents: Vec3::splat(0.75) }
                        }
                    }
                    _ => BodyShape::Box { half_extents: Vec3::from_array(sp.half_extents) },
                };
                let motion = match sp.motion {
                    0 => MotionType::Static,
                    1 => MotionType::Kinematic,
                    _ => MotionType::Dynamic,
                };
                let desc = BodyDesc {
                    shape,
                    motion,
                    mass: sp.mass,
                    restitution: sp.restitution,
                };
                self.physics.add_body(eid, se.transform, desc.clone());
                self.entity_physics_desc.insert(eid, desc);
            }
        }

        // Link parent-child entity hierarchy from parent_name
        for se in &doc.entities {
            if let Some(ref pname) = se.parent_name {
                if let (Some(&child_eid), Some(&parent_eid)) =
                    (name_to_eid.get(&se.name), name_to_eid.get(pname))
                {
                    self.scene.set_parent(child_eid, Some(parent_eid));
                }
            }
        }
        self.scene.transforms.propagate();

        // Rebuild editor-only rig inspection state from the GLB and its compact profile
        // reference. No skeleton arrays or bone maps are duplicated in project JSON.
        for (root_index, saved_root) in doc.entities.iter().enumerate() {
            let Some(profile_asset) = saved_root.character_rig_asset.as_deref() else { continue; };
            let profile = match self.assets.load_character_profile(profile_asset) {
                Ok(Some(profile)) => profile,
                Ok(None) => {
                    log::warn!("[CharacterRig] Missing profile asset {profile_asset}");
                    continue;
                }
                Err(error) => {
                    log::warn!("[CharacterRig] {error}");
                    continue;
                }
            };
            let Some(model_bytes) = self.assets.read_bytes(&profile.source_model_asset) else {
                log::warn!("[CharacterRig] Missing source model asset {}", profile.source_model_asset);
                continue;
            };
            let imported = match decode_model_bytes(&profile.source_model_asset, &model_bytes) {
                Ok(imported) => imported,
                Err(error) => {
                    log::warn!("[CharacterRig] Could not restore source rig: {error}");
                    continue;
                }
            };
            let mut node_entities = vec![EntityId::default(); imported.nodes.len()];
            for (saved_index, saved_entity) in doc.entities.iter().enumerate() {
                if saved_entity.character_root_index == Some(root_index) {
                    if let Some(node_index) = saved_entity.character_node_index {
                        if let (Some(slot), Some(&entity)) = (node_entities.get_mut(node_index), restored_entity_ids.get(saved_index)) {
                            *slot = entity;
                        }
                    }
                }
            }
            let Some(&root_entity) = restored_entity_ids.get(root_index) else { continue; };
            let mut rig = CharacterRigData::new(
                root_entity,
                node_entities,
                imported.nodes,
                imported.skins,
                profile.source_model_asset.clone(),
            );
            rig.apply_profile(&profile);
            rig.profile_asset = Some(profile_asset.to_string());
            self.character_rigs.push(rig);
        }

        for (saved_entity, &entity) in doc.entities.iter().zip(restored_entity_ids.iter()) {
            if let Some(launcher) = saved_entity.projectile_launcher.clone() {
                self.hierarchy.projectile_launchers.insert(entity, launcher);
            }
            if let Some(settings) = saved_entity.destruction_mesh.clone() {
                self.hierarchy.destruction_meshes.insert(entity, settings);
            }
            if saved_entity.network.mask != 0 {
                if let Some(slot) = self.scene.transforms.slot_of(entity) {
                    self.net.set_entity_sync(
                        slot as u32,
                        NetEmitMask(saved_entity.network.mask),
                        saved_entity.network.rate_hz,
                    );
                }
            }
            if let Some(settings) = saved_entity.soft_body.clone() {
                let mesh = self.scene.instances.iter()
                    .find(|instance| instance.entity == entity)
                    .map(|instance| instance.mesh);
                if let Some(mesh) = mesh {
                    if let Some(geometry) = self.mesh_buckets.get(&mesh).cloned() {
                        let world = self.scene.transforms.world(entity).unwrap_or(Mat4::IDENTITY);
                        match self.soft_bodies.attach(
                            &mut self.scene,
                            &mut self.renderer,
                            entity,
                            mesh,
                            &geometry,
                            world,
                            settings.clone(),
                        ) {
                            Ok(dynamic_mesh) => {
                                self.mesh_buckets.insert(dynamic_mesh, geometry.clone());
                                if let Some(points) = self.mesh_hull_points.get(&mesh).cloned() {
                                    self.mesh_hull_points.insert(dynamic_mesh, points);
                                }
                                if let Some(reference) = self.mesh_asset_refs.get(&mesh).cloned() {
                                    self.mesh_asset_refs.insert(dynamic_mesh, reference);
                                }
                                self.hierarchy.soft_body_settings.insert(entity, settings);
                            }
                            Err(error) => log::warn!("[SoftBody] Could not restore '{}': {error}", saved_entity.name),
                        }
                    }
                }
            }
        }
        for saved_animation in &doc.animations {
            let node_entities: Vec<EntityId> = saved_animation.node_entity_indices
                .iter()
                .map(|&index| index.and_then(|index| restored_entity_ids.get(index).copied()).unwrap_or_default())
                .collect();
            self.imported_animations.push((
                saved_animation.clip.clone(),
                node_entities,
                saved_animation.looping,
                self.scene.time_sec,
                saved_animation.speed,
                0.0,
                saved_animation.playing,
            ));
        }
        crate::ui::hierarchy::sync_material_texture_atlas(
            &mut self.renderer,
            rhi,
            &self.hierarchy.material_textures,
            &self.assets,
        );

        self.controllers.active = match doc.camera_mode {
            1 => ControllerKind::FirstPerson,
            2 => ControllerKind::Ortho2D,
            3 => ControllerKind::ThirdPerson,
            4 => ControllerKind::FlyMachine,
            5 => ControllerKind::Platformer2D,
            6 => ControllerKind::Cinematic,
            _ => ControllerKind::Orbit,
        };
        self.projectile_assets = doc.projectile_assets.clone();
        // Keep old projects attach-ready even when they predate projectile assets.
        if self.projectile_assets.is_empty() {
            self.projectile_assets.push(SavedProjectileAsset::default());
        }
        self.cinematic_paths = doc.cinematic_paths.clone();
        if self.cinematic_paths.is_empty() && !doc.cinematic_path.keyframes.is_empty() {
            self.cinematic_paths.push(SavedCinematicPath::new(1, "Cinematic Path", doc.cinematic_path.clone()));
        }
        self.active_cinematic_path_id = self.cinematic_paths.first().map(|asset| asset.id).unwrap_or(0);
        self.next_cinematic_path_id = self.cinematic_paths.iter().map(|asset| asset.id).max().unwrap_or(0).saturating_add(1);
        self.controllers.cinematic.path = self.cinematic_paths.first()
            .map(|asset| asset.path.clone())
            .unwrap_or_else(|| doc.cinematic_path.clone());
        self.controllers.cinematic.stop();
        self.controllers.orbit.yaw = doc.camera_yaw;
        self.controllers.orbit.pitch = doc.camera_pitch;
        self.controllers.orbit.distance = doc.camera_dist;
        self.controllers.orbit.target = Vec3::from_array(doc.camera_target);
        self.controllers.ortho_height = doc.ortho_height;

        self.renderer.settings.enable_hiz_occlusion = doc.render.enable_hiz_occlusion;
        self.renderer.settings.enable_ssr = doc.render.enable_ssr;
        self.renderer.settings.enable_contact_shadows = doc.render.enable_contact_shadows;
        self.renderer.settings.enable_planar_water = doc.render.enable_planar_water;
        self.renderer.settings.enable_postfx = doc.render.enable_postfx;
        self.renderer.settings.enable_bloom = doc.render.enable_bloom;
        self.renderer.settings.enable_fxaa = doc.render.enable_fxaa;
        self.renderer.settings.enable_motion_blur = doc.render.enable_motion_blur;
        self.renderer.settings.pcss_softness = doc.render.pcss_softness;
        self.renderer.settings.bloom_strength = doc.render.bloom_strength;
        self.renderer.settings.motion_blur_strength = doc.render.motion_blur_strength;
        self.renderer.settings.exposure = doc.render.exposure;
        self.renderer.settings.cull_mode = if doc.render.cull_meshlet64 {
            CullModeKind::Meshlet64
        } else {
            CullModeKind::LodBuckets
        };

        let shader_graph = serde_json::from_value(doc.shader_graph.clone())
            .unwrap_or_else(|_| self.node_canvas.project_shader_graph().clone());
        self.node_canvas.set_shader_graph(shader_graph);
        self.node_canvas.set_script_graph(doc.script_graph.clone());
        self.node_canvas.set_script_variables(
            doc.script_variables.clone(),
            doc.next_script_variable_id,
        );
        self.node_canvas.modified = false;
        self.ui_canvas = doc.ui_canvas.clone().unwrap_or_default();
        self.pending_ui_events.clear();
        self.on_start_dispatched = false;
        self.hierarchy.selected_entity = first_entity;
        self.hierarchy.selected_ui_element = None;

        if preserve_project_meta {
            self.project.name = doc.project_name.clone();
            self.project.dirty = true;
        }
    }

    fn load_project_from_path(&mut self, rhi: &mut dyn RhiDevice, path: &str) {
        let json = match self.project.load_json_from_path(path) {
            Ok(s) => s,
            Err(e) => {
                self.project.status_message = e;
                return;
            }
        };
        let doc: SavedProjectFile = match SavedProjectFile::from_json(&json) {
            Ok(d) => d,
            Err(e) => {
                self.project.status_message = e;
                return;
            }
        };

        self.restore_snapshot(rhi, &doc, false);
        self.project.name = doc.project_name.clone();
        self.project.file_path = Some(path.to_string());
        self.project.dirty = false;
        self.project.status_message = format!("Loaded {path}");
        self.project.rescan_projects();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.undo_baseline = Some(doc);
        self.has_uncommitted_edit = false;
    }
}
