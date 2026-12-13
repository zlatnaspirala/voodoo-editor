use serde::{Deserialize, Serialize};
use voodoo_core::{
    LightData, ReflectionProbeData, SpriteSheetAnim, Transform, VertexAnimParams, WaterPlaneData,
};
use voodoo_graph::{NodeGraph, ScriptNodeKind, ScriptVariable, ShaderNodeKind};
use voodoo_gltf::geometry::compute_bounds;
use voodoo_gltf::{GeometryBucket, Meshlet64, PackedVertex};
use crate::input::CinematicCameraPath;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SavedPrimitiveKind {
    #[default]
    Empty,
    Sphere,
    Box,
    Plane,
    PlanarWater,
    Light,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedMaterial {
    #[serde(default)]
    pub textures: voodoo_gltf::PbrMaterialTextureSet,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
}

/// Material assignment for one mesh slot on a scene entity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedMeshMaterial {
    pub slot_index: usize,
    #[serde(default)]
    pub material: Option<SavedMaterial>,
    #[serde(default)]
    pub material_asset: Option<String>,
}

/// Serializable CPU geometry for one scene mesh. GPU handles are deliberately not persisted.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedMeshGeometry {
    pub vertices: Vec<SavedMeshVertex>,
    pub lod_indices: [Vec<u32>; 4],
    pub lod_thresholds: [f32; 4],
    pub meshlets: Vec<SavedMeshlet64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SavedMeshlet64 {
    pub index_offset: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    pub _pad: u32,
    pub bounding_sphere: [f32; 4],
    pub cone_axis_cutoff: [f32; 4],
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SavedMeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
}

impl SavedMeshGeometry {
    pub fn from_bucket(bucket: &GeometryBucket) -> Self {
        Self {
            vertices: bucket.vertices.iter().map(|vertex| SavedMeshVertex {
                position: vertex.position,
                normal: vertex.normal,
                tangent: vertex.tangent,
                uv: vertex.uv,
            }).collect(),
            lod_indices: bucket.lod_indices.clone(),
            lod_thresholds: bucket.lod_thresholds,
            meshlets: bucket.meshlets.iter().map(|meshlet| SavedMeshlet64 {
                index_offset: meshlet.index_offset,
                index_count: meshlet.index_count,
                base_vertex: meshlet.base_vertex,
                _pad: meshlet._pad,
                bounding_sphere: meshlet.bounding_sphere,
                cone_axis_cutoff: meshlet.cone_axis_cutoff,
            }).collect(),
        }
    }

    pub fn into_bucket(self) -> GeometryBucket {
        let vertices: Vec<PackedVertex> = self.vertices.into_iter().map(|vertex| PackedVertex {
            position: vertex.position,
            normal: vertex.normal,
            tangent: vertex.tangent,
            uv: vertex.uv,
        }).collect();
        let meshlets: Vec<Meshlet64> = self.meshlets.into_iter().map(|meshlet| Meshlet64 {
            index_offset: meshlet.index_offset,
            index_count: meshlet.index_count,
            base_vertex: meshlet.base_vertex,
            _pad: meshlet._pad,
            bounding_sphere: meshlet.bounding_sphere,
            cone_axis_cutoff: meshlet.cone_axis_cutoff,
        }).collect();
        let bounds = compute_bounds(&vertices);
        GeometryBucket {
            vertices,
            lod_indices: self.lod_indices,
            lod_thresholds: self.lod_thresholds,
            meshlets,
            bounds,
        }
    }
}

/// Complete persisted state for one attached mesh instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedMeshSlot {
    pub slot_index: usize,
    pub geometry_index: usize,
    #[serde(default)]
    pub material: Option<SavedMaterial>,
    #[serde(default)]
    pub material_asset: Option<String>,
    #[serde(default)]
    pub vertex_anim: Option<VertexAnimParams>,
    #[serde(default)]
    pub sprite: Option<SpriteSheetAnim>,
    #[serde(default = "default_true")]
    pub cast_shadows: bool,
    #[serde(default = "default_true")]
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SavedPhysics {
    /// 0 = Box, 1 = Sphere
    pub shape_kind: u8,
    pub half_extents: [f32; 3],
    pub radius: f32,
    /// 0 = Static, 1 = Kinematic, 2 = Dynamic
    pub motion: u8,
    pub mass: f32,
    pub restitution: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubScriptData {
    pub id: String,
    pub name: String,
    pub is_controller: bool,
    pub graph: NodeGraph<ScriptNodeKind>,
}

impl SubScriptData {
    pub fn new(owner_name: &str, is_controller: bool) -> Self {
        let ts = {
            #[cfg(not(target_arch = "wasm32"))]
            {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0)
            }
            #[cfg(target_arch = "wasm32")]
            {
                0
            }
        };
        let clean_owner = owner_name.to_lowercase().replace(' ', "_");
        let id = format!("subscript_{clean_owner}_{ts}");
        let name = if is_controller {
            format!("{owner_name}_Controller")
        } else {
            format!("{owner_name}_SubScript")
        };
        let graph = voodoo_graph::create_subscript_graph(owner_name, is_controller);
        Self {
            id,
            name,
            is_controller,
            graph,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedEntity {
    pub name: String,
    pub active: bool,
    pub transform: Transform,
    pub primitive: SavedPrimitiveKind,
    pub water: Option<WaterPlaneData>,
    #[serde(default)]
    pub light: Option<LightData>,
    pub material: Option<SavedMaterial>,
    /// Optional shared material asset path, relative to the project's assets root.
    #[serde(default)]
    pub material_asset: Option<String>,
    /// Per-mesh material assignments; legacy material fields above remain as fallback.
    #[serde(default)]
    pub material_slots: Vec<SavedMeshMaterial>,
    /// Geometry and render state for every attached mesh instance.
    #[serde(default)]
    pub mesh_slots: Vec<SavedMeshSlot>,
    pub physics: Option<SavedPhysics>,
    pub vertex_anim: Option<VertexAnimParams>,
    pub sprite: Option<SpriteSheetAnim>,
    #[serde(default)]
    pub parent_name: Option<String>,
    #[serde(default)]
    pub sub_script: Option<SubScriptData>,
}

fn default_true() -> bool {
    true
}

fn default_motion_blur_strength() -> f32 {
    0.5
}

fn default_next_script_variable_id() -> u64 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedRenderSettings {
    pub enable_hiz_occlusion: bool,
    pub enable_ssr: bool,
    pub enable_contact_shadows: bool,
    pub enable_planar_water: bool,
    #[serde(default = "default_true")]
    pub enable_postfx: bool,
    pub enable_bloom: bool,
    #[serde(default = "default_true")]
    pub enable_fxaa: bool,
    #[serde(default = "default_true")]
    pub enable_motion_blur: bool,
    pub pcss_softness: f32,
    pub bloom_strength: f32,
    #[serde(default = "default_motion_blur_strength")]
    pub motion_blur_strength: f32,
    pub exposure: f32,
    pub cull_meshlet64: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedProjectFile {
    pub version: u32,
    pub project_name: String,
    pub camera_mode: u8,
    #[serde(default)]
    pub cinematic_path: CinematicCameraPath,
    pub camera_yaw: f32,
    pub camera_pitch: f32,
    pub camera_dist: f32,
    pub camera_target: [f32; 3],
    pub ortho_height: f32,
    pub render: SavedRenderSettings,
    pub entities: Vec<SavedEntity>,
    /// Deduplicated geometry table; mesh slots reference entries by index.
    #[serde(default)]
    pub mesh_geometries: Vec<SavedMeshGeometry>,
    pub lights: Vec<LightData>,
    pub probes: Vec<ReflectionProbeData>,
    pub shader_graph: NodeGraph<ShaderNodeKind>,
    pub script_graph: NodeGraph<ScriptNodeKind>,
    #[serde(default)]
    pub script_variables: Vec<ScriptVariable>,
    #[serde(default = "default_next_script_variable_id")]
    pub next_script_variable_id: u64,
    #[serde(default)]
    pub ui_canvas: Option<crate::ui::game_ui::UiCanvas>,
}

#[derive(Debug, Clone)]
pub struct ProjectState {
    pub name: String,
    pub file_path: Option<String>,
    pub dirty: bool,
    pub status_message: String,
    pub available_projects: Vec<String>,
}

impl Default for ProjectState {
    fn default() -> Self {
        let mut s = Self {
            name: "Untitled".into(),
            file_path: None,
            dirty: false,
            status_message: String::new(),
            available_projects: Vec::new(),
        };
        s.rescan_projects();
        s
    }
}

impl ProjectState {
    pub fn display_label(&self) -> String {
        let star = if self.dirty { "*" } else { "" };
        if self.file_path.is_none() {
            format!("{} (Unsaved){}", self.name, star)
        } else {
            format!("{}{}", self.name, star)
        }
    }

    pub fn window_title(&self) -> String {
        format!("Voodoo Rust — {}", self.display_label())
    }

    pub fn sanitize_name(name: &str) -> String {
        let cleaned: String = name
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let trimmed = cleaned.trim();
        if trimmed.is_empty() {
            "Untitled".into()
        } else {
            trimmed.into()
        }
    }

    pub fn rescan_projects(&mut self) {
        self.available_projects.clear();
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(entries) = std::fs::read_dir("projects") {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if name.ends_with(".voodoo.json") {
                            self.available_projects
                                .push(format!("projects/{name}"));
                        }
                    }
                }
                self.available_projects.sort();
            }
        }
    }

    pub fn remove_saved_project(&mut self, path: &str) -> Result<(), String> {
        let path_buf = std::path::Path::new(path);
        let file_name = path_buf
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| "Invalid project path".to_string())?;
        if path_buf.parent() != Some(std::path::Path::new("projects"))
            || !file_name.ends_with(".voodoo.json")
        {
            return Err("Only saved project files inside projects/ can be removed".into());
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            std::fs::remove_file(path).map_err(|e| format!("Failed removing {path}: {e}"))?;
            self.rescan_projects();
            self.status_message = format!("Removed {path}");
            Ok(())
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = path;
            Err("Removing saved projects is unavailable on WASM".into())
        }
    }

    pub fn save_json(&mut self, json: &str) -> Result<String, String> {
        let safe = Self::sanitize_name(&self.name);
        self.name = safe.clone();
        let path = format!("projects/{safe}.voodoo.json");
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::fs::create_dir_all("projects")
                .map_err(|e| format!("Failed creating projects/: {e}"))?;
            std::fs::write(&path, json).map_err(|e| format!("Failed writing {path}: {e}"))?;
            self.file_path = Some(path.clone());
            self.dirty = false;
            self.status_message = format!("Saved {path}");
            self.rescan_projects();
            return Ok(path);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = json;
            self.file_path = Some(path.clone());
            self.dirty = false;
            self.status_message = format!("Saved {path} (in-memory)");
            Ok(path)
        }
    }

    pub fn load_json_from_path(&mut self, path: &str) -> Result<String, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let content =
                std::fs::read_to_string(path).map_err(|e| format!("Failed reading {path}: {e}"))?;
            return Ok(content);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = path;
            Err("Filesystem load is unavailable on WASM".into())
        }
    }
}

#[cfg(test)]
mod material_reference_tests {
    use super::SavedEntity;

    #[test]
    fn legacy_entity_without_material_asset_still_deserializes() {
        let json = r#"{
            "name":"LegacyCube","active":true,
            "transform":{"translation":[0.0,0.0,0.0],"rotation":[0.0,0.0,0.0,1.0],"scale":[1.0,1.0,1.0]},
            "primitive":"Box","water":null,"light":null,"material":null,
            "physics":null,"vertex_anim":null,"sprite":null
        }"#;
        let entity: SavedEntity = serde_json::from_str(json).unwrap();
        assert!(entity.material_asset.is_none());
    }

    #[test]
    fn multiple_mesh_material_slots_round_trip_independently() {
        use super::SavedEntity;
        let json = r#"{
            "name":"MultiMesh","active":true,
            "transform":{"translation":[0.0,0.0,0.0],"rotation":[0.0,0.0,0.0,1.0],"scale":[1.0,1.0,1.0]},
            "primitive":"Box","water":null,"light":null,"material":null,
            "material_slots":[
                {"slot_index":0,"material":null,"material_asset":"materials/Body.material"},
                {"slot_index":1,"material":null,"material_asset":"materials/Trim.material"}
            ],
            "physics":null,"vertex_anim":null,"sprite":null
        }"#;
        let entity: SavedEntity = serde_json::from_str(json).unwrap();
        assert_eq!(entity.material_slots.len(), 2);
        assert_eq!(entity.material_slots[0].material_asset.as_deref(), Some("materials/Body.material"));
        assert_eq!(entity.material_slots[1].material_asset.as_deref(), Some("materials/Trim.material"));
        let encoded = serde_json::to_string(&entity).unwrap();
        let decoded: SavedEntity = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.material_slots[1].slot_index, 1);
        assert_eq!(decoded.material_slots[1].material_asset.as_deref(), Some("materials/Trim.material"));
    }

    #[test]
    fn saved_mesh_geometry_round_trips_vertex_and_lod_data() {
        use super::SavedMeshGeometry;
        use voodoo_gltf::{create_box, GeometryBucket};

        let source: GeometryBucket = create_box(glam::Vec3::splat(0.75));
        let saved = SavedMeshGeometry::from_bucket(&source);
        let json = serde_json::to_string(&saved).unwrap();
        let decoded: SavedMeshGeometry = serde_json::from_str(&json).unwrap();
        let restored = decoded.into_bucket();

        assert_eq!(restored.vertices.len(), source.vertices.len());
        assert_eq!(restored.lod_indices, source.lod_indices);
        assert_eq!(restored.meshlets.len(), source.meshlets.len());
        assert_eq!(restored.vertices[0].position, source.vertices[0].position);
        assert_eq!(restored.vertices[0].normal, source.vertices[0].normal);
        assert_eq!(restored.vertices[0].uv, source.vertices[0].uv);
        assert!(!restored.lod_indices[0].is_empty());
    }

    #[test]
    fn legacy_entity_without_mesh_slots_still_deserializes() {
        let json = r#"{
            "name":"LegacyGeometry","active":true,
            "transform":{"translation":[0.0,0.0,0.0],"rotation":[0.0,0.0,0.0,1.0],"scale":[1.0,1.0,1.0]},
            "primitive":"Box","water":null,"light":null,"material":null,
            "physics":null,"vertex_anim":null,"sprite":null
        }"#;
        let entity: super::SavedEntity = serde_json::from_str(json).unwrap();
        assert!(entity.mesh_slots.is_empty());
    }

    #[test]
    fn legacy_entity_without_material_slots_still_loads() {
        let json = r#"{
            "name":"OldMesh","active":true,
            "transform":{"translation":[0.0,0.0,0.0],"rotation":[0.0,0.0,0.0,1.0],"scale":[1.0,1.0,1.0]},
            "primitive":"Box","water":null,"light":null,"material":null,
            "physics":null,"vertex_anim":null,"sprite":null
        }"#;
        let entity: super::SavedEntity = serde_json::from_str(json).unwrap();
        assert!(entity.material_slots.is_empty());
    }

    #[test]
    fn entity_material_asset_reference_round_trips() {
        let json = r#"{
            "name":"SharedCube","active":true,
            "transform":{"translation":[0.0,0.0,0.0],"rotation":[0.0,0.0,0.0,1.0],"scale":[1.0,1.0,1.0]},
            "primitive":"Box","water":null,"light":null,"material":null,
            "material_asset":"materials/Stone.material",
            "physics":null,"vertex_anim":null,"sprite":null
        }"#;
        let entity: SavedEntity = serde_json::from_str(json).unwrap();
        assert_eq!(entity.material_asset.as_deref(), Some("materials/Stone.material"));
        let encoded = serde_json::to_string(&entity).unwrap();
        let decoded: SavedEntity = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.material_asset, entity.material_asset);
    }
}
