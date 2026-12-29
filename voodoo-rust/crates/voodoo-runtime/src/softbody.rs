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
    /// Per-entity dynamic mesh. Never write simulation vertices into a shared asset mesh.
    mesh: MeshId,
    original_mesh: MeshId,
    original_bounds: voodoo_core::BoundingSphere,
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
        scene: &mut Scene,
        renderer: &mut VoodooRenderer,
        entity: EntityId,
        mesh: MeshId,
        geometry: &GeometryBucket,
        world: Mat4,
        settings: SoftBodySettings,
    ) -> Result<MeshId, String> {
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

        // Replacing settings must first restore the source mesh. The previous
        // simulation mesh is intentionally not reused because it contains deformed data.
        self.remove(entity, scene);
        let Some(instance) = scene.instances.iter().find(|instance| instance.entity == entity) else {
            return Err("Soft-body entity has no render mesh instance".into());
        };
        let original_bounds = instance.local_bounds;

        // Every simulated entity gets a private GPU vertex range. Scene primitives
        // and imported assets commonly share MeshIds (especially cubes).
        let dynamic_mesh = renderer.geometry.push_geometry(geometry);
        let Some(instance) = scene.instances.iter_mut().find(|instance| instance.entity == entity) else {
            return Err("Soft-body entity lost its render mesh instance".into());
        };
        instance.mesh = dynamic_mesh;
        instance.local_bounds.radius = 1_000_000.0;
        scene.instances_dirty = true;

        let mut solver = SoftBodyMesh::from_indexed_mesh(
            &positions,
            indices,
            Vec3::ZERO,
            settings.kind,
            settings.compliance.max(0.0),
        );
        settings.apply_to(&mut solver);
        self.bodies.insert(entity, SoftBodyEntry {
            mesh: dynamic_mesh,
            original_mesh: mesh,
            original_bounds,
            solver,
            vertices: geometry.vertices.clone(),
            settings,
        });
        Ok(dynamic_mesh)
    }

    /// Detach simulation and restore the entity's original shared asset mesh.
    pub fn remove(&mut self, entity: EntityId, scene: &mut Scene) {
        let Some(entry) = self.bodies.remove(&entity) else {
            return;
        };
        if let Some(instance) = scene.instances.iter_mut().find(|instance| instance.entity == entity) {
            instance.mesh = entry.original_mesh;
            instance.local_bounds = entry.original_bounds;
            scene.instances_dirty = true;
        }
    }

    /// Resolve the source mesh when editor settings are changed on an attached body.
    pub fn source_mesh(&self, entity: EntityId) -> Option<MeshId> {
        self.bodies.get(&entity).map(|entry| entry.original_mesh)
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
