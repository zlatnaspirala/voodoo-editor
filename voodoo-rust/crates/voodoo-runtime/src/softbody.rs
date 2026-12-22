//! Shared XPBD soft-body runtime used by the editor and packaged native/Web games.
//! Simulation state is built from the same saved mesh geometry and settings on every target.

use std::collections::HashMap;

use glam::{Mat4, Vec3};
use voodoo_core::{EntityId, MeshId, Scene};
use voodoo_gltf::{GeometryBucket, PackedVertex};
use voodoo_physics::{SoftBodyMesh, SoftBodySettings};
use voodoo_render::VoodooRenderer;
use voodoo_rhi::RhiDevice;

struct SoftBodyEntry {
    mesh: MeshId,
    solver: SoftBodyMesh,
    vertices: Vec<PackedVertex>,
    settings: SoftBodySettings,
}

/// Owns XPBD simulations attached to project entities and streams their deformed
/// vertices into the existing MegaGeometryPool buffers (no per-frame GPU allocation).
#[derive(Default)]
pub struct SoftBodyRuntimeSystem {
    bodies: HashMap<EntityId, SoftBodyEntry>,
}

impl SoftBodyRuntimeSystem {
    /// Attach or replace a soft-body simulation for one entity's mesh.
    /// The world matrix seeds the solver in world space; vertex data is converted
    /// back to mesh-local coordinates when it is streamed to the renderer.
    pub fn attach(
        &mut self,
        entity: EntityId,
        mesh: MeshId,
        geometry: &GeometryBucket,
        world: Mat4,
        settings: SoftBodySettings,
    ) -> Result<(), String> {
        let positions: Vec<[f32; 3]> = geometry.vertices.iter().map(|vertex| {
            world.transform_point3(Vec3::from_array(vertex.position)).to_array()
        }).collect();
        let indices = &geometry.lod_indices[0];
        if positions.len() < 3 || indices.len() < 3 {
            return Err("Soft-body simulation needs a mesh with at least one triangle".into());
        }
        if indices.iter().any(|&index| index as usize >= positions.len()) {
            return Err("Soft-body mesh contains an out-of-range triangle index".into());
        }

        let mut solver = SoftBodyMesh::from_indexed_mesh(
            &positions,
            indices,
            Vec3::ZERO,
            settings.kind,
            settings.compliance.max(0.0),
        );
        settings.apply_to(&mut solver);
        self.bodies.insert(entity, SoftBodyEntry {
            mesh,
            solver,
            vertices: geometry.vertices.clone(),
            settings,
        });
        Ok(())
    }

    pub fn remove(&mut self, entity: EntityId) {
        self.bodies.remove(&entity);
    }

    pub fn settings(&self, entity: EntityId) -> Option<&SoftBodySettings> {
        self.bodies.get(&entity).map(|entry| &entry.settings)
    }

    pub fn is_attached(&self, entity: EntityId) -> bool {
        self.bodies.contains_key(&entity)
    }

    /// Advance active XPBD components and issue partial vertex-buffer writes.
    pub fn step(
        &mut self,
        dt: f32,
        scene: &Scene,
        renderer: &mut VoodooRenderer,
        rhi: &mut dyn RhiDevice,
    ) {
        const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);
        for (&entity, entry) in &mut self.bodies {
            if !entry.settings.enabled || !scene.entities.get(entity).map_or(false, |meta| meta.active) {
                continue;
            }
            let world = scene.transforms.world(entity).unwrap_or(Mat4::IDENTITY);
            let world_to_local = world.inverse();
            entry.solver.wind = Vec3::from_array(entry.settings.wind);
            entry.solver.step(dt, GRAVITY);
            entry.solver.write_to_mesh(|index, world_position, world_normal| {
                let Some(vertex) = entry.vertices.get_mut(index) else {
                    return;
                };
                let local_position = world_to_local.transform_point3(Vec3::from_array(world_position));
                // Convert the world-space solver normal back into mesh-local space.
                let local_normal = world.transpose()
                    .transform_vector3(Vec3::from_array(world_normal))
                    .normalize_or_zero();
                vertex.position = local_position.to_array();
                vertex.normal = if local_normal.length_squared() > 1.0e-8 {
                    local_normal.to_array()
                } else {
                    [0.0, 1.0, 0.0]
                };
            });
            renderer.geometry.update_mesh_vertices(rhi, entry.mesh, &entry.vertices);
        }
    }
}
