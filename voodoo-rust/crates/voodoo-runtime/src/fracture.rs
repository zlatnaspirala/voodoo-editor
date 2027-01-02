//! Runtime ownership for independently rendered fracture fragments.
//!
//! This stage only creates renderable pieces. Physics backends are deliberately
//! kept out of this module so the same generated geometry can later feed either
//! KinematicCustom debris or native Jolt convex bodies.

use std::collections::HashMap;

use glam::{Mat4, Vec3};
use voodoo_core::{EntityId, MeshId, Scene, Transform};
use voodoo_gltf::{MeshFragment, PlaneSliceResult, SliceError, slice_mesh_by_plane};
use voodoo_render::VoodooRenderer;

#[derive(Debug, Clone, PartialEq)]
pub struct FractureFragments {
    pub positive: EntityId,
    pub negative: EntityId,
    /// Local-space vertices used to build convex physics colliders.
    pub positive_convex_points: Vec<[f32; 3]>,
    pub negative_convex_points: Vec<[f32; 3]>,
    /// Volume estimates let dynamic fragment masses preserve the source total.
    pub positive_volume: f32,
    pub negative_volume: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FractureRuntimeError {
    SourceEntityMissing,
    SourceMeshInstanceMissing,
    SourceMeshMismatch,
    SourceTransformMissing,
    AlreadyFractured,
    Slice(SliceError),
}

impl std::fmt::Display for FractureRuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SourceEntityMissing => write!(f, "fracture source entity does not exist"),
            Self::SourceMeshInstanceMissing => write!(f, "fracture source has no render mesh instance"),
            Self::SourceMeshMismatch => write!(f, "provided source mesh does not match the entity render instance"),
            Self::SourceTransformMissing => write!(f, "fracture source has no local transform"),
            Self::AlreadyFractured => write!(f, "fracture source has already been split"),
            Self::Slice(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for FractureRuntimeError {}

impl From<SliceError> for FractureRuntimeError {
    fn from(value: SliceError) -> Self {
        Self::Slice(value)
    }
}

#[derive(Debug, Clone, Copy)]
struct SourceVisibility {
    entity: EntityId,
    visible: bool,
}

/// Creates and tracks per-fragment scene entities and private renderer meshes.
///
/// The original entity is retained but hidden, rather than despawned, so the
/// source hierarchy and asset reference remain available for later restoration,
/// networking, and editor undo integration.
#[derive(Default)]
pub struct FractureRuntimeSystem {
    fractured_sources: HashMap<EntityId, FractureFragments>,
    source_visibility: HashMap<EntityId, SourceVisibility>,
}

impl FractureRuntimeSystem {
    /// Slice one entity's mesh using a plane in that mesh's local coordinate space.
    ///
    /// Each fragment receives a private GPU mesh and a sibling scene entity. The
    /// fragment mesh is recentered around its estimated centroid; the centroid is
    /// folded into the new entity's local transform so the visible world-space
    /// surface remains in exactly the same place, including nested parents.
    pub fn split_entity_by_plane(
        &mut self,
        scene: &mut Scene,
        renderer: &mut VoodooRenderer,
        source_entity: EntityId,
        source_mesh: MeshId,
        source_geometry: &voodoo_gltf::GeometryBucket,
        plane_normal: Vec3,
        plane_distance: f32,
        separation: f32,
    ) -> Result<FractureFragments, FractureRuntimeError> {
        if !scene.entities.contains_key(source_entity) {
            return Err(FractureRuntimeError::SourceEntityMissing);
        }
        if self.fractured_sources.contains_key(&source_entity) {
            return Err(FractureRuntimeError::AlreadyFractured);
        }
        let source_instance = scene.instances.iter()
            .find(|instance| instance.entity == source_entity)
            .copied()
            .ok_or(FractureRuntimeError::SourceMeshInstanceMissing)?;
        if source_instance.mesh != source_mesh {
            return Err(FractureRuntimeError::SourceMeshMismatch);
        }
        let source_local = scene.transforms.local(source_entity)
            .ok_or(FractureRuntimeError::SourceTransformMissing)?;
        let source_parent = scene.parent(source_entity);
        let (source_name, source_active) = scene.entities.get(source_entity)
            .map(|meta| (meta.name.clone(), meta.active))
            .unwrap_or_else(|| ("Fracture".to_string(), true));

        // Slice before mutating the scene so invalid planes leave the source untouched.
        let PlaneSliceResult { positive, negative } =
            slice_mesh_by_plane(source_geometry, plane_normal, plane_distance)?;

        let positive_local = recenter_fragment(positive);
        let negative_local = recenter_fragment(negative);
        // The collider uses the exact sliced surface vertices, not a box fitted
        // to the fragment bounds. Jolt builds a convex hull from these points.
        let positive_convex_points = convex_points(&positive_local);
        let negative_convex_points = convex_points(&negative_local);
        let positive_volume = positive_local.volume_estimate;
        let negative_volume = negative_local.volume_estimate;
        let mut positive_transform = fragment_transform(source_local, positive_local.centroid);
        let mut negative_transform = fragment_transform(source_local, negative_local.centroid);
        // Fragment translations are in parent space. Rotate the local cut normal
        // without applying scale to the direction; account for scale separately in
        // the displacement distance below.
        let local_axis = plane_normal.normalize_or_zero();
        let parent_axis = (source_local.rotation * local_axis).normalize_or_zero();
        // GeometryBucket stores a bounding sphere. Estimate the cut object's width
        // along the scaled normal, then move each half by a quarter of that width.
        // This makes the cut visibly open instead of leaving the fragments nearly
        // touching at the original center point.
        let scaled_axis_length = (source_local.scale * local_axis).length();
        let source_width = source_geometry.bounds.radius * 2.0 * scaled_axis_length;
        let visible_gap = separation.max(source_width.abs() * 0.3).max(0.02);
        let half_gap = visible_gap * 0.5;
        positive_transform.translation += parent_axis * half_gap;
        negative_transform.translation -= parent_axis * half_gap;

        // The MegaGeometryPool is append-only: every fragment receives its own mesh
        // allocation, preventing writes or later simulation from touching shared assets.
        let positive_mesh = renderer.geometry.push_geometry(&positive_local.geometry);
        let negative_mesh = renderer.geometry.push_geometry(&negative_local.geometry);

        let positive_entity = scene.spawn_entity(
            format!("{source_name}_fragment_positive"),
            positive_transform,
            source_parent,
        );
        let negative_entity = scene.spawn_entity(
            format!("{source_name}_fragment_negative"),
            negative_transform,
            source_parent,
        );

        scene.attach_mesh(
            positive_entity,
            positive_mesh,
            source_instance.material,
            positive_local.geometry.bounds,
        );
        scene.attach_mesh(
            negative_entity,
            negative_mesh,
            source_instance.material,
            negative_local.geometry.bounds,
        );

        // Preserve source visibility/activation as well as shadow behavior. A hidden
        // or disabled source must not unexpectedly become visible after a fracture call.
        if let Some(meta) = scene.entities.get_mut(positive_entity) { meta.active = source_active; }
        if let Some(meta) = scene.entities.get_mut(negative_entity) { meta.active = source_active; }
        if let Some(instance) = scene.instances.iter_mut().find(|item| item.entity == positive_entity) {
            instance.cast_shadows = source_instance.cast_shadows;
            instance.visible = source_instance.visible;
        }
        if let Some(instance) = scene.instances.iter_mut().find(|item| item.entity == negative_entity) {
            instance.cast_shadows = source_instance.cast_shadows;
            instance.visible = source_instance.visible;
        }
        if let Some(instance) = scene.instances.iter_mut().find(|item| item.entity == source_entity) {
            instance.visible = false;
        }
        self.source_visibility.insert(source_entity, SourceVisibility {
            entity: source_entity,
            visible: source_instance.visible,
        });

        let fragments = FractureFragments {
            positive: positive_entity,
            negative: negative_entity,
            positive_convex_points,
            negative_convex_points,
            positive_volume,
            negative_volume,
        };
        self.fractured_sources.insert(source_entity, fragments.clone());
        scene.instances_dirty = true;
        Ok(fragments)
    }

    /// Return the two runtime entities created for a source object, if it was split.
    pub fn fragments_of(&self, source: EntityId) -> Option<FractureFragments> {
        self.fractured_sources.get(&source).cloned()
    }

    /// Restore one source before the editor removes its Play-session fragment entities.
    pub fn restore_source(&mut self, scene: &mut Scene, source: EntityId) -> bool {
        let Some(fragments) = self.fractured_sources.remove(&source) else {
            return false;
        };
        for fragment in [fragments.positive, fragments.negative] {
            if let Some(instance) = scene.instances.iter_mut().find(|item| item.entity == fragment) {
                instance.visible = false;
            }
        }
        if let Some(saved) = self.source_visibility.remove(&source) {
            if let Some(instance) = scene.instances.iter_mut().find(|item| item.entity == saved.entity) {
                instance.visible = saved.visible;
            }
        }
        scene.instances_dirty = true;
        true
    }

    /// Restore every source at the end of Play. The editor then despawns all
    /// entities created after its Play baseline, including these hidden fragments.
    pub fn restore_all(&mut self, scene: &mut Scene) -> usize {
        let sources: Vec<EntityId> = self.fractured_sources.keys().copied().collect();
        let mut restored = 0;
        for source in sources {
            restored += usize::from(self.restore_source(scene, source));
        }
        restored
    }
}

/// Keep a bounded, finite point cloud for a convex physics collider.
fn convex_points(fragment: &MeshFragment) -> Vec<[f32; 3]> {
    use std::collections::HashSet;

    // Geometry streams duplicate vertices at triangle/material seams. Quantized
    // keys make deduplication linear-time instead of comparing every point pair.
    let mut seen = HashSet::new();
    let mut points = Vec::new();
    for vertex in &fragment.geometry.vertices {
        let point = vertex.position;
        if !point.iter().all(|value| value.is_finite()) {
            continue;
        }
        let key = (
            (point[0] * 100_000.0).round() as i64,
            (point[1] * 100_000.0).round() as i64,
            (point[2] * 100_000.0).round() as i64,
        );
        if seen.insert(key) {
            points.push(point);
        }
    }

    // Keep native convex-hull creation bounded for dense imported meshes. Even
    // deterministic sampling retains points across the whole generated surface.
    const MAX_CONVEX_POINTS: usize = 256;
    if points.len() > MAX_CONVEX_POINTS {
        let source = points;
        let last = source.len() - 1;
        return (0..MAX_CONVEX_POINTS)
            .map(|index| source[index * last / (MAX_CONVEX_POINTS - 1)])
            .collect();
    }
    points
}

/// Shift vertices around their volume centroid and recompute local bounds. This
/// gives every fragment a useful pivot for later rigid-body and kinematic motion.
fn recenter_fragment(mut fragment: MeshFragment) -> MeshFragment {
    for vertex in &mut fragment.geometry.vertices {
        let position = Vec3::from_array(vertex.position) - fragment.centroid;
        vertex.position = position.to_array();
    }
    fragment.bounds_min -= fragment.centroid;
    fragment.bounds_max -= fragment.centroid;
    fragment.geometry.bounds = voodoo_gltf::geometry::compute_bounds(&fragment.geometry.vertices);
    fragment.centroid = Vec3::ZERO;
    fragment
}

/// The new sibling keeps the source's parent-space orientation and scale. Applying
/// the centroid translation after the source local matrix preserves nested transforms.
fn fragment_transform(source_local: Transform, source_local_centroid: Vec3) -> Transform {
    let matrix = source_local.to_matrix() * Mat4::from_translation(source_local_centroid);
    let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
    Transform { translation, rotation, scale }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recentered_fragment_origin_maps_to_original_centroid() {
        let source = Transform {
            translation: Vec3::new(4.0, -2.0, 7.0),
            rotation: glam::Quat::from_rotation_y(0.7),
            scale: Vec3::new(2.0, 1.5, 0.5),
        };
        let centroid = Vec3::new(0.5, -0.25, 0.75);
        let fragment = fragment_transform(source, centroid);
        let expected = source.to_matrix().transform_point3(centroid);
        let actual = fragment.to_matrix().transform_point3(Vec3::ZERO);
        assert!((actual - expected).length() < 1.0e-4);
    }

    #[test]
    fn recentered_fragment_preserves_world_position_under_nested_parent() {
        let parent = Transform {
            translation: Vec3::new(-3.0, 5.0, 2.0),
            rotation: glam::Quat::from_rotation_z(-0.35),
            scale: Vec3::new(1.25, 0.8, 1.6),
        };
        let source = Transform {
            translation: Vec3::new(4.0, -2.0, 7.0),
            rotation: glam::Quat::from_rotation_y(0.7),
            scale: Vec3::new(2.0, 1.5, 0.5),
        };
        let centroid = Vec3::new(0.5, -0.25, 0.75);
        let fragment = fragment_transform(source, centroid);

        let expected_world = parent.to_matrix()
            * source.to_matrix()
            * Mat4::from_translation(centroid);
        let actual_world = parent.to_matrix() * fragment.to_matrix();

        for local_point in [
            Vec3::ZERO,
            Vec3::new(0.2, -0.4, 0.7),
            Vec3::new(-1.0, 0.5, 0.25),
        ] {
            let expected = expected_world.transform_point3(local_point);
            let actual = actual_world.transform_point3(local_point);
            assert!(
                (actual - expected).length() < 1.0e-4,
                "nested fragment point moved: expected {expected:?}, got {actual:?}"
            );
        }
    }
}
