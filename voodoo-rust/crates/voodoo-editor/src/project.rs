//! Editor-owned project discovery, filesystem state, and save/load workflow.

pub use voodoo_runtime::project::*;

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
