export interface ApiParam {
  name: string;
  ty: string;
  description: string;
}

export interface ApiItem {
  id: string;
  crateName: string;
  modulePath: string;
  kind: 'Struct' | 'Enum' | 'Function' | 'Trait' | 'Pass' | 'Example';
  symbol: string;
  summary: string;
  signature: string;
  params: ApiParam[];
  example?: string;
}

export interface CrateSection {
  id: string;
  crateName: string;
  responsibility: string;
  targetSupport: string;
  items: ApiItem[];
}

export interface PlatformBuildSpec {
  id:
    | 'linux'
    | 'macos'
    | 'windows'
    | 'emscripten'
    | 'android'
    | 'android-tv'
    | 'ios'
    | 'raspberry-pi'
    | 'freebsd'
    | 'steamos'
    | 'openbsd';
  label: string;
  gpuBackend: string;
  rhiTier: string;
  prereqs: string;
  commands: string;
}

export interface NodeCatalogEntry {
  graph: 'VisualScript' | 'ShaderGraph';
  category: string;
  kind: string;
  title: string;
  inputs: { name: string; ty: string; defaultVal: string }[];
  outputs: { name: string; ty: string }[];
}

export const PLATFORM_BUILDS: PlatformBuildSpec[] = [
  {
    id: 'linux',
    label: 'Linux (Vulkan)',
    gpuBackend: 'wgpu · Vulkan',
    rhiTier: 'Tier 1 (Subgroups + MDI)',
    prereqs: 'Ubuntu/Debian: build-essential cmake pkg-config libvulkan-dev libx11-dev libxkbcommon-dev libwayland-dev',
    commands: `cargo run -p voodoo-editor --release
cargo run -p voodoo-signaling --release`,
  },
  {
    id: 'macos',
    label: 'macOS (Metal)',
    gpuBackend: 'wgpu · Metal',
    rhiTier: 'Tier 1 / Tier 2 Auto',
    prereqs: 'Xcode Command Line Tools (xcode-select --install)',
    commands: `cargo run -p voodoo-editor --release`,
  },
  {
    id: 'windows',
    label: 'Windows (DX12 / Vulkan)',
    gpuBackend: 'wgpu · DirectX 12 / Vulkan',
    rhiTier: 'Tier 1 (Subgroups + MDI)',
    prereqs: 'Visual Studio Build Tools 2022 (Desktop development with C++)',
    commands: `cargo run -p voodoo-editor --release`,
  },
  {
    id: 'emscripten',
    label: 'Web (WebGPU + WebGL2)',
    gpuBackend: 'voodoo-rhi-emdawn · WebGPU w/ auto WebGL 2.0 fallback',
    rhiTier: 'Tier 2 Indirect -> Tier 3 WebGL2 Auto',
    prereqs: 'emsdk 4.0+ activated + rustup target add wasm32-unknown-emscripten',
    commands: `cargo build -p voodoo-editor --target wasm32-unknown-emscripten --profile wasm-release
python3 -m http.server 8080 --directory target/wasm32-unknown-emscripten/wasm-release`,
  },
  {
    id: 'android',
    label: 'Android (Vulkan)',
    gpuBackend: 'wgpu · Android Vulkan -> GLES3 Auto',
    rhiTier: 'Tier 1 / Tier 2 / Tier 3 Auto',
    prereqs: 'Android NDK + rustup target add aarch64-linux-android + cargo-ndk',
    commands: `cargo ndk -t arm64-v8a -o ./android/app/src/main/jniLibs build -p voodoo-editor --release`,
  },
  {
    id: 'android-tv',
    label: 'Android TV (WebGL2 & Leanback)',
    gpuBackend: 'WebGL 2.0 (GLES 3.00 via naga) + Native GLES3 / Vulkan',
    rhiTier: 'Tier 3 Direct Compat (Zero Compute/SSBO)',
    prereqs: 'Emscripten 4.0+ (for TV WebView/Browser) or Android NDK (Leanback GameActivity) + D-Pad mapping',
    commands: `chmod +x targets/android-tv/build_android_tv.sh
./targets/android-tv/build_android_tv.sh all
# Force WebGL2 mode check on desktop: http://localhost:8080/voodoo-editor.html?renderer=webgl2`,
  },
  {
    id: 'ios',
    label: 'iOS (Metal XCFramework)',
    gpuBackend: 'wgpu · iOS Metal staticlib',
    rhiTier: 'Tier 2 Standard Indirect',
    prereqs: 'Xcode 15+ + rustup target add aarch64-apple-ios aarch64-apple-ios-sim',
    commands: `chmod +x ios/build_ios.sh
./ios/build_ios.sh`,
  },
  {
    id: 'raspberry-pi',
    label: 'Raspberry Pi (ARM64 / ARMv7)',
    gpuBackend: 'wgpu · Mesa V3DV Vulkan 1.2 -> GLES3 Fallback',
    rhiTier: 'Tier 2 Indirect (Pi 4/5) / Tier 3 Compat (Pi 3)',
    prereqs: 'Raspberry Pi OS Bookworm/Trixie: libvulkan-dev mesa-vulkan-drivers libegl1-mesa-dev libgles2-mesa-dev',
    commands: `chmod +x targets/raspberry-pi/build_rpi.sh
./targets/raspberry-pi/build_rpi.sh pi5-arm64
./targets/raspberry-pi/build_rpi.sh pi3-armv7`,
  },
  {
    id: 'freebsd',
    label: 'FreeBSD (Vulkan / Wayland)',
    gpuBackend: 'wgpu · Mesa ANV/RADV Vulkan / NVIDIA / GL',
    rhiTier: 'Tier 1 / Tier 2 Auto',
    prereqs: 'pkg install rust cmake pkgconf vulkan-loader mesa-dri wayland libxkbcommon libX11',
    commands: `rustup target add x86_64-unknown-freebsd
cargo build -p voodoo-editor --release`,
  },
  {
    id: 'steamos',
    label: 'SteamOS / Gamescope',
    gpuBackend: 'wgpu · AMD RADV Vulkan (Steam Deck Handheld)',
    rhiTier: 'Tier 1 (Subgroups + MDI)',
    prereqs: 'SteamOS / Bazzite / HoloISO with Gamescope microcompositor',
    commands: `cargo build -p voodoo-editor --release
gamescope -W 1280 -H 800 -f -r 60 -- ./target/release/voodoo-editor`,
  },
  {
    id: 'openbsd',
    label: 'OpenBSD (X11 / Mesa)',
    gpuBackend: 'wgpu · Mesa Vulkan / OpenGL ES Compat',
    rhiTier: 'Tier 2 / Tier 3 Compat Auto',
    prereqs: 'pkg_add rust cmake pkgconf mesa vulkan-loader',
    commands: `cargo build -p voodoo-editor --release`,
  },
];

export const CRATE_SECTIONS: CrateSection[] = [
  {
    id: 'voodoo-core',
    crateName: 'voodoo-core',
    responsibility: 'Flat SoA TransformPool, generational SlotMap IDs, non-physics KinematicCustomSystem (kinematicCustomSystem) AABB collision solver, Scene graph, camera, lights, probes, planar water, and VertexAnimParams',
    targetSupport: 'Platform-independent Rust API; availability follows the selected runtime/backend',
    items: [
      {
        id: 'transform-pool',
        crateName: 'voodoo-core',
        modulePath: 'voodoo_core::transform::TransformPool',
        kind: 'Struct',
        symbol: 'TransformPool',
        summary: 'Depth-bucketed Structure-of-Arrays hierarchy storing locals, worlds, and prev_worlds in tight cache-linear slices with zero pointer chasing.',
        signature: `pub struct TransformPool { /* SoA buffers */ }
impl TransformPool {
    pub fn insert(&mut self, id: EntityId, transform: Transform, parent: Option<EntityId>);
    pub fn set_local(&mut self, id: EntityId, transform: Transform);
    pub fn propagate(&mut self);
    pub fn world_slice(&self) -> &[Mat4];
    pub fn prev_world_slice(&self) -> &[Mat4];
}`,
        params: [
          { name: 'id', ty: 'EntityId', description: 'Generational key returned by Scene::spawn_entity' },
          { name: 'parent', ty: 'Option<EntityId>', description: 'Optional parent entity; depth buckets ensure parent-before-child propagation' },
          { name: 'prev_worlds', ty: 'Vec<Mat4>', description: 'Previous propagated world transforms used to produce per-instance motion vectors' },
        ],
      },
      {
        id: 'vertex-anim-params',
        crateName: 'voodoo-core',
        modulePath: 'voodoo_core::scene::VertexAnimParams',
        kind: 'Struct',
        symbol: 'VertexAnimMode & VertexAnimParams',
        summary: 'Per-instance GPU vertex deformation and morph blending parameters synchronized across prepass, shadow cascades, and forward PBR.',
        signature: `pub enum VertexAnimMode { None = 0, Wave = 1, Tornado = 2, Pulse = 3, FlagFlutter = 4, MorphTarget = 5 }

pub struct VertexAnimParams {
    pub mode: VertexAnimMode,
    pub speed: f32,
    pub amplitude: f32,
    pub frequency: f32,
    pub morph_weight: f32,
    pub morph_base_vertex: i32,
}`,
        params: [
          { name: 'mode', ty: 'VertexAnimMode', description: 'Selects Wave, Tornado twist, Pulse radial, FlagFlutter cloth, or MorphTarget blend' },
          { name: 'morph_weight', ty: 'f32', description: 'Blend factor in [0.0, 1.0] between base vertex and morph_base_vertex target' },
          { name: 'morph_base_vertex', ty: 'i32', description: 'Offset in MegaGeometryPool vertex buffer (-1 when unused)' },
        ],
      },
      {
        id: 'ortho-spritesheet',
        crateName: 'voodoo-core',
        modulePath: 'voodoo_core::scene::{ProjectionMode, SpriteSheetAnim}',
        kind: 'Struct',
        symbol: 'ProjectionMode & SpriteSheetAnim',
        summary: 'Switches CameraState between Perspective and Orthographic projection for Pseudo-2D stages, paired with GPU UV sub-rect spritesheet frame stepping and optional Y-billboarding.',
        signature: `pub enum ProjectionMode { Perspective = 0, Orthographic = 1 }

pub struct SpriteSheetAnim {
    pub enabled: bool,
    pub cols: u32,
    pub rows: u32,
    pub start_frame: u32,
    pub frame_count: u32,
    pub fps: f32,
    pub flip_x: bool,
    pub billboard_y: bool,
}

impl Scene {
    pub fn attach_sprite(&mut self, entity: EntityId, mesh: MeshId, mat: MaterialId, bounds: BoundingSphere, sprite: SpriteSheetAnim);
}`,
        params: [
          { name: 'projection', ty: 'ProjectionMode', description: 'Controls CameraState::proj_matrix() (perspective FOV vs ortho_height span)' },
          { name: 'uv_rect', ty: '[f32; 4]', description: 'Uploaded per instance to GPU for alpha-cutout PrePass & ForwardPBR atlas lookup' },
        ],
        example: `camera.projection = ProjectionMode::Orthographic;
camera.ortho_height = 10.5;
scene.attach_sprite(hero, sprite_quad, mat, bounds, SpriteSheetAnim {
    enabled: true, cols: 8, rows: 4, start_frame: 0, frame_count: 8, fps: 11.0, ..Default::default()
});`,
      },
      {
        id: 'kinematic-custom-system',
        crateName: 'voodoo-core',
        modulePath: 'voodoo_core::kinematic::{KinematicCustomSystem, kinematicCustomSystem}',
        kind: 'Struct',
        symbol: 'KinematicCustomSystem (kinematicCustomSystem · Non-Physics AABB)',
        summary: 'Cheap, zero-dependency geometric AABB collision, wall-slide, stair step-up, trigger-overlap, and slab-raycast library built directly into voodoo-core::Scene (scene.kinematic). IMPORTANT: kinematicCustomSystem is NOT a real rigid-body physics engine like Jolt, Ammo.js, or Bullet — it has zero mass matrices, inertia tensors, torques, stacking impulses, ragdolls, or softbodies.',
        signature: `pub enum KinematicRole { StaticBlocker = 0, TriggerZone = 1, Mover = 2 }

pub struct KinematicCustomSystem {
    pub bodies: SlotMap<KinematicId, KinematicCollider>,
    pub floor_y: Option<f32>,
    pub step_up_enabled: bool,
}
pub type kinematicCustomSystem = KinematicCustomSystem;

impl KinematicCustomSystem {
    pub fn register_static_box(&mut self, tag: impl Into<String>, min: Vec3, max: Vec3, entity: Option<EntityId>) -> KinematicId;
    pub fn register_mover(&mut self, tag: impl Into<String>, center: Vec3, half_extents: Vec3, entity: Option<EntityId>) -> KinematicId;
    pub fn register_trigger(&mut self, tag: impl Into<String>, center: Vec3, half_extents: Vec3, entity: Option<EntityId>) -> KinematicId;
    pub fn move_and_slide(&mut self, mover_id: KinematicId, displacement: Vec3) -> MoveAndSlideResult;
    pub fn overlap_aabb(&self, query: Aabb, mask: u32, ignore: Option<KinematicId>) -> Vec<KinematicHit>;
    pub fn raycast_aabb(&self, origin: Vec3, dir: Vec3, max_dist: f32, mask: u32, ignore: Option<KinematicId>) -> Option<KinematicRayHit>;
    pub fn sync_to_transforms(&self, transforms: &mut TransformPool);
}`,
        params: [
          { name: 'Not Real Physics', ty: 'Architecture', description: 'Does NOT simulate rigid-body dynamics, mass, angular momentum, joints, bouncing restitution, or crate stacking like Jolt/Ammo/Bullet — pure O(N) AABB geometry math in voodoo-core.' },
          { name: 'move_and_slide', ty: 'MoveAndSlideResult', description: 'Separates displacement across X -> Z -> Y axes with automatic curb step-up (step_height), floor clamping, and simultaneous TriggerZone overlap collection.' },
          { name: 'layer / mask', ty: 'u32 bitmasks', description: 'Zero-allocation bitmask filtering separating StaticBlocker (0x1), Mover (0x2), and TriggerZone (0x4) channels.' },
          { name: 'raycast_aabb', ty: 'Option<KinematicRayHit>', description: 'Branch-minimal slab ray-AABB intersection returning hit distance, world point, and face normal.' },
        ],
        example: `// Pure voodoo-core: NO voodoo-physics / Jolt / Ammo dependency needed
let wall = scene.kinematic.register_static_box("Wall", Vec3::new(2.0, 0.0, -3.0), Vec3::new(3.0, 4.0, 3.0), None);
let coin = scene.kinematic.register_trigger("Coin", Vec3::new(1.5, 1.0, 2.0), Vec3::splat(0.5), Some(coin_eid));
let player = scene.kinematic.register_mover("Player", Vec3::new(0.0, 0.75, 0.0), Vec3::new(0.5, 0.75, 0.5), Some(player_eid));

let res = scene.kinematic.move_and_slide(player, Vec3::new(move_x, vel_y * dt, move_z));
if res.trigger_overlaps.contains(&coin) { /* collect trigger */ }
scene.kinematic.sync_to_transforms(&mut scene.transforms);`,
      },
    ],
  },
  {
    id: 'voodoo-rhi',
    crateName: 'voodoo-rhi',
    responsibility: 'Backend-agnostic GPU abstraction dispatching wgpu (Vulkan/DX12/Metal/GLES3) and Emscripten dual WebGPU + WebGL 2.0 (GLES 3.00)',
    targetSupport: 'Desktop/mobile/SBC via wgpu; browser via Emscripten. Feature availability depends on backend tier.',
    items: [
      {
        id: 'rhi-device',
        crateName: 'voodoo-rhi',
        modulePath: 'voodoo_rhi::device::RhiDevice',
        kind: 'Trait',
        symbol: 'RhiDevice & RenderTier',
        summary: 'Zero-overhead RHI trait automatically probing hardware capabilities into Tier 1 Subgroup+MDI, Tier 2 Standard Indirect, or Tier 3 Direct Compat (WebGL 2.0 / GLES 3.0).',
        signature: `pub enum RenderTier {
    Tier1SubgroupMdi,
    Tier2StandardIndirect,
    Tier3DirectCompat, // WebGL 2.0 (Android TV) / OpenGL ES 3.0 / Pi VC4
}

pub trait RhiDevice {
    fn caps(&self) -> DeviceCaps; // includes compute_supported, indirect_draw_supported, backend_name
    fn create_buffer(&mut self, desc: &BufferDescriptor, initial: Option<&[u8]>) -> BufferHandle;
    fn create_compute_pipeline(&mut self, desc: &ComputePipelineDescriptor) -> ComputePipelineHandle;
    fn create_render_pipeline(&mut self, desc: &RenderPipelineDescriptor) -> RenderPipelineHandle;
}`,
        params: [
          { name: 'Tier1SubgroupMdi', ty: 'RenderTier', description: 'Uses subgroupBallot/subgroupExclusiveAdd compaction + multi_draw_indirect_count' },
          { name: 'Tier2StandardIndirect', ty: 'RenderTier', description: 'WebGPU/Metal/V3DV-safe fallback using atomicAdd stream compaction + draw_indexed_indirect' },
          { name: 'Tier3DirectCompat', ty: 'RenderTier', description: 'CPU frustum cull + naga WGSL->GLSL ES 3.00 + direct UBO/Sampler Forward PBR for Android TV WebGL2 & GLES3' },
        ],
      },
    ],
  },
  {
    id: 'voodoo-gltf',
    crateName: 'voodoo-gltf',
    responsibility: 'glTF/GLB + keyframe animation importer, 10 procedural geometry generators, morphTo projection, LOD/Meshlet builders, and blocking-volumes-v1 JSON',
    targetSupport: 'Platform-independent Rust importer/generator; application file access is platform-specific',
    items: [
      {
        id: 'procedural-factory',
        crateName: 'voodoo-gltf',
        modulePath: 'voodoo_gltf::procedural',
        kind: 'Function',
        symbol: 'Procedural Mesh Factory',
        summary: 'Generates UV/tangent-complete GeometryBuckets with automatic LOD0..LOD3 decimation chains and 64-triangle Meshlet descriptors.',
        signature: `pub fn create_pbr_sphere(radius: f32, rings: u32, sectors: u32) -> GeometryBucket;
pub fn create_box(half_extents: Vec3) -> GeometryBucket;
pub fn create_plane(half_size: f32, subdivisions: u32) -> GeometryBucket;
pub fn create_torus(major_r: f32, minor_r: f32, rings: u32, sides: u32) -> GeometryBucket;
pub fn create_torus_knot(p: u32, q: u32, scale: f32, tube_r: f32, tubular: u32, radial: u32) -> GeometryBucket;
pub fn create_cylinder(radius_top: f32, radius_bottom: f32, height: f32, sectors: u32) -> GeometryBucket;
pub fn create_cone(radius: f32, height: f32, sectors: u32) -> GeometryBucket;
pub fn create_capsule(radius: f32, half_height: f32, rings: u32, sectors: u32) -> GeometryBucket;
pub fn create_icosphere(radius: f32, subdivisions: u32) -> GeometryBucket;
pub fn create_terrain_grid(half_size: f32, subdivisions: u32, amplitude: f32, seed: f32) -> GeometryBucket;
pub fn create_sprite_quad(width: f32, height: f32) -> GeometryBucket;
pub fn create_subdivided_box(half_extents: Vec3, subdivs: u32) -> GeometryBucket;`,
        params: [
          { name: 'lod_indices', ty: '[Vec<u32>; 4]', description: 'Triangle-bucketed LOD0 (100%), LOD1 (50%), LOD2 (25%), LOD3 (12.5%)' },
          { name: 'meshlets', ty: 'Vec<Meshlet64>', description: '64-triangle culling clusters with per-meshlet bounding spheres' },
        ],
        example: `let knot = create_torus_knot(3, 5, 0.45, 0.25, 64, 16);
let mesh_id = renderer.geometry.push_geometry(&knot);`,
      },
      {
        id: 'morph-to',
        crateName: 'voodoo-gltf',
        modulePath: 'voodoo_gltf::morph',
        kind: 'Function',
        symbol: 'build_morph_to_target',
        summary: 'Projects any source GeometryBucket onto any target shape via nearest-vertex spatial matching when topologies differ, ready for GPU MegaVertexBuffer blending.',
        signature: `pub fn build_morph_to_target(source: &GeometryBucket, target: &GeometryBucket) -> Vec<PackedVertex>;
pub fn blend_morph_vertices(base: &[PackedVertex], target: &[PackedVertex], weight: f32) -> Vec<PackedVertex>;`,
        params: [
          { name: 'source', ty: '&GeometryBucket', description: 'Origin mesh uploaded with push_geometry' },
          { name: 'target', ty: '&GeometryBucket', description: 'Destination shape; matched vertex-by-vertex and uploaded with push_morph_target' },
        ],
        example: `let morphed = build_morph_to_target(&sphere, &torus_knot);
let morph_base = renderer.geometry.push_morph_target(&morphed);
inst.vertex_anim.mode = VertexAnimMode::MorphTarget;
inst.vertex_anim.morph_base_vertex = morph_base;`,
      },
      {
        id: 'glb-import',
        crateName: 'voodoo-gltf',
        modulePath: 'voodoo_gltf::loader & animation',
        kind: 'Function',
        symbol: 'load_glb_bytes & AnimationClip',
        summary: 'Decodes glTF 2.0 / .glb binaries including meshes, PBR materials, KHR_lights_punctual lights, hierarchy parents, and Translation/Rotation/Scale animation tracks.',
        signature: `pub fn load_glb_bytes(bytes: &[u8]) -> Result<SceneImport, GltfError>;
impl AnimationClip {
    pub fn sample(&self, time_sec: f32, transforms: &mut TransformPool, node_entities: &[EntityId]);
}`,
        params: [
          { name: 'animations', ty: 'Vec<AnimationClip>', description: 'Keyframe channels evaluated continuously with slerp/lerp interpolation' },
        ],
      },
      {
        id: 'blocking-volumes-v1',
        crateName: 'voodoo-gltf',
        modulePath: 'voodoo_gltf::terrain_json',
        kind: 'Struct',
        symbol: 'BlockingVolumesDocument (blocking-volumes-v1)',
        summary: 'Exact 1:1 Rust serde implementation of the-beast-block JSON export format supporting volumes[], physics metadata, coordinateSpace, and heightmap terrains[].',
        signature: `pub fn build_blocking_volumes_document(preset: TerrainPreset, height_scale: f32) -> BlockingVolumesDocument;
pub fn terrain_entry_to_geometry(terrain: &TerrainEntryJson) -> GeometryBucket;
pub fn export_blocking_volumes_json(doc: &BlockingVolumesDocument) -> Result<String, serde_json::Error>;
pub fn import_blocking_volumes_json(json: &str) -> Result<BlockingVolumesDocument, serde_json::Error>;`,
        params: [
          { name: 'format', ty: 'String', description: 'Must equal "blocking-volumes-v1"' },
          { name: 'volumes', ty: 'Vec<VolumeJson>', description: 'Placed solid/blend blocks with halfExtents, ambientColor, rotationRad (XYZ), and physics' },
          { name: 'terrains', ty: 'Vec<TerrainEntryJson>', description: 'Heightfields with rows, cols, cellSizeX/Z, heightScale, and row-major heights[]' },
        ],
      },
    ],
  },
  {
    id: 'voodoo-render',
    crateName: 'voodoo-render',
    responsibility: 'GPU-driven RenderGraph DAG, SDSM/CSM + PCSS + Contact Shadows, Hi-Z SSR + Parallax Probes + Planar Water, Clustered Forward+, Bloom + AgX',
    targetSupport: 'Native wgpu and Emscripten WebGPU paths; renderer feature availability varies by backend tier',
    items: [
      {
        id: 'voodoo-renderer',
        crateName: 'voodoo-render',
        modulePath: 'voodoo_render::renderer::VoodooRenderer',
        kind: 'Pass',
        symbol: 'VoodooRenderer & RenderSettings',
        summary: 'Single-bind MegaGeometryPool renderer executing 8 coordinated GPU passes per frame.',
        signature: `pub struct RenderSettings {
    pub enable_hiz_occlusion: bool,
    pub enable_ssr: bool,
    pub enable_contact_shadows: bool,
    pub enable_planar_water: bool,
    pub enable_postfx: bool,
    pub enable_bloom: bool,
    pub enable_fxaa: bool,
    pub enable_motion_blur: bool,
    pub pcss_softness: f32,
    pub bloom_strength: f32,
    pub motion_blur_strength: f32,
    pub exposure: f32,
    pub cull_mode: CullModeKind, // LodBuckets | Meshlet64
}`,
        params: [
          { name: 'RenderSettings::default', ty: 'Defaults', description: 'Hi-Z occlusion off; SSR, contact shadows, planar water, post-processing, bloom, FXAA, and motion blur on. Exposure=1.15, bloom_strength=0.45, motion_blur_strength=0.5.' },
          { name: 'GPUCullAndLOD', ty: 'Compute', description: 'Frustum + Hi-Z occlusion culling + LOD0..LOD3 selection + Subgroup/Atomic compaction' },
          { name: 'SdsmAndCsmShadows', ty: 'Compute + Render', description: 'Depth min/max reduction + 4 texel-snapped cascades with 2-stage PCSS' },
          { name: 'HiZStochasticSSR', ty: 'Compute', description: 'Hierarchical-Z raymarch + parallax-corrected box probes + temporal reprojection' },
          { name: 'PlanarWater', ty: 'Render', description: 'Fresnel planar reflection pass with Gerstner normal ripple distortion' },
        ],
      },
      {
        id: 'live-mesh-streaming',
        crateName: 'voodoo-render',
        modulePath: 'voodoo_render::{MegaGeometryPool, VoodooRenderer}',
        kind: 'Function',
        symbol: 'update_mesh_vertices, update_material & upload_sprite_atlas',
        summary: 'Streams CPU-simulated softbody/cloth vertices directly into MegaVertexBuffer, updates PBR material properties live on GPU buffers, and uploads RGBA8 sprite-sheet atlases.',
        signature: `impl MegaGeometryPool {
    pub fn update_mesh_vertices(&mut self, rhi: &mut dyn RhiDevice, mesh: MeshId, new_vertices: &[PackedVertex]);
}
impl VoodooRenderer {
    pub fn update_material(&mut self, rhi: &mut dyn RhiDevice, mat_id: MaterialId, base_color: [f32; 4], metallic: f32, roughness: f32, emissive: [f32; 3]);
    pub fn material_snapshot(&self, mat_id: MaterialId) -> Option<([f32; 4], f32, f32, [f32; 3])>;
    pub fn upload_sprite_atlas(&mut self, rhi: &mut dyn RhiDevice, width: u32, height: u32, rgba: &[u8]);
}`,
        params: [
          { name: 'new_vertices', ty: '&[PackedVertex]', description: 'Updated world-space positions & smooth normals streamed per frame for softbody meshes' },
          { name: 'update_material', ty: 'MaterialId', description: 'Patches albedo, metallic, roughness, and emissive in GpuMaterials SSBO/UBO live' },
          { name: 'rgba', ty: '&[u8]', description: 'Custom RGBA8 spritesheet pixels (defaults to procedural 8x4 hero/coin/slime/tile atlas)' },
        ],
      },
    ],
  },
  {
    id: 'voodoo-ui',
    crateName: 'voodoo-ui',
    responsibility: 'Backend-independent in-game UI model, hierarchy, widget state, and interaction events',
    targetSupport: 'Platform-independent data/API; rendering and input integration are supplied by runtime/editor hosts',
    items: [
      {
        id: 'ui-canvas',
        crateName: 'voodoo-ui',
        modulePath: 'voodoo_ui::{UiCanvas, UiElement, UiInteractionEvent}',
        kind: 'Struct',
        symbol: 'UiCanvas & UiElement',
        summary: 'Serializable canvas containing parented panels, buttons, switches, labels, and sliders. Widget activation and normalized slider updates are independent of a rendering backend.',
        signature: `pub enum UiElementKind { Panel, Button, Switch, Label, Slider }
pub enum UiTextAlign { Left, Center, Right }

pub struct UiCanvas {
    pub enabled: bool,
    pub next_id: u32,
    pub elements: Vec<UiElement>,
}

impl UiCanvas {
    pub fn add_panel(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) -> u32;
    pub fn add_button(&mut self, name: &str, parent_id: Option<u32>, x: f32, y: f32, w: f32, h: f32, text: &str) -> u32;
    pub fn add_switch(&mut self, name: &str, parent_id: Option<u32>, x: f32, y: f32, w: f32, h: f32, label: &str, is_on: bool) -> u32;
    pub fn add_label(&mut self, name: &str, parent_id: Option<u32>, x: f32, y: f32, w: f32, h: f32, text: &str, font_size: f32) -> u32;
    pub fn add_slider(&mut self, name: &str, parent_id: Option<u32>, x: f32, y: f32, w: f32, h: f32, value: f32, min: f32, max: f32) -> u32;
    pub fn remove(&mut self, id: u32);
    pub fn duplicate(&mut self, id: u32) -> Option<u32>;
}`,
        params: [
          { name: 'UiElement::activate', ty: 'Option<UiInteractionEvent>', description: 'Produces click/toggle events for buttons and switches; other element kinds return None' },
          { name: 'UiElement::set_normalized_value', ty: 'f32 in 0..=1', description: 'Maps normalized input to the slider min_val..max_val range' },
          { name: 'parent_id', ty: 'Option<u32>', description: 'Places an element under a panel; None attaches it to the canvas root' },
        ],
      },
    ],
  },
  {
    id: 'voodoo-runtime',
    crateName: 'voodoo-runtime',
    responsibility: 'Backend-independent runtime facade re-exporting core, assets, graphs, networking, physics, rendering, RHI, UI, and script event scheduling',
    targetSupport: 'Runtime dependency boundary; concrete platform host and renderer remain application-provided',
    items: [
      {
        id: 'runtime-facade',
        crateName: 'voodoo-runtime',
        modulePath: 'voodoo_runtime',
        kind: 'Function',
        symbol: 'Runtime facade & script schedulers',
        summary: 'Provides crate re-exports and backend-independent scheduling helpers; it intentionally does not provide a window, editor, or graphics backend.',
        signature: `pub use voodoo_core as core;
pub use voodoo_gltf as gltf;
pub use voodoo_graph as graph;
pub use voodoo_net as net;
pub use voodoo_physics as physics;
pub use voodoo_render as render;
pub use voodoo_rhi as rhi;
pub use voodoo_ui as ui;

pub fn execute_main_script_frame<H: EngineScriptHost>(
    vm: &mut ScriptVm,
    program: &CompiledProgram,
    on_start_dispatched: &mut bool,
    has_collisions: bool,
    has_net_events: bool,
    host: &mut H,
);

pub fn execute_sub_script_frame<H: EngineScriptHost>(
    programs: &HashMap<EntityId, CompiledProgram>,
    vms: &mut HashMap<EntityId, ScriptVm>,
    loaded: &mut HashSet<EntityId>,
    active_entities: &[EntityId],
    has_collisions: bool,
    has_net_events: bool,
    host: &mut H,
);

pub fn execute_sub_script_event<H: EngineScriptHost>(
    programs: &HashMap<EntityId, CompiledProgram>,
    vms: &mut HashMap<EntityId, ScriptVm>,
    active_entities: &[EntityId],
    event: EventKind,
    host: &mut H,
);`,
        params: [
          { name: 'Main script schedule', ty: 'Loaded once, then OnTick', description: 'Dispatches OnStart once and OnCollision/OnNetEvent only when corresponding events are present' },
          { name: 'Runtime boundary', ty: 'No editor/window dependency', description: 'Applications provide the EngineScriptHost adapter and platform-specific services' },
        ],
      },
    ],
  },
  {
    id: 'voodoo-graph',
    crateName: 'voodoo-graph',
    responsibility: 'Unified node canvas engine with editable per-input-pin PinDefault values, naga-validated WGSL ShaderGraph, and Visual Script register bytecode VM',
    targetSupport: 'Pure Rust · Interactive in voodoo-editor or headless simulation',
    items: [
      {
        id: 'pin-default',
        crateName: 'voodoo-graph',
        modulePath: 'voodoo_graph::node::PinDef',
        kind: 'Struct',
        symbol: 'PinDef & PinDefault',
        summary: 'Every non-Exec input pin holds a typed default value edited directly inside the node UI and emitted automatically when no edge is wired.',
        signature: `pub enum PinDefault {
    None,
    Float(f32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Bool(bool),
    String(String),
}`,
        params: [
          { name: 'ShaderGraph resolution', ty: 'WGSL literal', description: 'Unconnected pins emit e.g. vec3<f32>(0.08, 0.22, 0.42) or 0.22 directly into WGSL' },
          { name: 'ScriptCompiler resolution', ty: 'OpCode::LoadConst', description: 'Unconnected pins allocate a register loaded with the edited PinDefault value' },
        ],
      },
      {
        id: 'engine-script-host',
        crateName: 'voodoo-graph',
        modulePath: 'voodoo_graph::script_vm::EngineScriptHost',
        kind: 'Trait',
        symbol: 'EngineScriptHost & ScriptVm',
        summary: 'Register-based VM executing OnStart, OnTick, OnCollision, and OnNetEvent graphs across scene spawning, transforms, materials, MorphTo, Ortho2D sprites, core AABB kinematics, render passes, and target-specific replication transports.',
        signature: `pub trait EngineScriptHost {
    fn get_scene_object(&self, name: &str) -> (usize, bool);
    fn add_mesh(&mut self, name: &str, source: &str, pos: Vec3, rot_deg: Vec3, scale: Vec3, color: Vec3, metallic: f32, roughness: f32) -> usize;
    fn add_glb(&mut self, asset_path: &str, name: &str, pos: Vec3, rot_deg: Vec3, scale: Vec3) -> usize;
    fn add_json_terrain(&mut self, asset_path: &str, pos: Vec3, convex_hull_collider: bool) -> usize;
    fn set_material(&mut self, slot: usize, color: Vec3, alpha: f32, metallic: f32, roughness: f32, emissive: Vec3);
    fn attach_morph_target(&mut self, slot: usize, target_shape: &str);
    fn set_camera_mode(&mut self, mode: u32, ortho_height: f32);
    fn set_sprite_anim(&mut self, slot: usize, enabled: bool, cols: u32, rows: u32, start_frame: u32, frame_count: u32, fps: f32, flip_x: bool, billboard_y: bool);
    fn add_kinematic_box(&mut self, slot: usize, role: u32, half_extents: Vec3);
    fn kinematic_move_and_slide(&mut self, slot: usize, delta: Vec3) -> (bool, bool);
    fn kinematic_raycast(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> (bool, f32, Vec3);
    fn kinematic_overlap_check(&self, center: Vec3, half_extents: Vec3, mask: u32) -> (bool, usize);
    fn physics_switch_to_kinematic(&mut self, slot: usize);
    fn physics_switch_to_rigidbody(&mut self, slot: usize);
    fn physics_switch_to_static(&mut self, slot: usize);
    fn physics_move_kinematic(&mut self, slot: usize, pos: Vec3, euler_deg: Vec3);
    fn physics_get_motion(&self, slot: usize) -> (u32, bool, bool);
    fn net_connect(&mut self, url: &str, room: &str);
    fn net_activate_full_pos_rot(&mut self, slot: usize, enabled: bool, rate_hz: f32);
    fn net_set_entity_sync(&mut self, slot: usize, pos: bool, rot: bool, scale: bool, anim: bool, sprite: bool, material: bool, rate_hz: f32);
    fn net_emit_position(&mut self, slot: usize, pos: Vec3);
    fn net_emit_rotation(&mut self, slot: usize, euler_deg: Vec3);
    fn net_emit_scale(&mut self, slot: usize, scale: Vec3);
    fn net_emit_transform(&mut self, slot: usize, pos: Vec3, euler_deg: Vec3);
    fn net_emit_vertex_anim(&mut self, slot: usize, mode: u32, speed: f32, amp: f32, freq: f32, morph_weight: f32);
    fn net_emit_sprite_anim(&mut self, slot: usize, enabled: bool, start_frame: u32, frame_count: u32, fps: f32, flip_x: bool);
    fn net_emit_material(&mut self, slot: usize, color: Vec3, alpha: f32, metallic: f32, roughness: f32, emissive: Vec3);
}`,
        params: [
          { name: 'AssetRegistry', ty: 'assets/', description: 'Scans .glb/.gltf/.json in assets/ (desktop disk, Emscripten --preload-file, and bundled fallbacks)' },
          { name: 'Granular Net Sync', ty: 'NetEmitMask', description: 'Per-entity bitmask + one-shot RPC nodes emit Position, Rotation, Scale, Pos+Rot, VertexAnim, SpriteAnim, or Material changes' },
        ],
      },
    ],
  },
  {
    id: 'voodoo-physics-net',
    crateName: 'voodoo-physics · voodoo-net · voodoo-signaling',
    responsibility: 'Jolt Physics C++ bridge with deterministic fallback, native WebSocket replication, and Emscripten WebRTC DataChannel/signaling support',
    targetSupport: 'Desktop · Android NDK · iOS Metal · Emscripten WASM',
    items: [
      {
        id: 'physics-world',
        crateName: 'voodoo-physics',
        modulePath: 'voodoo_physics::world::PhysicsWorld',
        kind: 'Struct',
        symbol: 'PhysicsWorld (switchToKinematic · switchToRigidbody)',
        summary: 'Full real Jolt Physics C++ world (compiled via build.rs when JOLT_PHYSICS_DIR is set) with deterministic rigid-body fallback, supporting runtime switching between Dynamic RigidBody, Kinematic (Transform/MoveKinematic driven), and Static modes.',
        signature: `pub struct PhysicsWorld { /* ... */ }
impl PhysicsWorld {
    pub fn new(gravity: Vec3) -> Self;
    pub fn add_body(&mut self, entity: EntityId, transform: Transform, desc: BodyDesc) -> u32;
    pub fn switch_to_kinematic(&mut self, entity: EntityId);  // alias: switchToKinematic
    pub fn switch_to_rigidbody(&mut self, entity: EntityId);  // alias: switchToRigidbody
    pub fn switch_to_static(&mut self, entity: EntityId);     // alias: switchToStatic
    pub fn set_motion_type(&mut self, entity: EntityId, motion: MotionType);
    pub fn move_kinematic(&mut self, entity: EntityId, pos: Vec3, rot: Quat, dt: f32);
    pub fn set_body_transform(&mut self, entity: EntityId, pos: Vec3, rot: Quat);
    pub fn motion_type(&self, entity: EntityId) -> Option<MotionType>;
    pub fn apply_impulse(&mut self, entity: EntityId, impulse: Vec3);
    pub fn step_and_sync(&mut self, dt: f32, transforms: &mut TransformPool) -> Vec<CollisionEvent>;
    pub fn step_and_sync_into(&mut self, dt: f32, transforms: &mut TransformPool, collisions: &mut Vec<CollisionEvent>);
}`,
        params: [
          { name: 'jolt-cpp', ty: 'Cargo feature', description: 'Enables extern "C" linkage against JoltPhysics/libJolt.a with mAllowDynamicOrKinematic = true' },
          { name: 'switchToKinematic', ty: 'Real Physics', description: 'Switches a real Jolt body to EMotionType::Kinematic (clears velocity; moves via MoveKinematic / Transform and pushes Dynamic bodies)' },
          { name: 'switchToRigidbody', ty: 'Real Physics', description: 'Switches a Kinematic/Static Jolt body back to EMotionType::Dynamic (full gravity, mass inertia & collision response)' },
        ],
      },
      {
        id: 'softbody-xpbd',
        crateName: 'voodoo-physics',
        modulePath: 'voodoo_physics::softbody::SoftBodyMesh',
        kind: 'Struct',
        symbol: 'SoftBodyMesh (XPBD Solver)',
        summary: 'Extended Position Based Dynamics softbody & cloth solver welding mesh seams into particles, solving structural/bending/volumetric constraints, obstacle collisions, and smooth normal recomputation.',
        signature: `pub enum SoftBodyKind { VolumetricGel, Cloth }

impl SoftBodyMesh {
    pub fn from_indexed_mesh(positions: &[[f32; 3]], indices: &[u32], world_offset: Vec3, kind: SoftBodyKind, compliance: f32) -> Self;
    pub fn pin_top_corners(&mut self, x_span_ratio: f32);
    pub fn set_compliance(&mut self, structural_compliance: f32);
    pub fn apply_poke_impulse(&mut self, origin: Vec3, radius: f32, impulse: Vec3);
    pub fn step(&mut self, dt: f32, gravity: Vec3);
    pub fn write_to_mesh(&self, write_vertex: impl FnMut(usize, [f32; 3], [f32; 3]));
}`,
        params: [
          { name: 'compliance', ty: 'f32', description: 'Inverse stiffness (lower = stiffer cloth/gel; higher = extra squishy)' },
          { name: 'obstacles', ty: 'Vec<SphereObstacle>', description: 'Analytic sphere colliders pushing soft vertices smoothly around obstacles' },
        ],
      },
      {
        id: 'net-transport',
        crateName: 'voodoo-net',
        modulePath: 'voodoo_net::{NetEmitMask, NetworkSession, ReplicationPacket}',
        kind: 'Trait',
        symbol: 'NetEmitMask & ReplicationPacket',
        summary: 'Per-entity channel bitmasks (Full Pos+Rot, Position, Rotation, Scale, VertexAnim, SpriteAnim, Material) and dirty delta emission at configurable Hz. Native builds use WebSocket packets; Emscripten can use a WebRTC DataChannel.',
        signature: `pub struct NetEmitMask(pub u32); // POSITION | ROTATION | SCALE | VERTEX_ANIM | SPRITE_ANIM | MATERIAL | POS_AND_ROT | ALL

pub enum ReplicationPacket {
    TransformSnapshot { entity_slot: u32, pos: [f32; 3], rot: [f32; 4] },
    PositionSync      { entity_slot: u32, pos: [f32; 3] },
    RotationSync      { entity_slot: u32, rot: [f32; 4] },
    ScaleSync         { entity_slot: u32, scale: [f32; 3] },
    VertexAnimSync    { entity_slot: u32, mode: u32, speed: f32, amplitude: f32, frequency: f32, morph_weight: f32 },
    SpriteAnimSync    { entity_slot: u32, enabled: bool, start_frame: u32, frame_count: u32, fps: f32, flip_x: bool },
    MaterialSync      { entity_slot: u32, base_color: [f32; 4], metallic: f32, roughness: f32, emissive: [f32; 3] },
    ApplyImpulseRpc   { entity_slot: u32, impulse: [f32; 3] },
}

impl NetworkSession {
    pub fn set_entity_sync(&mut self, slot: u32, mask: NetEmitMask, emit_hz: f32);
    pub fn emit_position(&mut self, slot: u32, pos: [f32; 3]);
    pub fn emit_rotation(&mut self, slot: u32, rot: [f32; 4]);
    pub fn emit_scale(&mut self, slot: u32, scale: [f32; 3]);
    pub fn emit_vertex_anim(&mut self, slot: u32, mode: u32, speed: f32, amplitude: f32, frequency: f32, morph_weight: f32);
    pub fn emit_sprite_anim(&mut self, slot: u32, enabled: bool, start_frame: u32, frame_count: u32, fps: f32, flip_x: bool);
    pub fn emit_material(&mut self, slot: u32, base_color: [f32; 4], metallic: f32, roughness: f32, emissive: [f32; 3]);
}`,
        params: [
          { name: 'NetEmitMask', ty: 'u32 bitflags', description: 'Activate full Pos+Rot or toggle Position, Rotation, Scale, VertexAnim, SpriteAnim, Material independently' },
          { name: 'emit_tracked_deltas', ty: 'Delta tracker', description: 'Queues subscribed channel updates only when tracked values change; transport is target-dependent' },
          { name: 'voodoo-signaling', ty: 'ws://0.0.0.0:9090/ws', description: 'Axum room relay handling Join, Offer, Answer, and IceCandidate signaling' },
        ],
      },
    ],
  },
  {
    id: 'examples-suite',
    crateName: 'examples/',
    responsibility: 'Ten progressive single-source demos runnable natively or via wasm32-unknown-emscripten',
    targetSupport: 'cargo run -p voodoo-editor --example <name>',
    items: [
      {
        id: 'all-examples',
        crateName: 'examples/',
        modulePath: 'examples/01..10',
        kind: 'Example',
        symbol: 'Progressive Demo Suite (01–10)',
        summary: 'Covers everything from drawing a minimal PBR cube to GPU morphTo shapes, vertex animations, .glb clips, ragdoll & XPBD softbody physics, first-person exploration, orthographic pseudo-2D spritesheets, core non-physics AABB kinematic collision, and multiplayer visual scripts.',
        signature: `cargo run -p voodoo-editor --example 01_draw_cube
cargo run -p voodoo-editor --example 02_procedural_factory_morph
cargo run -p voodoo-editor --example 03_vertex_anim_sets
cargo run -p voodoo-editor --example 04_glb_animations
cargo run -p voodoo-editor --example 05_ragdoll_physics
cargo run -p voodoo-editor --example 06_visual_script_multiplayer
cargo run -p voodoo-editor --example 07_first_person_controller
cargo run -p voodoo-editor --example 08_pseudo2d_spritesheet
cargo run -p voodoo-editor --example 09_softbody_physics
cargo run -p voodoo-editor --example 10_kinematic_custom_aabb`,
        params: [
          { name: '01_draw_cube', ty: 'Basic', description: 'Spinning hammered copper PBR cube with CSM+PCSS shadows' },
          { name: '02_procedural_factory_morph', ty: 'Geometry', description: 'TorusKnot, Capsule, Icosphere, Terrain + GPU morphTo Sphere->Knot' },
          { name: '03_vertex_anim_sets', ty: 'Shaders', description: 'Wave, Tornado, Pulse & FlagFlutter vertex animations with live shadows' },
          { name: '04_glb_animations', ty: 'Assets', description: 'Loads any .glb clip via CLI arg or runs articulated hierarchical robot rig' },
          { name: '05_ragdoll_physics', ty: 'Physics', description: '7-body articulated ragdoll with capsule limbs and impulse launcher' },
          { name: '06_visual_script_multiplayer', ty: 'Scripting', description: 'OnStart AddMesh + AddGlb(assets/models/obj/pyramid.glb), GetSceneObject, RotateEuler, VertexAnim & WebRTC RPC' },
          { name: '07_first_person_controller', ty: 'FPS', description: 'WASD + Jump walkable platform arena with mouse-look, player spotlight torch, crosshair & crate impulses' },
          { name: '08_pseudo2d_spritesheet', ty: 'Ortho 2D', description: 'ProjectionMode::Orthographic + 8x4 animated Hero/Coin/Slime spritesheets + parallax bricks & 3D shadows' },
          { name: '09_softbody_physics', ty: 'SoftBody', description: 'XPBD Gel Cube, Gel Sphere over rigid pedestal & wind-blown Cloth Banner streaming live to MegaGeometryPool' },
          { name: '10_kinematic_custom_aabb', ty: 'Core AABB', description: 'Zero-physics voodoo_core::KinematicCustomSystem demo: AABB wall slide, stair step-ups, TriggerZone pickups & slab raycasts' },
        ],
      },
    ],
  },
];

export { NODE_CATALOG } from './nodeCatalog.generated';
