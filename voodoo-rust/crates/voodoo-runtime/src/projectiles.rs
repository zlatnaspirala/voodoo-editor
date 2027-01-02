//! Shared projectile spawning and cleanup for editor and standalone runtimes.
//!
//! Launcher configuration belongs to scene entities; projectile instances are
//! independent world-space entities so detaching a launcher never despawns a shot.
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use glam::{Quat, Vec3};
use voodoo_core::{EntityId, LightData, LightKind, MaterialId, MeshId, Scene, Transform};
use voodoo_gltf::{PbrMaterialAsset, create_box, create_bullet, create_capsule, create_cone, create_icosphere};
use voodoo_physics::{BodyDesc, BodyShape, MotionType, PhysicsWorld};
use voodoo_render::VoodooRenderer;
use voodoo_rhi::RhiDevice;

use crate::project::{ProjectileGeometry, ProjectileKind, SavedEntity, SavedProjectileAsset, SavedProjectileLauncher};

#[derive(Debug, Clone, Copy)]
struct ProjectileInstance {
    remaining_sec: f32,
    light_entity: Option<EntityId>,
    has_body: bool,
}

/// Runtime-only state. None of this transient state is written into project JSON.
#[derive(Default)]
pub struct ProjectileRuntime {
    launchers: HashMap<EntityId, SavedProjectileLauncher>,
    assets: Vec<SavedProjectileAsset>,
    last_fire_sec: HashMap<EntityId, f32>,
    instances: HashMap<EntityId, ProjectileInstance>,
    /// GPU geometry/material are shared by every shot using the same reusable asset.
    render_cache: HashMap<u64, (u64, MeshId, MaterialId)>,
    /// New shots are handed to the optional WebAssembly physics worker after VM execution.
    pending_worker_registrations: Vec<EntityId>,
}

impl ProjectileRuntime {
    pub fn from_project(entities: &[SavedEntity], entity_ids: &[EntityId], mut assets: Vec<SavedProjectileAsset>) -> Self {
        let launchers = entities.iter().zip(entity_ids.iter().copied())
            .filter_map(|(saved, entity)| saved.projectile_launcher.clone().map(|launcher| (entity, launcher)))
            .collect();
        // Old project files can have launchers but no projectile asset collection.
        if assets.is_empty() {
            assets.push(SavedProjectileAsset::default());
        }
        Self { launchers, assets, ..Self::default() }
    }

    pub fn has_launcher(&self, entity: EntityId) -> bool {
        self.launchers.contains_key(&entity)
    }

    /// Attach a reusable projectile asset to an existing scene entity.
    /// Replacing a launcher preserves already-fired projectiles as independent entities.
    pub fn attach_launcher(&mut self, entity: EntityId, launcher: SavedProjectileLauncher) -> bool {
        if !self.assets.iter().any(|asset| asset.id == launcher.projectile_asset_id) {
            return false;
        }
        self.launchers.insert(entity, launcher);
        self.last_fire_sec.remove(&entity);
        true
    }

    /// Detach the launcher only; active shots and their physics bodies remain alive.
    pub fn detach_launcher(&mut self, entity: EntityId) -> bool {
        self.last_fire_sec.remove(&entity);
        self.launchers.remove(&entity).is_some()
    }

    /// Refresh editor-owned launcher settings without resetting active shots or cooldowns.
    pub fn sync_configuration(
        &mut self,
        launchers: &HashMap<EntityId, SavedProjectileLauncher>,
        assets: &[SavedProjectileAsset],
    ) {
        self.launchers.clone_from(launchers);
        // Asset collections can grow or shrink while the editor is running; unlike
        // clone_from_slice, Vec::clone_from accepts a different source length.
        self.assets = assets.to_vec();
        self.last_fire_sec.retain(|entity, _| self.launchers.contains_key(entity));
    }

    /// Fire from the launcher's animated world transform. Local muzzle offsets
    /// are transformed only after hierarchy propagation, which also handles GLB bones.
    pub fn fire(
        &mut self,
        launcher_entity: EntityId,
        scene: &mut Scene,
        physics: &mut PhysicsWorld,
        renderer: &mut VoodooRenderer,
        rhi: &mut dyn RhiDevice,
    ) -> bool {
        self.fire_with_direction(launcher_entity, scene, physics, renderer, rhi, None)
    }

    fn fire_with_direction(
        &mut self,
        launcher_entity: EntityId,
        scene: &mut Scene,
        physics: &mut PhysicsWorld,
        renderer: &mut VoodooRenderer,
        rhi: &mut dyn RhiDevice,
        direction_override: Option<Vec3>,
    ) -> bool {
        let Some(launcher) = self.launchers.get(&launcher_entity).cloned() else { return false; };
        let Some(asset) = self.assets.iter().find(|asset| asset.id == launcher.projectile_asset_id).cloned() else {
            log::warn!("[Projectile] Launcher on {:?} references missing projectile asset {}", launcher_entity, launcher.projectile_asset_id);
            return false;
        };
        let now = scene.time_sec;
        let interval = if launcher.fire_interval_sec.is_finite() { launcher.fire_interval_sec.max(0.01) } else { 0.25 };
        if self.last_fire_sec.get(&launcher_entity).is_some_and(|last| now - *last < interval) {
            return false;
        }
        scene.transforms.propagate();
        let Some(world) = scene.transforms.world(launcher_entity) else { return false; };
        let (_, world_rotation, _) = world.to_scale_rotation_translation();
        let muzzle = world.transform_point3(Vec3::from_array(launcher.muzzle_offset));
        // Ordinary scene-object launchers follow their animated +Z axis. The FPS
        // controller is the exception: its camera pitch/yaw defines the shot direction.
        let direction = direction_override
            .unwrap_or_else(|| world_rotation * Vec3::Z)
            .normalize_or_zero();
        let rotation = if direction_override.is_some() {
            Quat::from_rotation_arc(Vec3::Z, direction)
        } else {
            world_rotation.normalize()
        };
        if !muzzle.is_finite() || direction.length_squared() < 1.0e-6 { return false; }

        let radius = if asset.radius.is_finite() { asset.radius.clamp(0.01, 2.0) } else { 0.08 };
        let is_laser = asset.kind == ProjectileKind::Laser;
        let max_range = if asset.max_range.is_finite() { asset.max_range.clamp(0.1, 1000.0) } else { 60.0 };
        let beam_width = if asset.beam_width.is_finite() { asset.beam_width.clamp(0.001, 1.0) } else { 0.025 };
        let geometry = if is_laser {
            create_box(Vec3::splat(0.5))
        } else {
            match asset.geometry {
                ProjectileGeometry::Sphere => create_icosphere(1.0, 2),
                ProjectileGeometry::Capsule => create_capsule(0.55, 0.85, 12, 20),
                ProjectileGeometry::Box => create_box(Vec3::splat(0.5)),
                ProjectileGeometry::Cone => create_cone(0.85, 2.0, 24),
                ProjectileGeometry::Bullet => create_bullet(0.38, 2.0, 24),
                // Keep old project files using the removed Mesh option loadable.
                ProjectileGeometry::Mesh => create_icosphere(1.0, 2),
            }
        };
        // The asset ID is stable while its editable definition can change; include a
        // serialized signature so switching Physical/Laser or changing its appearance
        // never reuses a stale GPU material from an earlier version of the asset.
        let mut signature_hasher = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&asset).unwrap_or_default().hash(&mut signature_hasher);
        let asset_signature = signature_hasher.finish();
        let (mesh, material) = if let Some(&(signature, mesh, material)) = self.render_cache.get(&asset.id) {
            if signature == asset_signature {
                (mesh, material)
            } else {
                let mesh = renderer.geometry.push_geometry(&geometry);
                let tint = Vec3::from_array(asset.light_color).clamp(Vec3::ZERO, Vec3::ONE);
                let material_asset = PbrMaterialAsset {
                    name: format!("{}_projectile_material", asset.name),
                    base_color: asset.base_color,
                    metallic: asset.metallic.clamp(0.0, 1.0),
                    roughness: asset.roughness.clamp(0.02, 1.0),
                    emissive: if is_laser { (tint * asset.light_intensity.max(1.0)).to_array() } else { asset.emissive },
                    ior: 1.5,
                    transmission: 0.0,
                };
                let material = renderer.push_material(rhi, &material_asset);
                self.render_cache.insert(asset.id, (asset_signature, mesh, material));
                (mesh, material)
            }
        } else {
            let mesh = renderer.geometry.push_geometry(&geometry);
            let tint = Vec3::from_array(asset.light_color).clamp(Vec3::ZERO, Vec3::ONE);
            let material_asset = PbrMaterialAsset {
                name: format!("{}_projectile_material", asset.name),
                base_color: asset.base_color,
                metallic: asset.metallic.clamp(0.0, 1.0),
                roughness: asset.roughness.clamp(0.02, 1.0),
                emissive: if is_laser { (tint * asset.light_intensity.max(1.0)).to_array() } else { asset.emissive },
                ior: 1.5,
                transmission: 0.0,
            };
            let material = renderer.push_material(rhi, &material_asset);
            self.render_cache.insert(asset.id, (asset_signature, mesh, material));
            (mesh, material)
        };
        let projectile_position = if is_laser { muzzle + direction * (max_range * 0.5) } else { muzzle };
        let projectile_scale = if is_laser { Vec3::new(beam_width, beam_width, max_range) } else { Vec3::splat(radius) };
        let projectile = scene.spawn_entity(
            format!("{} Projectile", asset.name),
            Transform { translation: projectile_position, rotation, scale: projectile_scale },
            None,
        );
        scene.attach_mesh(projectile, mesh, material, geometry.bounds);

        let has_body = true;
        let mass = if asset.mass.is_finite() { asset.mass.max(0.001) } else { 0.15 };
        let restitution = if asset.restitution.is_finite() { asset.restitution.clamp(0.0, 1.0) } else { 0.15 };
        // Lasers use a short-lived static beam collider so the same collision-event
        // cleanup handles impacts on every physics backend; physical shots stay dynamic.
        let (shape, motion) = if is_laser {
            (
                BodyShape::Box {
                    half_extents: Vec3::new(beam_width * 0.5, beam_width * 0.5, max_range * 0.5),
                },
                MotionType::Static,
            )
        } else {
            let shape = match asset.geometry {
                ProjectileGeometry::Box => BodyShape::Box { half_extents: Vec3::splat(radius * 0.5) },
                _ => BodyShape::Sphere { radius },
            };
            (shape, MotionType::Dynamic)
        };
        physics.add_body(projectile, Transform {
            translation: projectile_position,
            rotation,
            scale: Vec3::ONE,
        }, BodyDesc { shape, motion, mass, restitution });
        if !is_laser {
            let speed = if asset.speed.is_finite() { asset.speed.clamp(0.0, 500.0) } else { 28.0 };
            physics.apply_impulse(projectile, direction * speed * mass);
        }

        let light_entity = if asset.attach_light {
            let mut light = LightData::default();
            light.kind = LightKind::Point;
            light.position = muzzle;
            light.direction = direction;
            light.color = Vec3::from_array(asset.light_color).max(Vec3::ZERO);
            light.intensity = if asset.light_intensity.is_finite() { asset.light_intensity.max(0.0) } else { 3.0 };
            light.range = if asset.light_range.is_finite() { asset.light_range.max(0.1) } else { 4.0 };
            light.casts_shadows = false;
            let light_entity = scene.spawn_light(format!("{} Projectile Light", asset.name), light);
            Some(light_entity)
        } else { None };

        let lifetime = if asset.lifetime_sec.is_finite() {
            if is_laser { asset.lifetime_sec.clamp(0.03, 2.0) } else { asset.lifetime_sec.clamp(0.05, 120.0) }
        } else if is_laser { 0.12 } else { 4.0 };
        self.instances.insert(projectile, ProjectileInstance { remaining_sec: lifetime, light_entity, has_body });
        self.pending_worker_registrations.push(projectile);
        self.last_fire_sec.insert(launcher_entity, now);
        true
    }

    /// Take newly spawned shots so the optional WebAssembly worker can mirror their bodies.
    pub fn take_pending_worker_registrations(&mut self) -> Vec<EntityId> {
        std::mem::take(&mut self.pending_worker_registrations)
    }

    /// Impact or timeout removes the transient physics body, light and scene entity.
    pub fn update(&mut self, dt: f32, collisions: &[voodoo_physics::CollisionEvent], scene: &mut Scene, physics: &mut PhysicsWorld) -> Vec<EntityId> {
        let impacted: std::collections::HashSet<EntityId> = collisions.iter()
            .flat_map(|collision| [collision.entity_a, collision.entity_b])
            .filter(|entity| self.instances.contains_key(entity))
            .collect();
        let mut expired = Vec::new();
        for (entity, instance) in self.instances.iter_mut() {
            instance.remaining_sec -= dt.max(0.0);
            if instance.remaining_sec <= 0.0 || impacted.contains(entity) {
                expired.push(*entity);
            } else if let Some(light_entity) = instance.light_entity {
                if let Some(world) = scene.transforms.world(*entity) {
                    let position = world.transform_point3(Vec3::ZERO);
                    if let Some(mut transform) = scene.transforms.local(light_entity) {
                        transform.translation = position;
                        scene.transforms.set_local(light_entity, transform);
                    }
                    if let Some(light) = scene.light_mut(light_entity) {
                        light.position = position;
                    }
                }
            }
        }
        for entity in &expired {
            if let Some(instance) = self.instances.remove(entity) {
                if instance.has_body { physics.remove_entity(*entity); }
                if let Some(light) = instance.light_entity { scene.despawn_entity(light); }
                scene.despawn_entity(*entity);
            }
        }
        expired
    }

    /// Remove every transient shot when Play mode stops or the project is reset.
    pub fn clear(&mut self, scene: &mut Scene, physics: &mut PhysicsWorld) {
        let instances = std::mem::take(&mut self.instances);
        for (entity, instance) in instances {
            if instance.has_body { physics.remove_entity(entity); }
            if let Some(light) = instance.light_entity { scene.despawn_entity(light); }
            scene.despawn_entity(entity);
        }
        self.last_fire_sec.clear();
        self.pending_worker_registrations.clear();
    }

    /// Used by automatic controller input only; ordinary launchers never auto-fire.
    pub fn fire_controller(
        &mut self,
        controller: Option<EntityId>,
        scene: &mut Scene,
        physics: &mut PhysicsWorld,
        renderer: &mut VoodooRenderer,
        rhi: &mut dyn RhiDevice,
    ) -> bool {
        let Some(entity) = controller else { return false; };
        if !self.launchers.get(&entity).is_some_and(|launcher| !launcher.prevent_fire) {
            return false;
        }
        let camera_forward = scene.camera.forward;
        self.fire_with_direction(entity, scene, physics, renderer, rhi, Some(camera_forward))
    }
}
