use glam::{Quat, Vec2, Vec3};
use crate::force_field::ForceFieldSettings;
use voodoo_core::{EntityId, Transform, TransformPool};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[cfg(not(feature = "jolt-cpp"))]
const TERRAIN_CELL_SIZE: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotionType {
    Static = 0,
    Kinematic = 1,
    Dynamic = 2,
}

/// Physics implementation selected when `voodoo-physics` is compiled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicsBackend {
    /// Jolt Physics through the C++ bridge (`jolt-cpp` feature), native or WebAssembly.
    JoltCpp,
    /// Lightweight deterministic approximation; not equivalent to rigid-body physics.
    DeterministicFallback,
}

/// Publicly inspectable feature set of the selected physics implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicsCapabilities {
    pub rigid_body_dynamics: bool,
    pub collision_events: bool,
    pub triangle_mesh_collision: bool,
    pub convex_hull_collision: bool,
    pub joints_and_ragdolls: bool,
    pub xpbd_soft_bodies: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BodyShape {
    Box {
        half_extents: Vec3,
    },
    Sphere {
        radius: f32,
    },
    ConvexHull {
        points: Vec<[f32; 3]>,
        max_convex_radius: f32,
    },
    TriangleMesh {
        vertices: Vec<[f32; 3]>,
        indices: Vec<u32>,
    },
    /// Finite ground plane in local XZ space. Plane colliders are static.
    Plane { half_extents: Vec2 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BodyDesc {
    pub shape: BodyShape,
    pub motion: MotionType,
    pub mass: f32,
    pub restitution: f32,
}


/// Applies entity/world scale and an additional caller-controlled physics multiplier.
/// Non-uniform sphere scale uses the largest axis as a conservative spherical bound.
pub fn scaled_body_shape(shape: &BodyShape, scale: Vec3) -> BodyShape {
    let scale = scale.abs();
    match shape {
        BodyShape::Box { half_extents } => BodyShape::Box { half_extents: *half_extents * scale },
        BodyShape::Sphere { radius } => BodyShape::Sphere { radius: *radius * scale.max_element() },
        BodyShape::ConvexHull { points, max_convex_radius } => BodyShape::ConvexHull {
            points: points.iter().map(|p| [p[0] * scale.x, p[1] * scale.y, p[2] * scale.z]).collect(),
            max_convex_radius: *max_convex_radius * scale.max_element(),
        },
        BodyShape::TriangleMesh { vertices, indices } => BodyShape::TriangleMesh {
            vertices: vertices.iter().map(|v| [v[0] * scale.x, v[1] * scale.y, v[2] * scale.z]).collect(),
            indices: indices.clone(),
        },
        BodyShape::Plane { half_extents } => BodyShape::Plane {
            half_extents: glam::Vec2::new(half_extents.x * scale.x, half_extents.y * scale.z),
        },
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CollisionEvent {
    pub entity_a: EntityId,
    pub entity_b: EntityId,
    pub impulse: f32,
}

#[cfg(not(feature = "jolt-cpp"))]
struct FallbackBody {
    entity: EntityId,
    shape: BodyShape,
    motion: MotionType,
    mass: f32,
    restitution: f32,
    pos: Vec3,
    rot: Quat,
    vel: Vec3,
}

#[cfg(not(feature = "jolt-cpp"))]
struct FallbackTerrainTri {
    entity: EntityId,
    a: Vec3,
    b: Vec3,
    c: Vec3,
}

/// Resolved state returned by the physics character controller.
#[derive(Debug, Clone, Copy, Default)]
pub struct CharacterState {
    /// Character base position (feet), in world space.
    pub position: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
}

pub struct PhysicsWorld {
    #[cfg(not(feature = "jolt-cpp"))]
    gravity: Vec3,
    accum_dt: f32,
    body_to_entity: HashMap<u32, EntityId>,
    entity_to_body: HashMap<EntityId, u32>,
    entity_motions: HashMap<EntityId, MotionType>,
    entity_body_descs: HashMap<EntityId, BodyDesc>,
    entity_physics_scales: HashMap<EntityId, Vec3>,
    entity_applied_scales: HashMap<EntityId, Vec3>,
    kinematic_targets_scratch: Vec<(u32, Vec3, Quat)>,
    #[cfg(feature = "jolt-cpp")]
    jolt_ptr: *mut crate::ffi::VoodooJoltWorld,
    #[cfg(feature = "jolt-cpp")]
    jolt_transform_scratch: Vec<crate::ffi::VoodooJoltBodyTransform>,
    #[cfg(not(feature = "jolt-cpp"))]
    fallback_character: Option<CharacterState>,
    #[cfg(not(feature = "jolt-cpp"))]
    fallback_bodies: Vec<FallbackBody>,
    #[cfg(not(feature = "jolt-cpp"))]
    fallback_terrain_tris: Vec<FallbackTerrainTri>,
    #[cfg(not(feature = "jolt-cpp"))]
    fallback_terrain_grid: HashMap<(i32, i32), Vec<usize>>,
    #[cfg(not(feature = "jolt-cpp"))]
    collisions: Vec<CollisionEvent>,
}

impl PhysicsWorld {
    pub fn new(gravity: Vec3) -> Self {
        #[cfg(feature = "jolt-cpp")]
        let jolt_ptr = unsafe { crate::ffi::voodoo_jolt_create(gravity.x, gravity.y, gravity.z) };
        #[cfg(feature = "jolt-cpp")]
        assert!(
            !jolt_ptr.is_null(),
            "Jolt failed to create a physics world; check that JOLT_PHYSICS_DIR headers and the linked Jolt library have matching versions and build settings"
        );
        Self {
            #[cfg(not(feature = "jolt-cpp"))]
            gravity,
            accum_dt: 0.0,
            body_to_entity: HashMap::new(),
            entity_to_body: HashMap::new(),
            entity_motions: HashMap::new(),
            entity_body_descs: HashMap::new(),
            entity_physics_scales: HashMap::new(),
            entity_applied_scales: HashMap::new(),
            kinematic_targets_scratch: Vec::new(),
            #[cfg(feature = "jolt-cpp")]
            jolt_ptr,
            #[cfg(feature = "jolt-cpp")]
            jolt_transform_scratch: Vec::new(),
            #[cfg(not(feature = "jolt-cpp"))]
            fallback_character: None,
            #[cfg(not(feature = "jolt-cpp"))]
            fallback_bodies: Vec::new(),
            #[cfg(not(feature = "jolt-cpp"))]
            fallback_terrain_tris: Vec::new(),
            #[cfg(not(feature = "jolt-cpp"))]
            fallback_terrain_grid: HashMap::new(),
            #[cfg(not(feature = "jolt-cpp"))]
            collisions: Vec::new(),
        }
    }

    /// Returns the implementation selected at compile time.
    pub const fn backend(&self) -> PhysicsBackend {
        #[cfg(feature = "jolt-cpp")]
        { PhysicsBackend::JoltCpp }
        #[cfg(not(feature = "jolt-cpp"))]
        { PhysicsBackend::DeterministicFallback }
    }

    /// Describes the guarantees available from the selected implementation.
    /// XPBD soft bodies are provided separately by `SoftBodyMesh` in either build.
    pub const fn capabilities(&self) -> PhysicsCapabilities {
        #[cfg(feature = "jolt-cpp")]
        {
            PhysicsCapabilities {
                rigid_body_dynamics: true,
                collision_events: true,
                triangle_mesh_collision: true,
                convex_hull_collision: true,
                joints_and_ragdolls: false,
                xpbd_soft_bodies: true,
            }
        }
        #[cfg(not(feature = "jolt-cpp"))]
        {
            PhysicsCapabilities {
                rigid_body_dynamics: false,
                collision_events: false,
                triangle_mesh_collision: false,
                convex_hull_collision: false,
                joints_and_ragdolls: false,
                xpbd_soft_bodies: true,
            }
        }
    }

    pub fn clear(&mut self) {
        self.destroy_character();
        self.accum_dt = 0.0;
        #[cfg(feature = "jolt-cpp")]
        {
            let body_ids: Vec<u32> = self.body_to_entity.keys().copied().collect();
            for bid in body_ids {
                unsafe {
                    crate::ffi::voodoo_jolt_remove_body(self.jolt_ptr, bid);
                }
            }
        }
        #[cfg(not(feature = "jolt-cpp"))]
        {
            self.fallback_bodies.clear();
            self.fallback_terrain_tris.clear();
            self.fallback_terrain_grid.clear();
            self.collisions.clear();
        }
        self.body_to_entity.clear();
        self.entity_to_body.clear();
        self.entity_motions.clear();
        self.entity_body_descs.clear();
        self.entity_physics_scales.clear();
        self.entity_applied_scales.clear();
    }

    /// Creates the world's single player character as a feet-origin capsule.
    /// The capsule is owned by the physics backend and is not an ECS rigid body.
    pub fn create_character(&mut self, feet_position: Vec3, radius: f32, half_height: f32) -> bool {
        #[cfg(feature = "jolt-cpp")]
        let (radius, half_height) = (radius.clamp(0.1, 1.0), half_height.max(0.05));
        #[cfg(not(feature = "jolt-cpp"))]
        // The deterministic fallback currently represents the character as a feet-position
        // point against sampled terrain; capsule dimensions are only consumed by Jolt.
        let _ = (radius, half_height);
        #[cfg(feature = "jolt-cpp")]
        unsafe {
            crate::ffi::voodoo_jolt_character_create(self.jolt_ptr, radius, half_height,
                feet_position.x, feet_position.y, feet_position.z) != 0
        }
        #[cfg(not(feature = "jolt-cpp"))]
        {
            self.fallback_character = Some(CharacterState {
                position: feet_position, velocity: Vec3::ZERO, grounded: feet_position.y <= 0.001,
            });
            true
        }
    }

    /// Teleports the physics-owned player capsule to a feet-origin world position.
    /// The teleport clears accumulated velocity so the next move starts at the new location.
    pub fn teleport_character(&mut self, feet_position: Vec3) -> bool {
        #[cfg(feature = "jolt-cpp")]
        unsafe {
            crate::ffi::voodoo_jolt_character_set_position(
                self.jolt_ptr, feet_position.x, feet_position.y, feet_position.z,
            ) != 0
        }
        #[cfg(not(feature = "jolt-cpp"))]
        {
            let Some(character) = self.fallback_character.as_mut() else {
                return false;
            };
            character.position = feet_position;
            character.velocity = Vec3::ZERO;
            character.grounded = false;
            true
        }
    }

    /// Advances the player after the rigid-body world step and returns its resolved state.
    pub fn move_character(&mut self, velocity: Vec3, dt: f32) -> Option<CharacterState> {
        let dt = dt.clamp(0.0, 0.1);
        #[cfg(feature = "jolt-cpp")]
        unsafe {
            let mut position = [0.0_f32; 3];
            let mut resolved_velocity = [0.0_f32; 3];
            let mut grounded = 0_u8;
            let ok = crate::ffi::voodoo_jolt_character_move(self.jolt_ptr,
                velocity.x, velocity.y, velocity.z, dt,
                position.as_mut_ptr(), resolved_velocity.as_mut_ptr(), &mut grounded);
            if ok == 0 { return None; }
            Some(CharacterState { position: Vec3::from_array(position),
                velocity: Vec3::from_array(resolved_velocity), grounded: grounded != 0 })
        }
        #[cfg(not(feature = "jolt-cpp"))]
        {
            let state = self.fallback_character.as_mut()?;
            state.position += velocity * dt;
            state.velocity = velocity;
            if state.position.y <= 0.0 {
                state.position.y = 0.0; state.velocity.y = 0.0; state.grounded = true;
            } else { state.grounded = false; }
            Some(*state)
        }
    }

    pub fn has_character(&self) -> bool {
        #[cfg(feature = "jolt-cpp")]
        unsafe { crate::ffi::voodoo_jolt_character_exists(self.jolt_ptr) != 0 }
        #[cfg(not(feature = "jolt-cpp"))]
        { self.fallback_character.is_some() }
    }

    pub fn destroy_character(&mut self) {
        #[cfg(feature = "jolt-cpp")]
        unsafe { crate::ffi::voodoo_jolt_character_destroy(self.jolt_ptr); }
        #[cfg(not(feature = "jolt-cpp"))]
        { self.fallback_character = None; }
    }

    pub fn backend_name(&self) -> &'static str {
        #[cfg(all(feature = "jolt-cpp", target_os = "emscripten"))]
        {
            "Jolt Physics WebAssembly (ConvexHull + Mesh)"
        }
        #[cfg(all(feature = "jolt-cpp", not(target_os = "emscripten")))]
        {
            "Jolt Physics C++ (ConvexHull + Mesh)"
        }
        #[cfg(all(not(feature = "jolt-cpp"), target_os = "emscripten"))]
        {
            "Deterministic Fallback (Build Jolt WebAssembly; set VOODOO_WEB_JOLT=1)"
        }
        #[cfg(all(not(feature = "jolt-cpp"), not(target_os = "emscripten")))]
        {
            "Deterministic Fallback (Enable feature jolt-cpp + JOLT_PHYSICS_DIR)"
        }
    }

    /// Creates a body using entity scale and no additional physics-only scaling.
    pub fn add_body(&mut self, entity: EntityId, transform: Transform, desc: BodyDesc) -> u32 {
        self.add_body_with_scale(entity, transform, desc, Vec3::ONE)
    }

    /// Applies transform.scale automatically, then applies this additional collider multiplier.
    pub fn add_body_with_scale(&mut self, entity: EntityId, transform: Transform, desc: BodyDesc, physics_scale: Vec3) -> u32 {
        let scaled_shape = scaled_body_shape(&desc.shape, transform.scale * physics_scale);
        let body_motion = if matches!(&scaled_shape, BodyShape::Plane { .. } | BodyShape::TriangleMesh { .. }) { MotionType::Static } else { desc.motion };
        #[cfg(feature = "jolt-cpp")]
        let bid = unsafe {
            match &scaled_shape {
                BodyShape::Box { half_extents } => crate::ffi::voodoo_jolt_add_box(
                    self.jolt_ptr, half_extents.x, half_extents.y, half_extents.z,
                    transform.translation.x, transform.translation.y, transform.translation.z,
                    transform.rotation.x, transform.rotation.y, transform.rotation.z, transform.rotation.w, body_motion as u8, desc.mass),
                BodyShape::Sphere { radius } => crate::ffi::voodoo_jolt_add_sphere(
                    self.jolt_ptr, *radius, transform.translation.x, transform.translation.y, transform.translation.z, body_motion as u8, desc.mass),
                BodyShape::ConvexHull { points, max_convex_radius } => crate::ffi::voodoo_jolt_add_convex_hull(
                    self.jolt_ptr, points.as_ptr() as *const f32, points.len() as u32,
                    transform.translation.x, transform.translation.y, transform.translation.z,
                    transform.rotation.x, transform.rotation.y, transform.rotation.z, transform.rotation.w, body_motion as u8, desc.mass, *max_convex_radius),
                BodyShape::TriangleMesh { vertices, indices } => crate::ffi::voodoo_jolt_add_mesh(
                    self.jolt_ptr, vertices.as_ptr() as *const f32, vertices.len() as u32, indices.as_ptr(), indices.len() as u32,
                    transform.translation.x, transform.translation.y, transform.translation.z,
                    transform.rotation.x, transform.rotation.y, transform.rotation.z, transform.rotation.w),
                BodyShape::Plane { half_extents } => {
                    let hx = half_extents.x; let hz = half_extents.y;
                    let vertices = [-hx, 0.0, -hz, hx, 0.0, -hz, hx, 0.0, hz, -hx, 0.0, hz];
                    let indices = [0_u32, 2, 1, 0, 3, 2];
                    crate::ffi::voodoo_jolt_add_mesh(self.jolt_ptr, vertices.as_ptr(), 4, indices.as_ptr(), 6,
                        transform.translation.x, transform.translation.y, transform.translation.z,
                        transform.rotation.x, transform.rotation.y, transform.rotation.z, transform.rotation.w)
                }
            }
        };
        #[cfg(not(feature = "jolt-cpp"))]
        let bid = {
            if body_motion == MotionType::Static {
                match &scaled_shape {
                    BodyShape::Plane { half_extents } => {
                        let hx = half_extents.x; let hz = half_extents.y;
                        let corners = [Vec3::new(-hx,0.0,-hz),Vec3::new(hx,0.0,-hz),Vec3::new(hx,0.0,hz),Vec3::new(-hx,0.0,hz)]
                            .map(|p| transform.rotation * p + transform.translation);
                        self.fallback_terrain_tris.push(FallbackTerrainTri { entity, a: corners[0], b: corners[2], c: corners[1] });
                        self.fallback_terrain_tris.push(FallbackTerrainTri { entity, a: corners[0], b: corners[3], c: corners[2] });
                    }
                    BodyShape::TriangleMesh { vertices, indices } => {
                        let world = |p: [f32;3]| transform.rotation * Vec3::from_array(p) + transform.translation;
                        for tri in indices.chunks_exact(3) {
                            if let (Some(&a),Some(&b),Some(&c)) = (vertices.get(tri[0] as usize),vertices.get(tri[1] as usize),vertices.get(tri[2] as usize)) {
                                self.fallback_terrain_tris.push(FallbackTerrainTri { entity, a: world(a), b: world(b), c: world(c) });
                            }
                        }
                    }
                    BodyShape::ConvexHull { points, .. } if points.len() >= 3 => {
                        let world = |p: [f32;3]| transform.rotation * Vec3::from_array(p) + transform.translation;
                        for tri in points.windows(3) {
                            self.fallback_terrain_tris.push(FallbackTerrainTri { entity, a: world(tri[0]), b: world(tri[1]), c: world(tri[2]) });
                        }
                    }
                    _ => {}
                }
            }
            let id = self.fallback_bodies.len() as u32 + 1;
            self.fallback_bodies.push(FallbackBody { entity, shape: scaled_shape, motion: body_motion,
                mass: desc.mass, restitution: desc.restitution, pos: transform.translation, rot: transform.rotation, vel: Vec3::ZERO });
            id
        };
        #[cfg(not(feature = "jolt-cpp"))]
        rebuild_terrain_grid(&self.fallback_terrain_tris, &mut self.fallback_terrain_grid);
        self.body_to_entity.insert(bid, entity);
        self.entity_to_body.insert(entity, bid);
        self.entity_motions.insert(entity, body_motion);
        self.entity_body_descs.insert(entity, desc);
        self.entity_physics_scales.insert(entity, physics_scale);
        self.entity_applied_scales.insert(entity, transform.scale);
        bid
    }

    /// Replace one existing body with two convex fragment bodies.
    ///
    /// Both replacements are created before the source is removed. If either
    /// backend allocation fails, any partial replacement is removed and the
    /// original body remains registered.
    pub fn replace_body_with_convex_fragments(
        &mut self,
        source: EntityId,
        fragments: [(EntityId, Transform, Vec<[f32; 3]>); 2],
        source_world_position: Vec3,
        max_convex_radius: f32,
        mass_fractions: [f32; 2],
    ) -> bool {
        if !self.capabilities().convex_hull_collision {
            return false;
        }
        let Some(mut source_desc) = self.entity_body_descs.get(&source).cloned() else {
            return false;
        };
        // Use the backend's effective motion type; triangle-mesh bodies are forced static.
        source_desc.motion = self.motion_type(source).unwrap_or(source_desc.motion);
        let source_motion = source_desc.motion;
        if fragments.iter().any(|(_, _, points)| {
            points.len() < 4 || points.iter().flatten().any(|value| !value.is_finite())
        }) || !source_world_position.is_finite() || !max_convex_radius.is_finite()
            || mass_fractions.iter().any(|fraction| !fraction.is_finite() || *fraction < 0.0)
            || mass_fractions.iter().sum::<f32>() <= 1.0e-8
        {
            return false;
        }
        if fragments.iter().any(|(entity, _, _)| {
            *entity == source || self.has_body(*entity)
        }) {
            return false;
        }

        let physics_scale = self.physics_scale(source).unwrap_or(Vec3::ONE);
        #[cfg(feature = "jolt-cpp")]
        let source_velocities = {
            let Some(&body_id) = self.entity_to_body.get(&source) else { return false; };
            let mut linear = [0.0_f32; 3];
            let mut angular = [0.0_f32; 3];
            if source_motion == MotionType::Dynamic {
                unsafe {
                    crate::ffi::voodoo_jolt_get_body_velocities(
                        self.jolt_ptr, body_id, linear.as_mut_ptr(), angular.as_mut_ptr(),
                    );
                }
            }
            (Vec3::from_array(linear), Vec3::from_array(angular))
        };
        #[cfg(not(feature = "jolt-cpp"))]
        let source_velocities = {
            let Some(&body_id) = self.entity_to_body.get(&source) else { return false; };
            let linear = self.fallback_bodies.get(body_id.saturating_sub(1) as usize)
                .map(|body| body.vel).unwrap_or(Vec3::ZERO);
            (linear, Vec3::ZERO)
        };

        let mut created = Vec::with_capacity(2);
        for (index, (entity, transform, points)) in fragments.into_iter().enumerate() {
            let mut desc = source_desc.clone();
            if source_motion == MotionType::Dynamic {
                let fraction_total = mass_fractions[0] + mass_fractions[1];
                desc.mass = (source_desc.mass * mass_fractions[index] / fraction_total).max(0.001);
            }
            desc.shape = BodyShape::ConvexHull {
                points,
                max_convex_radius: max_convex_radius.max(0.0),
            };
            let body_id = self.add_body_with_scale(entity, transform, desc, physics_scale);
            if body_id == 0 {
                for created_entity in created {
                    self.remove_entity(created_entity);
                }
                self.remove_entity(entity);
                return false;
            }

            if source_desc.motion == MotionType::Dynamic {
                let offset = transform.translation - source_world_position;
                let linear = source_velocities.0 + source_velocities.1.cross(offset);
                #[cfg(feature = "jolt-cpp")]
                unsafe {
                    crate::ffi::voodoo_jolt_set_body_velocities(
                        self.jolt_ptr, body_id, linear.to_array().as_ptr(),
                        source_velocities.1.to_array().as_ptr(),
                    );
                }
                #[cfg(not(feature = "jolt-cpp"))]
                if let Some(body) = self.fallback_bodies.get_mut(body_id.saturating_sub(1) as usize) {
                    body.vel = linear;
                }
            }
            created.push(entity);
        }

        // Commit only after both convex bodies exist and have inherited motion.
        self.remove_entity(source);
        true
    }

    /// Apply one shared force field to every dynamic body using world-space centers.
    /// The same settings/evaluation are also available to KinematicCustom movers.
    pub fn apply_force_field(
        &mut self,
        field: ForceFieldSettings,
        origin: Vec3,
        transforms: &TransformPool,
    ) -> usize {
        let entities: Vec<EntityId> = self.entity_to_body.keys().copied()
            .filter(|entity| self.entity_motions.get(entity) == Some(&MotionType::Dynamic))
            .collect();
        let mut affected = 0;
        for entity in entities {
            let Some(world) = transforms.world(entity) else { continue; };
            let impulse = field.impulse_at(origin, world.w_axis.truncate());
            if impulse.length_squared() <= 1.0e-12 {
                continue;
            }
            self.apply_impulse(entity, impulse);
            affected += 1;
        }
        affected
    }

    pub fn remove_entity(&mut self, entity: EntityId) {
        if let Some(body_id) = self.entity_to_body.remove(&entity) {
            self.body_to_entity.remove(&body_id);
            self.entity_motions.remove(&entity);
            self.entity_body_descs.remove(&entity);
            self.entity_physics_scales.remove(&entity);
            self.entity_applied_scales.remove(&entity);
            #[cfg(feature = "jolt-cpp")]
            unsafe { crate::ffi::voodoo_jolt_remove_body(self.jolt_ptr, body_id); }
            #[cfg(not(feature = "jolt-cpp"))]
            {
                self.fallback_bodies.retain(|body| body.entity != entity);
                self.body_to_entity.clear();
                self.entity_to_body.clear();
                for (index, body) in self.fallback_bodies.iter().enumerate() {
                    let id = index as u32 + 1;
                    self.body_to_entity.insert(id, body.entity);
                    self.entity_to_body.insert(body.entity, id);
                }
                self.fallback_terrain_tris.retain(|tri| tri.entity != entity);
                rebuild_terrain_grid(&self.fallback_terrain_tris, &mut self.fallback_terrain_grid);
            }
        }
    }

    pub fn has_body(&self, entity: EntityId) -> bool {
        self.entity_to_body.contains_key(&entity)
    }

    pub fn motion_type(&self, entity: EntityId) -> Option<MotionType> {
        self.entity_motions.get(&entity).copied()
    }

    /// Original collider description used to rebuild a body after entity scale changes.
    pub fn body_desc(&self, entity: EntityId) -> Option<&BodyDesc> {
        self.entity_body_descs.get(&entity)
    }

    /// Caller-controlled collider scale multiplier, separate from entity/world scale.
    pub fn physics_scale(&self, entity: EntityId) -> Option<Vec3> {
        self.entity_physics_scales.get(&entity).copied()
    }

    /// Last entity scale applied to the registered collider.
    pub fn applied_scale(&self, entity: EntityId) -> Option<Vec3> {
        self.entity_applied_scales.get(&entity).copied()
    }

    /// Switches an existing real-physics body between `Static`, `Kinematic`, and `Dynamic` (RigidBody).
    pub fn set_motion_type(&mut self, entity: EntityId, motion: MotionType) {
        let Some(&bid) = self.entity_to_body.get(&entity) else {
            return;
        };
        self.entity_motions.insert(entity, motion);
        if let Some(desc) = self.entity_body_descs.get_mut(&entity) {
            desc.motion = motion;
        }
        #[cfg(feature = "jolt-cpp")]
        unsafe {
            crate::ffi::voodoo_jolt_set_motion_type(self.jolt_ptr, bid, motion as u8);
        }
        #[cfg(not(feature = "jolt-cpp"))]
        if let Some(body) = self.fallback_bodies.get_mut((bid - 1) as usize) {
            body.motion = motion;
            if motion != MotionType::Dynamic {
                body.vel = Vec3::ZERO;
            }
        }
    }

    /// Switches a real-physics RigidBody to `MotionType::Kinematic` (driven by Transform/MoveKinematic, pushes Dynamic bodies).
    pub fn switch_to_kinematic(&mut self, entity: EntityId) {
        self.set_motion_type(entity, MotionType::Kinematic);
    }

    #[allow(non_snake_case)]
    pub fn switchToKinematic(&mut self, entity: EntityId) {
        self.switch_to_kinematic(entity);
    }

    /// Switches a real-physics Kinematic/Static body to `MotionType::Dynamic` (full RigidBody under gravity & impulses).
    pub fn switch_to_rigidbody(&mut self, entity: EntityId) {
        self.set_motion_type(entity, MotionType::Dynamic);
    }

    #[allow(non_snake_case)]
    pub fn switchToRigidbody(&mut self, entity: EntityId) {
        self.switch_to_rigidbody(entity);
    }

    /// Switches a real-physics body to `MotionType::Static`.
    pub fn switch_to_static(&mut self, entity: EntityId) {
        self.set_motion_type(entity, MotionType::Static);
    }

    #[allow(non_snake_case)]
    pub fn switchToStatic(&mut self, entity: EntityId) {
        self.switch_to_static(entity);
    }

    /// Teleports a Static, Kinematic, or Dynamic body in world space and clears stale velocity.
    pub fn teleport_body(&mut self, entity: EntityId, pos: Vec3, rot: Quat) {
        let Some(&bid) = self.entity_to_body.get(&entity) else {
            return;
        };
        let q = rot.normalize();
        #[cfg(feature = "jolt-cpp")]
        unsafe {
            crate::ffi::voodoo_jolt_set_position_and_rotation(
                self.jolt_ptr, bid, pos.x, pos.y, pos.z, q.x, q.y, q.z, q.w,
            );
        }
        #[cfg(not(feature = "jolt-cpp"))]
        if let Some(body) = self.fallback_bodies.get_mut((bid - 1) as usize) {
            body.pos = pos;
            body.rot = q;
            body.vel = Vec3::ZERO;
        }
    }

    /// Synchronizes an ECS transform with its physics body, rebuilding collider geometry
    /// only when scale changes. The original BodyDesc is retained so scaling is never cumulative.
    pub fn sync_body_transform(&mut self, entity: EntityId, transform: Transform) {
        if !self.has_body(entity) { return; }
        let Some(desc) = self.entity_body_descs.get(&entity).cloned() else {
            self.teleport_body(entity, transform.translation, transform.rotation);
            return;
        };
        if self.entity_applied_scales.get(&entity).copied() == Some(transform.scale) {
            self.teleport_body(entity, transform.translation, transform.rotation);
            return;
        }
        let physics_scale = self.entity_physics_scales.get(&entity).copied().unwrap_or(Vec3::ONE);
        let old_body_id = self.entity_to_body.get(&entity).copied().unwrap_or(0);
        #[cfg(feature = "jolt-cpp")]
        let (linear_velocity, angular_velocity) = {
            let mut linear = [0.0_f32; 3];
            let mut angular = [0.0_f32; 3];
            if old_body_id != 0 {
                unsafe { crate::ffi::voodoo_jolt_get_body_velocities(self.jolt_ptr, old_body_id, linear.as_mut_ptr(), angular.as_mut_ptr()); }
            }
            (linear, angular)
        };
        #[cfg(not(feature = "jolt-cpp"))]
        let fallback_velocity = self.fallback_bodies.get(old_body_id.saturating_sub(1) as usize)
            .map(|body| body.vel).unwrap_or(Vec3::ZERO);

        self.remove_entity(entity);
        let new_body_id = self.add_body_with_scale(entity, transform, desc.clone(), physics_scale);
        if desc.motion == MotionType::Dynamic {
            #[cfg(feature = "jolt-cpp")]
            if new_body_id != 0 {
                unsafe { crate::ffi::voodoo_jolt_set_body_velocities(self.jolt_ptr, new_body_id, linear_velocity.as_ptr(), angular_velocity.as_ptr()); }
            }
            #[cfg(not(feature = "jolt-cpp"))]
            if let Some(body) = self.fallback_bodies.get_mut(new_body_id.saturating_sub(1) as usize) {
                body.vel = fallback_velocity;
            }
        }
    }

    /// Backwards-compatible alias for script-authored transform teleports.
    pub fn set_body_transform(&mut self, entity: EntityId, pos: Vec3, rot: Quat) {
        self.teleport_body(entity, pos, rot);
    }

    /// Moves a `Kinematic` physics body toward `(pos, rot)` over `dt` seconds so Jolt computes sweep velocity against dynamic bodies.
    pub fn move_kinematic(&mut self, entity: EntityId, pos: Vec3, rot: Quat, dt: f32) {
        let Some(&bid) = self.entity_to_body.get(&entity) else {
            return;
        };
        let q = rot.normalize();
        #[cfg(feature = "jolt-cpp")]
        unsafe {
            crate::ffi::voodoo_jolt_move_kinematic(
                self.jolt_ptr,
                bid,
                pos.x,
                pos.y,
                pos.z,
                q.x,
                q.y,
                q.z,
                q.w,
                dt.max(1e-4),
            );
        }
        #[cfg(not(feature = "jolt-cpp"))]
        if let Some(body) = self.fallback_bodies.get_mut((bid - 1) as usize) {
            let safe_dt = dt.max(1e-4);
            body.vel = (pos - body.pos) / safe_dt;
            body.pos = pos;
            body.rot = q;
        }
    }

    pub fn apply_impulse(&mut self, entity: EntityId, impulse: Vec3) {
        let Some(&bid) = self.entity_to_body.get(&entity) else {
            return;
        };
        #[cfg(feature = "jolt-cpp")]
        unsafe {
            crate::ffi::voodoo_jolt_apply_impulse(
                self.jolt_ptr,
                bid,
                impulse.x,
                impulse.y,
                impulse.z,
            );
        }
        #[cfg(not(feature = "jolt-cpp"))]
        if let Some(body) = self.fallback_bodies.get_mut((bid - 1) as usize) {
            if body.motion == MotionType::Dynamic {
                body.vel += impulse / body.mass;
            }
        }
    }

    pub fn step_and_sync(&mut self, dt: f32, transforms: &mut TransformPool) -> Vec<CollisionEvent> {
        let mut collisions = Vec::new();
        self.step_and_sync_into(dt, transforms, &mut collisions);
        collisions
    }

    /// Advances physics and writes collision events into caller-owned reusable storage.
    pub fn step_and_sync_into(
        &mut self,
        dt: f32,
        transforms: &mut TransformPool,
        collisions: &mut Vec<CollisionEvent>,
    ) {
        collisions.clear();
        const FIXED_DT: f32 = 1.0 / 60.0;
        const MAX_SUBSTEPS: usize = 4;

        self.accum_dt = (self.accum_dt + dt.clamp(0.0, 0.1)).min(FIXED_DT * MAX_SUBSTEPS as f32);
        let mut substeps = 0usize;
        while self.accum_dt + 1e-6 >= FIXED_DT && substeps < MAX_SUBSTEPS {
            self.accum_dt -= FIXED_DT;
            substeps += 1;
        }
        if substeps == 0 {
            return;
        }

        // Kinematic targets are world-space, matching the physics body's coordinate system.
        transforms.propagate();
        // Push Kinematic body transforms from ECS/VisualScript into PhysicsWorld before stepping.
        self.kinematic_targets_scratch.clear();
        for (&eid, &motion) in &self.entity_motions {
            if motion != MotionType::Kinematic {
                continue;
            }
            let Some(&bid) = self.entity_to_body.get(&eid) else {
                continue;
            };
            let Some(world) = transforms.world(eid) else {
                continue;
            };
            let (_, rotation, position) = world.to_scale_rotation_translation();
            self.kinematic_targets_scratch
                .push((bid, position, rotation.normalize()));
        }

        #[cfg(feature = "jolt-cpp")]
        {
            for &(bid, pos, rot) in &self.kinematic_targets_scratch {
                unsafe {
                    crate::ffi::voodoo_jolt_move_kinematic(
                        self.jolt_ptr,
                        bid,
                        pos.x,
                        pos.y,
                        pos.z,
                        rot.x,
                        rot.y,
                        rot.z,
                        rot.w,
                        FIXED_DT * substeps as f32,
                    );
                }
            }
            for _ in 0..substeps {
                unsafe { crate::ffi::voodoo_jolt_step(self.jolt_ptr, FIXED_DT) };
            }
            let body_len = self.body_to_entity.len();
            if self.jolt_transform_scratch.len() < body_len {
                self.jolt_transform_scratch
                    .resize(body_len, crate::ffi::VoodooJoltBodyTransform::default());
            }
            let count = if body_len > 0 {
                unsafe {
                    crate::ffi::voodoo_jolt_read_transforms(
                        self.jolt_ptr,
                        self.jolt_transform_scratch.as_mut_ptr(),
                        body_len as u32,
                    )
                }
            } else {
                0
            };
            for bt in &self.jolt_transform_scratch[..count as usize] {
                if let Some(&eid) = self.body_to_entity.get(&bt.body_id) {
                    if self.entity_motions.get(&eid).copied() != Some(MotionType::Dynamic) {
                        continue;
                    }
                    if let Some(mut tr) = transforms.local(eid) {
                        tr.translation = Vec3::from_array(bt.pos);
                        tr.rotation = Quat::from_array(bt.rot);
                        transforms.set_local(eid, tr);
                    }
                }
            }
            let mut ev_buf = [crate::ffi::VoodooJoltCollisionEvent::default(); 64];
            let ev_count = unsafe {
                crate::ffi::voodoo_jolt_poll_collisions(self.jolt_ptr, ev_buf.as_mut_ptr(), 64)
            };
            for event in &ev_buf[..ev_count as usize] {
                let (Some(&entity_a), Some(&entity_b)) = (
                    self.body_to_entity.get(&event.body_a),
                    self.body_to_entity.get(&event.body_b),
                ) else {
                    continue;
                };
                collisions.push(CollisionEvent {
                    entity_a,
                    entity_b,
                    impulse: event.impulse,
                });
            }
            return;
        }

        #[cfg(not(feature = "jolt-cpp"))]
        {
            for &(bid, pos, rot) in &self.kinematic_targets_scratch {
                if let Some(body) = self.fallback_bodies.get_mut((bid - 1) as usize) {
                    body.pos = pos;
                    body.rot = rot;
                    body.vel = Vec3::ZERO;
                }
            }
            self.collisions.clear();
            let terrain_grid = &self.fallback_terrain_grid;
            let terrain_tris = &self.fallback_terrain_tris;
            let terrain_y = |x: f32, z: f32| -> f32 {
                let mut best_y = 0.0_f32;
                let cell = ((x / TERRAIN_CELL_SIZE).floor() as i32, (z / TERRAIN_CELL_SIZE).floor() as i32);
                if let Some(indices) = terrain_grid.get(&cell) {
                for &index in indices {
                    let tri = &terrain_tris[index];
                    if let Some(h) = sample_tri_xz_height(tri.a, tri.b, tri.c, x, z) {
                        if h > best_y {
                            best_y = h;
                        }
                    }
                }
                }
                best_y
            };

            for _ in 0..substeps {
                for body in &mut self.fallback_bodies {
                    if body.motion != MotionType::Dynamic {
                        continue;
                    }
                    body.vel += self.gravity * FIXED_DT;
                    body.pos += body.vel * FIXED_DT;

                    let support_y = terrain_y(body.pos.x, body.pos.z);
                    let half_h = match &body.shape {
                        BodyShape::Sphere { radius } => *radius,
                        BodyShape::Box { half_extents } => half_extents.y,
                        BodyShape::ConvexHull { points, .. } => points
                            .iter()
                            .map(|p| p[1].abs())
                            .fold(0.5_f32, f32::max),
                        BodyShape::TriangleMesh { .. } => 0.5,
                        BodyShape::Plane { .. } => 0.0,
                    };
                    let min_y = support_y + half_h;
                    if body.pos.y < min_y {
                        body.pos.y = min_y;
                        if body.vel.y < -0.2 {
                            body.vel.y = -body.vel.y * body.restitution.clamp(0.0, 0.9);
                            body.vel.x *= 0.96;
                            body.vel.z *= 0.96;
                        } else {
                            body.vel.y = 0.0;
                        }
                    }
                }
            }
            for body in &self.fallback_bodies {
                if body.motion != MotionType::Dynamic {
                    continue;
                }
                if let Some(mut tr) = transforms.local(body.entity) {
                    tr.translation = body.pos;
                    tr.rotation = body.rot;
                    transforms.set_local(body.entity, tr);
                }
            }
            collisions.extend_from_slice(&self.collisions);
        }
    }
}

#[cfg(not(feature = "jolt-cpp"))]
fn rebuild_terrain_grid(tris: &[FallbackTerrainTri], grid: &mut HashMap<(i32, i32), Vec<usize>>) {
    grid.clear();
    for (index, tri) in tris.iter().enumerate() {
        let min_x = (tri.a.x.min(tri.b.x).min(tri.c.x) / TERRAIN_CELL_SIZE).floor() as i32;
        let max_x = (tri.a.x.max(tri.b.x).max(tri.c.x) / TERRAIN_CELL_SIZE).floor() as i32;
        let min_z = (tri.a.z.min(tri.b.z).min(tri.c.z) / TERRAIN_CELL_SIZE).floor() as i32;
        let max_z = (tri.a.z.max(tri.b.z).max(tri.c.z) / TERRAIN_CELL_SIZE).floor() as i32;
        for x in min_x..=max_x { for z in min_z..=max_z { grid.entry((x,z)).or_default().push(index); } }
    }
}

#[cfg(not(feature = "jolt-cpp"))]
fn sample_tri_xz_height(a: Vec3, b: Vec3, c: Vec3, x: f32, z: f32) -> Option<f32> {
    let v0x = c.x - a.x;
    let v0z = c.z - a.z;
    let v1x = b.x - a.x;
    let v1z = b.z - a.z;
    let v2x = x - a.x;
    let v2z = z - a.z;
    let dot00 = v0x * v0x + v0z * v0z;
    let dot01 = v0x * v1x + v0z * v1z;
    let dot02 = v0x * v2x + v0z * v2z;
    let dot11 = v1x * v1x + v1z * v1z;
    let dot12 = v1x * v2x + v1z * v2z;
    let denom = dot00 * dot11 - dot01 * dot01;
    if denom.abs() < 1e-6 {
        return None;
    }
    let inv = 1.0 / denom;
    let u = (dot11 * dot02 - dot01 * dot12) * inv;
    let v = (dot00 * dot12 - dot01 * dot02) * inv;
    if u >= -0.02 && v >= -0.02 && u + v <= 1.02 {
        let w = 1.0 - u - v;
        Some(w * a.y + v * b.y + u * c.y)
    } else {
        None
    }
}


#[cfg(test)]
mod scale_tests {
    use super::{scaled_body_shape, BodyShape};
    use glam::{Vec2, Vec3};

    #[test]
    fn scales_each_collider_geometry_once() {
        let scale = Vec3::new(2.0, 3.0, 4.0);
        assert!(matches!(scaled_body_shape(&BodyShape::Box { half_extents: Vec3::ONE }, scale), BodyShape::Box { half_extents } if half_extents == scale));
        assert!(matches!(scaled_body_shape(&BodyShape::Sphere { radius: 2.0 }, scale), BodyShape::Sphere { radius } if radius == 8.0));
        assert!(matches!(scaled_body_shape(&BodyShape::Plane { half_extents: Vec2::ONE }, scale), BodyShape::Plane { half_extents } if half_extents == Vec2::new(2.0, 4.0)));
        assert!(matches!(scaled_body_shape(&BodyShape::ConvexHull { points: vec![[1.0, 1.0, 1.0]], max_convex_radius: 0.1 }, scale), BodyShape::ConvexHull { points, max_convex_radius } if points[0] == [2.0, 3.0, 4.0] && max_convex_radius == 0.4));
        assert!(matches!(scaled_body_shape(&BodyShape::TriangleMesh { vertices: vec![[1.0, 1.0, 1.0]], indices: vec![0, 0, 0] }, scale), BodyShape::TriangleMesh { vertices, .. } if vertices[0] == [2.0, 3.0, 4.0]));
    }

    #[test]
    fn physics_multiplier_is_composable_and_sign_safe() {
        let scaled = scaled_body_shape(&BodyShape::Box { half_extents: Vec3::ONE }, Vec3::new(-2.0, 3.0, 4.0) * Vec3::splat(0.5));
        assert!(matches!(scaled, BodyShape::Box { half_extents } if half_extents == Vec3::new(1.0, 1.5, 2.0)));
    }
}

#[cfg(feature = "jolt-cpp")]
impl Drop for PhysicsWorld {
    fn drop(&mut self) {
        unsafe { crate::ffi::voodoo_jolt_destroy(self.jolt_ptr) };
    }
}

#[cfg(test)]
mod force_field_integration_tests {
    use super::*;
    use crate::force_field::{ForceFieldFalloff, ForceFieldKind, ForceFieldSettings};

    #[test]
    fn shared_force_field_impulses_dynamic_bodies_in_world_space() {
        let mut scene = voodoo_core::Scene::new();
        let entity = scene.spawn_entity(
            "force-field-target",
            Transform::from_position(Vec3::X),
            None,
        );
        scene.transforms.propagate();

        let mut physics = PhysicsWorld::new(Vec3::ZERO);
        physics.add_body(entity, Transform::from_position(Vec3::X), BodyDesc {
            shape: BodyShape::Sphere { radius: 0.25 },
            motion: MotionType::Dynamic,
            mass: 1.0,
            restitution: 0.0,
        });
        let affected = physics.apply_force_field(ForceFieldSettings {
            kind: ForceFieldKind::Radial,
            radius: 5.0,
            strength: 10.0,
            upward_bias: 0.0,
            falloff: ForceFieldFalloff::Constant,
            direction: Vec3::Y,
        }, Vec3::ZERO, &scene.transforms);

        assert_eq!(affected, 1);
        physics.step_and_sync(1.0 / 60.0, &mut scene.transforms);
        scene.transforms.propagate();
        let position = scene.transforms.world(entity).unwrap().w_axis.truncate();
        assert!(position.x > 1.0, "radial force field should push the body outward");
    }
}

    #[test]
    fn unsupported_backend_keeps_source_body_when_convex_replacement_is_requested() {
        let mut physics = PhysicsWorld::new(Vec3::ZERO);
        let mut scene = voodoo_core::Scene::new();
        let source = scene.spawn_entity("source", Transform::from_position(Vec3::ZERO), None);
        let fragment_a = scene.spawn_entity("fragment-a", Transform::from_position(Vec3::ZERO), None);
        let fragment_b = scene.spawn_entity("fragment-b", Transform::from_position(Vec3::ZERO), None);
        let transform = Transform::from_position(Vec3::ZERO);
        physics.add_body(source, transform, BodyDesc {
            shape: BodyShape::Box { half_extents: Vec3::ONE },
            motion: MotionType::Static,
            mass: 1.0,
            restitution: 0.0,
        });
        if !physics.capabilities().convex_hull_collision {
            let points = vec![
                [-1.0, -1.0, -1.0],
                [1.0, -1.0, -1.0],
                [0.0, 1.0, -1.0],
                [0.0, 0.0, 1.0],
            ];
            let result = physics.replace_body_with_convex_fragments(
                source,
                [
                    (fragment_a, transform, points.clone()),
                    (fragment_b, transform, points),
                ],
                Vec3::ZERO,
                0.02,
                [0.5, 0.5],
            );
            assert!(!result);
            assert!(physics.has_body(source), "failed replacement must retain source body");
        }
    }
