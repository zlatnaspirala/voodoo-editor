//! Cheap world-space debris motion for runtime fracture fragments.
//!
//! This adapter deliberately uses only Voodoo's lightweight AABB mover solver.
//! It is suitable for arcade debris on Web and native targets, not rigid-body
//! simulation: chunks do not exchange impulses or physically rotate on contact.

use std::collections::HashMap;

use glam::{Quat, Vec3};
use voodoo_core::{EntityId, KinematicId, Scene};
use crate::fracture::FractureFragments;

#[derive(Debug, Clone, Copy)]
pub struct FractureDebrisSettings {
    pub gravity_scale: f32,
    pub initial_velocity: Vec3,
    /// Zero disables automatic expiry.
    pub lifetime_seconds: f32,
    /// Linear speed below which grounded debris is put to sleep.
    pub sleep_speed: f32,
    /// Optional visual-only local angular velocity in radians per second.
    pub visual_angular_velocity: Vec3,
}

impl Default for FractureDebrisSettings {
    fn default() -> Self {
        Self {
            gravity_scale: 1.0,
            initial_velocity: Vec3::ZERO,
            lifetime_seconds: 0.0,
            sleep_speed: 0.08,
            visual_angular_velocity: Vec3::ZERO,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DebrisBody {
    collider: KinematicId,
    velocity: Vec3,
    gravity_scale: f32,
    age: f32,
    lifetime_seconds: f32,
    sleep_speed: f32,
    visual_angular_velocity: Vec3,
    sleeping: bool,
    /// Dormant fragments keep their collider but do not fall until an effect activates them.
    active: bool,
}

/// Owns the cheap movement state for independent fracture chunks.
#[derive(Default)]
pub struct FractureDebrisSystem {
    bodies: HashMap<EntityId, DebrisBody>,
    // Reused each tick so iterating keys does not allocate in steady state.
    scratch: Vec<EntityId>,
}

impl FractureDebrisSystem {
    /// Register an already-renderable fragment as an independent AABB mover.
    /// Its render bounding sphere supplies a conservative collider; the sphere
    /// is expanded to a cube so rotated fragments remain safely enclosed.
    pub fn attach(
        &mut self,
        scene: &mut Scene,
        entity: EntityId,
        settings: FractureDebrisSettings,
    ) -> bool {
        self.attach_with_state(scene, entity, settings, true)
    }

    /// Register a fragment without simulating it until an explosion or other force activates it.
    pub fn attach_dormant(
        &mut self,
        scene: &mut Scene,
        entity: EntityId,
        settings: FractureDebrisSettings,
    ) -> bool {
        self.attach_with_state(scene, entity, settings, false)
    }

    fn attach_with_state(
        &mut self,
        scene: &mut Scene,
        entity: EntityId,
        settings: FractureDebrisSettings,
        active: bool,
    ) -> bool {
        if self.bodies.contains_key(&entity) || !scene.entities.contains_key(entity) {
            return false;
        }
        scene.transforms.propagate();
        let Some(instance) = scene.instances.iter().find(|i| i.entity == entity) else {
            return false;
        };
        let bounds = instance.local_bounds;
        let Some(world) = scene.transforms.world(entity) else {
            return false;
        };
        let center = world.transform_point3(bounds.center);
        // Bound the largest singular value without inflating identity transforms.
        // sqrt(||M||_1 * ||M||_inf) remains conservative under nested shear.
        let x = world.x_axis.truncate();
        let y = world.y_axis.truncate();
        let z = world.z_axis.truncate();
        let norm_one = x.abs().element_sum().max(y.abs().element_sum()).max(z.abs().element_sum());
        let norm_inf = (x.x.abs() + y.x.abs() + z.x.abs())
            .max(x.y.abs() + y.y.abs() + z.y.abs())
            .max(x.z.abs() + y.z.abs() + z.z.abs());
        let scale = (norm_one * norm_inf).sqrt();
        let half = Vec3::splat((bounds.radius * scale).max(0.01));
        let collider = scene.kinematic.register_mover(
            format!("fracture_debris_{entity:?}"),
            center,
            half,
            Some(entity),
        );
        // Debris should collide and slide, not inherit the player controller's
        // automatic stair/curb step-up behavior.
        if let Some(collider_data) = scene.kinematic.get_mut(collider) {
            collider_data.step_height = 0.0;
        }
        self.bodies.insert(entity, DebrisBody {
            collider,
            velocity: settings.initial_velocity,
            gravity_scale: settings.gravity_scale.max(0.0),
            age: 0.0,
            lifetime_seconds: settings.lifetime_seconds.max(0.0),
            sleep_speed: settings.sleep_speed.max(0.0),
            visual_angular_velocity: settings.visual_angular_velocity,
            sleeping: false,
            active,
        });
        true
    }

    /// Register both pieces produced by one plane-slice event. If either
    /// registration fails, any registration made by this call is rolled back.
    pub fn attach_pair(
        &mut self,
        scene: &mut Scene,
        fragments: FractureFragments,
        settings: FractureDebrisSettings,
    ) -> bool {
        if self.contains(fragments.positive) || self.contains(fragments.negative) {
            return false;
        }
        if !self.attach(scene, fragments.positive, settings) {
            return false;
        }
        if !self.attach(scene, fragments.negative, settings) {
            self.detach(scene, fragments.positive);
            return false;
        }
        true
    }

    /// Register both sliced pieces as dormant debris. Registration is atomic: if
    /// either fragment cannot be attached, the other one's collider is removed.
    pub fn attach_pair_dormant(
        &mut self,
        scene: &mut Scene,
        fragments: FractureFragments,
        settings: FractureDebrisSettings,
    ) -> bool {
        if self.contains(fragments.positive) || self.contains(fragments.negative) {
            return false;
        }
        if !self.attach_dormant(scene, fragments.positive, settings) {
            return false;
        }
        if !self.attach_dormant(scene, fragments.negative, settings) {
            self.detach(scene, fragments.positive);
            return false;
        }
        true
    }

    /// Apply a spherical volumetric impulse to dormant fragments in range.
    /// The quadratic falloff avoids a hard force discontinuity at the radius edge.
    pub fn apply_explosion(
        &mut self,
        scene: &mut Scene,
        origin: Vec3,
        radius: f32,
        strength: f32,
        upward_bias: f32,
    ) -> usize {
        if !origin.is_finite() || !radius.is_finite() || radius <= 0.0
            || !strength.is_finite() || strength <= 0.0 || !upward_bias.is_finite()
        {
            return 0;
        }

        scene.transforms.propagate();
        let radius_sq = radius * radius;
        let mut affected = 0;
        for (&entity, body) in self.bodies.iter_mut() {
            if body.active || !scene.entities.contains_key(entity) {
                continue;
            }
            let Some(instance) = scene.instances.iter().find(|instance| instance.entity == entity) else {
                continue;
            };
            let Some(world) = scene.transforms.world(entity) else {
                continue;
            };
            let center = world.transform_point3(instance.local_bounds.center);
            let offset = center - origin;
            let distance_sq = offset.length_squared();
            if !distance_sq.is_finite() || distance_sq > radius_sq {
                continue;
            }

            let distance = distance_sq.sqrt();
            let radial = if distance > 1.0e-5 { offset / distance } else { Vec3::Y };
            let direction = (radial + Vec3::Y * upward_bias.max(0.0)).normalize_or_zero();
            let falloff = (1.0 - distance / radius).clamp(0.0, 1.0).powi(2);
            body.velocity += direction * (strength * falloff);
            body.active = true;
            body.sleeping = false;
            body.age = 0.0;
            affected += 1;
        }
        affected
    }

    /// Remove every debris collider and forget all transient fragment motion.
    pub fn clear(&mut self, scene: &mut Scene) {
        for (_, body) in self.bodies.drain() {
            scene.kinematic.remove(body.collider);
        }
        self.scratch.clear();
    }

    /// Stop simulating a fragment and remove its collider.
    pub fn detach(&mut self, scene: &mut Scene, entity: EntityId) -> bool {
        let Some(body) = self.bodies.remove(&entity) else { return false; };
        scene.kinematic.remove(body.collider);
        true
    }

    pub fn contains(&self, entity: EntityId) -> bool {
        self.bodies.contains_key(&entity)
    }

    pub fn len(&self) -> usize { self.bodies.len() }

    /// Advance debris in world space, then convert resolved displacement back
    /// through the parent matrix before writing the fragment's local transform.
    pub fn step(&mut self, scene: &mut Scene, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 { return; }
        let dt = dt.min(0.1);
        const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);

        self.scratch.clear();
        self.scratch.extend(self.bodies.keys().copied());
        for index in 0..self.scratch.len() {
            let entity = self.scratch[index];
            if !scene.entities.contains_key(entity) {
                if let Some(body) = self.bodies.remove(&entity) {
                    scene.kinematic.remove(body.collider);
                }
                continue;
            }
            let Some(mut body) = self.bodies.get(&entity).copied() else { continue; };
            // Sliced pieces stay exactly where they were created until a force field
            // activates them; dormant time does not consume their configured lifetime.
            if !body.active {
                continue;
            }
            if body.lifetime_seconds > 0.0 && body.age >= body.lifetime_seconds {
                scene.kinematic.remove(body.collider);
                self.bodies.remove(&entity);
                scene.despawn_entity(entity);
                continue;
            }
            body.age += dt;
            if body.sleeping {
                self.bodies.insert(entity, body);
                continue;
            }

            body.velocity += GRAVITY * body.gravity_scale * dt;
            let displacement = body.velocity * dt;
            let result = scene.kinematic.move_and_slide_fast(body.collider, displacement);
            if result.grounded && body.velocity.y < 0.0 {
                body.velocity.y = 0.0;
                if body.velocity.length() <= body.sleep_speed {
                    body.velocity = Vec3::ZERO;
                    body.sleeping = true;
                }
            }
            if result.hit_wall {
                let normal = result.hit_normal;
                if normal.x != 0.0 { body.velocity.x = 0.0; }
                if normal.z != 0.0 { body.velocity.z = 0.0; }
            }

            if let Some(mut local) = scene.transforms.local(entity) {
                let parent_delta = if let Some(parent) = scene.transforms.parent(entity) {
                    scene.transforms.world(parent)
                        .map(|m| m.inverse().transform_vector3(result.actual_delta))
                        .unwrap_or(result.actual_delta)
                } else {
                    result.actual_delta
                };
                local.translation += parent_delta;
                if body.visual_angular_velocity.length_squared() > 1.0e-8 {
                    let angular = body.visual_angular_velocity;
                    let speed = angular.length();
                    local.rotation = (local.rotation
                        * Quat::from_axis_angle(angular / speed, speed * dt)).normalize();
                }
                scene.transforms.set_local(entity, local);
            }
            self.bodies.insert(entity, body);
        }
        scene.transforms.propagate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voodoo_core::{BoundingSphere, Transform};

    fn debris_scene(y: f32) -> (Scene, EntityId) {
        let mut scene = Scene::new();
        let entity = scene.spawn_entity("fragment", Transform::from_position(Vec3::new(0.0, y, 0.0)), None);
        scene.attach_mesh(entity, voodoo_core::MeshId(0), voodoo_core::MaterialId(0),
            BoundingSphere { center: Vec3::ZERO, radius: 0.5 });
        scene.transforms.propagate();
        (scene, entity)
    }


    #[test]
    fn dormant_debris_waits_until_explosion_activates_it() {
        let (mut scene, entity) = debris_scene(3.0);
        let mut debris = FractureDebrisSystem::default();
        assert!(debris.attach_dormant(&mut scene, entity, FractureDebrisSettings::default()));

        for _ in 0..30 { debris.step(&mut scene, 1.0 / 60.0); }
        let before = scene.transforms.world(entity).unwrap().w_axis.truncate();
        assert!((before.y - 3.0).abs() < 0.001, "dormant fragment must not fall");

        let affected = debris.apply_explosion(&mut scene, Vec3::ZERO, 5.0, 12.0, 0.25);
        assert_eq!(affected, 1);
        for _ in 0..6 { debris.step(&mut scene, 1.0 / 60.0); }
        let after = scene.transforms.world(entity).unwrap().w_axis.truncate();
        assert!(after.y > before.y, "upward-biased explosion should lift the fragment");
    }

    #[test]
    fn explosion_only_activates_fragments_inside_its_radius() {
        let (mut scene, inside) = debris_scene(1.0);
        let outside = scene.spawn_entity("outside", Transform::from_position(Vec3::new(8.0, 0.0, 0.0)), None);
        scene.attach_mesh(outside, voodoo_core::MeshId(0), voodoo_core::MaterialId(0),
            BoundingSphere { center: Vec3::ZERO, radius: 0.5 });
        scene.transforms.propagate();
        let mut debris = FractureDebrisSystem::default();
        assert!(debris.attach_dormant(&mut scene, inside, FractureDebrisSettings::default()));
        assert!(debris.attach_dormant(&mut scene, outside, FractureDebrisSettings::default()));
        assert_eq!(debris.apply_explosion(&mut scene, Vec3::ZERO, 3.0, 10.0, 0.0), 1);
    }

    #[test]
    fn debris_falls_and_stops_on_custom_floor() {
        let (mut scene, entity) = debris_scene(3.0);
        let mut debris = FractureDebrisSystem::default();
        assert!(debris.attach(&mut scene, entity, FractureDebrisSettings::default()));
        for _ in 0..120 { debris.step(&mut scene, 1.0 / 60.0); }
        let y = scene.transforms.world(entity).unwrap().w_axis.y;
        assert!((y - 0.5).abs() < 0.03, "fragment should rest on floor, y={y}");
        assert!(debris.contains(entity));
    }

    #[test]
    fn debris_entities_have_independent_velocity() {
        let (mut scene, a) = debris_scene(3.0);
        let b = scene.spawn_entity("second", Transform::from_position(Vec3::new(4.0, 3.0, 0.0)), None);
        scene.attach_mesh(b, voodoo_core::MeshId(0), voodoo_core::MaterialId(0),
            BoundingSphere { center: Vec3::ZERO, radius: 0.5 });
        scene.transforms.propagate();
        let mut debris = FractureDebrisSystem::default();
        assert!(debris.attach(&mut scene, a, FractureDebrisSettings::default()));
        assert!(debris.attach(&mut scene, b, FractureDebrisSettings {
            initial_velocity: Vec3::new(2.0, 0.0, 0.0), ..Default::default()
        }));
        for _ in 0..30 { debris.step(&mut scene, 1.0 / 60.0); }
        let ax = scene.transforms.world(a).unwrap().w_axis.x;
        let bx = scene.transforms.world(b).unwrap().w_axis.x;
        assert!(bx > ax + 0.5, "second fragment should retain its independent horizontal velocity");
    }
}
