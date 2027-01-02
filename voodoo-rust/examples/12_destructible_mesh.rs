use std::{cell::RefCell, rc::Rc};

use glam::Vec3;
use voodoo_core::Transform;
use voodoo_editor::app::VoodooEditorApp;
use voodoo_editor::run_example;
use voodoo_gltf::{PbrMaterialAsset, create_box, create_plane};
use voodoo_runtime::{FractureDebrisSettings, FractureDebrisSystem, FractureRuntimeSystem};

fn main() {
    run_example("12 — Destructible Mesh (Plane Slice + Kinematic Debris)", |rhi| {
        let mut app = VoodooEditorApp::new_blank(rhi);
        app.node_canvas.script_running = false;
        app.show_panels = false;
        app.controllers.orbit.distance = 9.0;
        app.controllers.orbit.target = Vec3::new(0.0, 1.0, 0.0);

        let floor_geometry = create_plane(18.0, 12);
        let floor_mesh = app.renderer.geometry.push_geometry(&floor_geometry);
        let floor_material = app.renderer.push_material(
            rhi,
            &PbrMaterialAsset {
                name: "FractureDemoFloor".into(),
                base_color: [0.12, 0.16, 0.22, 1.0],
                metallic: 0.18,
                roughness: 0.62,
                emissive: [0.0; 3],
                ior: 1.5,
                transmission: 0.0,
            },
        );
        let floor = app.scene.spawn_entity("FractureDemoFloor", Transform::IDENTITY, None);
        app.scene.attach_mesh(floor, floor_mesh, floor_material, floor_geometry.bounds);
        // The floor is both visible geometry and a static AABB for the cheap debris adapter.
        app.scene.kinematic.register_static_box(
            "FractureDemoFloor",
            Vec3::new(-9.0, -0.25, -9.0),
            Vec3::new(9.0, 0.0, 9.0),
            Some(floor),
        );

        let target_geometry = create_box(Vec3::splat(0.85));
        let target_mesh = app.renderer.geometry.push_geometry(&target_geometry);
        let target_material = app.renderer.push_material(
            rhi,
            &PbrMaterialAsset {
                name: "FractureDemoTarget".into(),
                base_color: [0.92, 0.34, 0.12, 1.0],
                metallic: 0.48,
                roughness: 0.26,
                emissive: [0.08, 0.012, 0.0],
                ior: 1.5,
                transmission: 0.0,
            },
        );
        let target = app.scene.spawn_entity(
            "DestructibleTarget",
            Transform::from_position(Vec3::new(0.0, 2.4, 0.0)),
            None,
        );
        app.scene.attach_mesh(target, target_mesh, target_material, target_geometry.bounds);

        let mut fracture = FractureRuntimeSystem::default();
        let mut debris = FractureDebrisSystem::default();
        let mut has_been_sliced = false;
        let status = Rc::new(RefCell::new(String::from("Press SPACE to slice the cube into two runtime mesh fragments.")));
        let tick_status = Rc::clone(&status);

        app.tick_hook = Some(Box::new(move |ed, dt| {
            if !has_been_sliced && ed.keys.just_space {
                match fracture.split_entity_by_plane(
                    &mut ed.scene,
                    &mut ed.renderer,
                    target,
                    target_mesh,
                    &target_geometry,
                    Vec3::X,
                    0.0,
                ) {
                    Ok(fragments) => {
                        let settings = FractureDebrisSettings {
                            gravity_scale: 1.0,
                            initial_velocity: Vec3::ZERO,
                            lifetime_seconds: 0.0,
                            sleep_speed: 0.16,
                            visual_angular_velocity: Vec3::new(0.35, 0.7, 0.2),
                        };
                        if debris.attach_pair(&mut ed.scene, fragments, settings) {
                            has_been_sliced = true;
                            *tick_status.borrow_mut() = String::from("Slice complete: two independent chunks are falling and settling.");
                        } else {
                            *tick_status.borrow_mut() = String::from("Slice created, but debris activation failed.");
                        }
                    }
                    Err(error) => {
                        *tick_status.borrow_mut() = format!("Slice failed: {error}");
                    }
                }
            }

            if has_been_sliced {
                // The demo advances debris from the editor's frame callback. The production
                // Play/runtime fixed-step integration is a separate follow-up stage.
                debris.step(&mut ed.scene, dt);
            }
        }));

        let hud_status = Rc::clone(&status);
        app.hud_hook = Some(Box::new(move |_ed, ctx| {
            egui::Window::new("Destructible Mesh Demo")
                .default_pos([14.0, 42.0])
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Stage 1: deterministic plane slicing");
                    ui.label("Stage 2: independent renderable fragment entities");
                    ui.label("Stage 3: cheap KinematicCustom debris movement");
                    ui.separator();
                    ui.label("SPACE — slice target");
                    ui.label(hud_status.borrow().as_str());
                    ui.label("This demo uses the no-Jolt fallback; debris collision is AABB-based.");
                });
        }));

        app
    });
}
