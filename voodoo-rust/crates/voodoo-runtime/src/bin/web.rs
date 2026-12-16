//! Standalone Emscripten game-runtime entry point.
 //!
 //! This binary owns runtime systems only. It does not import the editor app,
 //! egui, winit, editor project panels, or packaging code.

#[cfg(target_os = "emscripten")]
mod web {
    use std::collections::HashMap;
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::sync::atomic::{AtomicBool, Ordering};

    use glam::Vec3;
    use voodoo_core::{ProjectionMode, Scene};
    use voodoo_gltf::{create_box, create_icosphere, create_plane, PbrMaterialAsset};
    use voodoo_render::VoodooRenderer;
    use voodoo_rhi::RhiDevice;
    use voodoo_runtime::project::{SavedPrimitiveKind, SavedProjectFile};
    use voodoo_rhi_emdawn::EmdawnRhiDevice;

    unsafe extern "C" {
        fn emscripten_set_main_loop_arg(
            func: extern "C" fn(*mut c_void),
            arg: *mut c_void,
            fps: i32,
            simulate_infinite_loop: i32,
        );
        fn emscripten_get_now() -> f64;
        fn emscripten_console_log(message: *const c_char);
        fn emscripten_set_mousemove_callback_on_thread(
            target: *const c_char, user_data: *mut c_void, use_capture: c_int,
            callback: extern "C" fn(c_int, *const RuntimeMouseEvent, *mut c_void) -> c_int,
            thread: *mut c_void,
        ) -> c_int;
        fn emscripten_set_mousedown_callback_on_thread(
            target: *const c_char, user_data: *mut c_void, use_capture: c_int,
            callback: extern "C" fn(c_int, *const RuntimeMouseEvent, *mut c_void) -> c_int,
            thread: *mut c_void,
        ) -> c_int;
        fn emscripten_set_mouseup_callback_on_thread(
            target: *const c_char, user_data: *mut c_void, use_capture: c_int,
            callback: extern "C" fn(c_int, *const RuntimeMouseEvent, *mut c_void) -> c_int,
            thread: *mut c_void,
        ) -> c_int;
        fn emscripten_set_wheel_callback_on_thread(
            target: *const c_char, user_data: *mut c_void, use_capture: c_int,
            callback: extern "C" fn(c_int, *const RuntimeWheelEvent, *mut c_void) -> c_int,
            thread: *mut c_void,
        ) -> c_int;
        fn emscripten_set_keydown_callback_on_thread(
            target: *const c_char, user_data: *mut c_void, use_capture: c_int,
            callback: extern "C" fn(c_int, *const RuntimeKeyboardEvent, *mut c_void) -> c_int,
            thread: *mut c_void,
        ) -> c_int;
        fn emscripten_set_keyup_callback_on_thread(
            target: *const c_char, user_data: *mut c_void, use_capture: c_int,
            callback: extern "C" fn(c_int, *const RuntimeKeyboardEvent, *mut c_void) -> c_int,
            thread: *mut c_void,
        ) -> c_int;
    }

    #[repr(C)]
    struct RuntimeMouseEvent {
        timestamp: f64, screen_x: c_int, screen_y: c_int,
        client_x: c_int, client_y: c_int, ctrl_key: c_int,
        shift_key: c_int, alt_key: c_int, meta_key: c_int,
        button: u16, buttons: u16, movement_x: c_int, movement_y: c_int,
        target_x: c_int, target_y: c_int, padding: c_int,
    }

    #[repr(C)]
    struct RuntimeWheelEvent {
        mouse: RuntimeMouseEvent,
        delta_x: f64, delta_y: f64, delta_z: f64, delta_mode: u32,
    }

    #[repr(C)]
    struct RuntimeKeyboardEvent {
        timestamp: f64, location: u32, ctrl_key: c_int, shift_key: c_int,
        alt_key: c_int, meta_key: c_int, repeat: c_int,
        key: [c_char; 32], code: [c_char; 32], char_value: [c_char; 32],
        char_code: u32, key_code: u32, which: u32,
    }

    const PROJECT_PATH: &str = "/projects/voodoo-runtime-project.json";

    fn load_project(
        rhi: &mut dyn RhiDevice,
        renderer: &mut VoodooRenderer,
    ) -> Result<(Scene, u8), String> {
        let json = std::fs::read_to_string(PROJECT_PATH)
            .map_err(|error| format!("Could not read packaged project {PROJECT_PATH}: {error}"))?;
        let doc = SavedProjectFile::from_json(&json)?;

        let mut scene = Scene::new();
        scene.entities.clear();
        scene.transforms = voodoo_core::TransformPool::new();
        scene.instances.clear();
        scene.lights.clear();
        scene.probes.clear();
        scene.water = None;
        scene.water_entity = None;

        for light in &doc.lights {
            scene.lights.insert(*light);
        }
        for probe in &doc.probes {
            scene.probes.insert(*probe);
        }

        let buckets: Vec<_> = doc.mesh_geometries.iter().cloned()
            .map(|geometry| geometry.into_bucket()).collect();
        let mut uploaded_meshes = HashMap::new();
        let mut entities_by_name = HashMap::new();

        for saved in &doc.entities {
            let entity = if saved.primitive == SavedPrimitiveKind::PlanarWater {
                let mut water = saved.water.unwrap_or_default();
                water.height = saved.transform.translation.y;
                water.enabled = saved.active;
                let entity = scene.spawn_water_plane(water);
                scene.transforms.set_local(entity, saved.transform);
                entity
            } else if saved.primitive == SavedPrimitiveKind::Light || saved.light.is_some() {
                let light = saved.light.unwrap_or_default();
                let entity = scene.spawn_light(saved.name.clone(), light);
                scene.transforms.set_local(entity, saved.transform);
                entity
            } else {
                scene.spawn_entity(saved.name.clone(), saved.transform, None)
            };

            if let Some(meta) = scene.entities.get_mut(entity) {
                meta.name = saved.name.clone();
                meta.active = saved.active;
            }
            entities_by_name.insert(saved.name.clone(), entity);

            for slot in &saved.mesh_slots {
                let Some(bucket) = buckets.get(slot.geometry_index) else {
                    return Err(format!(
                        "Entity '{}' references missing mesh geometry {}",
                        saved.name, slot.geometry_index
                    ));
                };
                let mesh = *uploaded_meshes.entry(slot.geometry_index)
                    .or_insert_with(|| renderer.geometry.push_geometry(bucket));
                let material_data = slot.material.as_ref().or(saved.material.as_ref());
                let material = renderer.push_material(rhi, &PbrMaterialAsset {
                    name: format!("{}_material_{}", saved.name, slot.slot_index),
                    base_color: material_data.map(|m| m.base_color).unwrap_or([0.8, 0.84, 0.9, 1.0]),
                    metallic: material_data.map(|m| m.metallic).unwrap_or(0.3),
                    roughness: material_data.map(|m| m.roughness).unwrap_or(0.35),
                    emissive: material_data.map(|m| m.emissive).unwrap_or([0.0; 3]),
                    ior: 1.5,
                    transmission: 0.0,
                });
                scene.attach_mesh(entity, mesh, material, bucket.bounds);
                if let Some(instance) = scene.instances.last_mut() {
                    if let Some(anim) = slot.vertex_anim { instance.vertex_anim = anim; }
                    if let Some(sprite) = slot.sprite { instance.sprite = sprite; }
                    instance.cast_shadows = slot.cast_shadows;
                    instance.visible = slot.visible;
                }
            }

            if saved.mesh_slots.is_empty() {
                let geometry = match saved.primitive {
                    SavedPrimitiveKind::Box => Some(create_box(Vec3::splat(0.5))),
                    SavedPrimitiveKind::Sphere => Some(create_icosphere(0.5, 2)),
                    SavedPrimitiveKind::Plane => Some(create_plane(0.5, 1)),
                    _ => None,
                };
                if let Some(bucket) = geometry {
                    let mesh = renderer.geometry.push_geometry(&bucket);
                    let material = renderer.push_material(rhi, &PbrMaterialAsset {
                        name: format!("{}_default", saved.name),
                        base_color: saved.material.as_ref().map(|m| m.base_color).unwrap_or([0.8, 0.84, 0.9, 1.0]),
                        metallic: saved.material.as_ref().map(|m| m.metallic).unwrap_or(0.3),
                        roughness: saved.material.as_ref().map(|m| m.roughness).unwrap_or(0.35),
                        emissive: saved.material.as_ref().map(|m| m.emissive).unwrap_or([0.0; 3]),
                        ior: 1.5,
                        transmission: 0.0,
                    });
                    scene.attach_mesh(entity, mesh, material, bucket.bounds);
                }
            }
        }

        for saved in &doc.entities {
            if let Some(parent_name) = saved.parent_name.as_deref() {
                if let (Some(&child), Some(&parent)) = (
                    entities_by_name.get(&saved.name),
                    entities_by_name.get(parent_name),
                ) {
                    scene.set_parent(child, Some(parent));
                }
            }
        }
        scene.transforms.propagate();

        let target = Vec3::from_array(doc.camera_target);
        let yaw = doc.camera_yaw;
        let pitch = doc.camera_pitch;
        let distance = doc.camera_dist.max(0.1);
        let direction = Vec3::new(
            pitch.cos() * yaw.sin(),
            pitch.sin(),
            pitch.cos() * yaw.cos(),
        ).normalize_or_zero();
        // Match the editor orbit controller: the camera sits behind the target
        // and looks along the saved orbit direction toward the scene.
        scene.camera.position = target - direction * distance;
        scene.camera.forward = direction;
        scene.camera.projection = if matches!(doc.camera_mode, 2 | 5) {
            ProjectionMode::Orthographic
        } else {
            ProjectionMode::Perspective
        };
        scene.camera.ortho_height = doc.ortho_height.max(0.1);
        renderer.settings.enable_hiz_occlusion = doc.render.enable_hiz_occlusion;
        renderer.settings.enable_ssr = doc.render.enable_ssr;
        renderer.settings.enable_contact_shadows = doc.render.enable_contact_shadows;
        renderer.settings.enable_planar_water = doc.render.enable_planar_water;
        renderer.settings.enable_postfx = doc.render.enable_postfx;
        renderer.settings.enable_bloom = doc.render.enable_bloom;
        renderer.settings.enable_fxaa = doc.render.enable_fxaa;
        renderer.settings.enable_motion_blur = doc.render.enable_motion_blur;
        renderer.settings.pcss_softness = doc.render.pcss_softness;
        renderer.settings.bloom_strength = doc.render.bloom_strength;
        renderer.settings.motion_blur_strength = doc.render.motion_blur_strength;
        renderer.settings.exposure = doc.render.exposure;
        Ok((scene, doc.camera_mode))
    }


    extern "C" fn runtime_mouse_move(_: c_int, event: *const RuntimeMouseEvent, arg: *mut c_void) -> c_int {
        static MOUSE_MOVE_LOGGED: AtomicBool = AtomicBool::new(false);
        if !MOUSE_MOVE_LOGGED.swap(true, Ordering::Relaxed) {
            unsafe {
                emscripten_console_log(b"VOODOO INPUT: runtime mouse move callback reached\0".as_ptr().cast());
            }
        }
        let state = unsafe { state_from_arg(arg) };
        let event = unsafe { &*event };
        let x = event.client_x as f32;
        let y = event.client_y as f32;
        state.look_dragging = event.buttons & 0x03 != 0;
        if state.cursor_initialized && state.look_dragging {
            let dx = x - state.cursor_x;
            let dy = y - state.cursor_y;
            state.camera_yaw -= dx * 0.005;
            state.camera_pitch = (state.camera_pitch - dy * 0.005).clamp(-1.52, 1.52);
            state.scene.camera.forward = Vec3::new(
                state.camera_pitch.cos() * state.camera_yaw.sin(),
                state.camera_pitch.sin(),
                state.camera_pitch.cos() * state.camera_yaw.cos(),
            ).normalize_or_zero();
        }
        state.cursor_x = x;
        state.cursor_y = y;
        state.cursor_initialized = true;
        0
    }

    extern "C" fn runtime_mouse_button(event_type: c_int, event: *const RuntimeMouseEvent, arg: *mut c_void) -> c_int {
        static MOUSE_BUTTON_LOGGED: AtomicBool = AtomicBool::new(false);
        if !MOUSE_BUTTON_LOGGED.swap(true, Ordering::Relaxed) {
            unsafe {
                emscripten_console_log(b"VOODOO INPUT: runtime mouse button callback reached\0".as_ptr().cast());
            }
        }
        let state = unsafe { state_from_arg(arg) };
        let event = unsafe { &*event };
        if event.button == 0 || event.button == 2 {
            state.look_dragging = event_type == 5 || event.buttons & 0x03 != 0;
            state.cursor_x = event.client_x as f32;
            state.cursor_y = event.client_y as f32;
            state.cursor_initialized = true;
        }
        0
    }

    extern "C" fn runtime_wheel(_: c_int, event: *const RuntimeWheelEvent, arg: *mut c_void) -> c_int {
        let state = unsafe { state_from_arg(arg) };
        if state.camera_mode == 1 {
            return 0;
        }
        let event = unsafe { &*event };
        let forward = state.scene.camera.forward.normalize_or_zero();
        state.scene.camera.position += forward * (-(event.delta_y as f32) * 0.01).clamp(-2.0, 2.0);
        0
    }

    fn update_runtime_key(state: &mut RuntimeState, event: *const RuntimeKeyboardEvent, pressed: bool) -> c_int {
        static KEY_LOGGED: AtomicBool = AtomicBool::new(false);
        if !KEY_LOGGED.swap(true, Ordering::Relaxed) {
            unsafe {
                emscripten_console_log(b"VOODOO INPUT: runtime keyboard callback reached\0".as_ptr().cast());
            }
        }
        let event = unsafe { &*event };
        let code = unsafe { CStr::from_ptr(event.code.as_ptr()) }.to_string_lossy();
        let index = match code.as_ref() {
            "KeyW" | "ArrowUp" => Some(0),
            "KeyS" | "ArrowDown" => Some(1),
            "KeyA" | "ArrowLeft" => Some(2),
            "KeyD" | "ArrowRight" => Some(3),
            "KeyQ" => Some(4),
            "KeyE" => Some(5),
            "ShiftLeft" | "ShiftRight" => Some(6),
            "Space" => Some(7),
            _ => None,
        };
        if let Some(index) = index {
            state.keys[index] = pressed;
            1
        } else {
            0
        }
    }

    extern "C" fn runtime_key_down(_: c_int, event: *const RuntimeKeyboardEvent, arg: *mut c_void) -> c_int {
        let state = unsafe { state_from_arg(arg) };
        update_runtime_key(state, event, true)
    }

    extern "C" fn runtime_key_up(_: c_int, event: *const RuntimeKeyboardEvent, arg: *mut c_void) -> c_int {
        let state = unsafe { state_from_arg(arg) };
        update_runtime_key(state, event, false)
    }

    fn register_runtime_input(state_ptr: *mut c_void) {
        let canvas = std::ffi::CString::new("#canvas").unwrap();
        unsafe {
            let results = [
                emscripten_set_mousemove_callback_on_thread(canvas.as_ptr(), state_ptr, 1, runtime_mouse_move, std::ptr::null_mut()),
                emscripten_set_mousedown_callback_on_thread(canvas.as_ptr(), state_ptr, 1, runtime_mouse_button, std::ptr::null_mut()),
                emscripten_set_mouseup_callback_on_thread(canvas.as_ptr(), state_ptr, 1, runtime_mouse_button, std::ptr::null_mut()),
                emscripten_set_wheel_callback_on_thread(canvas.as_ptr(), state_ptr, 1, runtime_wheel, std::ptr::null_mut()),
                emscripten_set_keydown_callback_on_thread(canvas.as_ptr(), state_ptr, 1, runtime_key_down, std::ptr::null_mut()),
                emscripten_set_keyup_callback_on_thread(canvas.as_ptr(), state_ptr, 1, runtime_key_up, std::ptr::null_mut()),
            ];
            for (event, result) in ["canvas mousemove", "canvas mousedown", "canvas mouseup", "canvas wheel", "canvas keydown", "canvas keyup"].into_iter().zip(results) {
                if result != 0 {
                    let message = CString::new(format!(
                        "VOODOO INPUT: runtime Emscripten {event} callback registration failed: {result}"
                    ))
                    .expect("registration diagnostic contains no NUL bytes");
                    emscripten_console_log(message.as_ptr());
                }
            }
        }
    }

    struct RuntimeState {
        rhi: EmdawnRhiDevice,
        renderer: VoodooRenderer,
        scene: Scene,
        last_ms: f64,
        width: u32,
        height: u32,
        camera_yaw: f32,
        camera_pitch: f32,
        cursor_x: f32,
        cursor_y: f32,
        cursor_initialized: bool,
        look_dragging: bool,
        keys: [bool; 8],
        camera_mode: u8,
        fps_feet: Vec3,
        fps_velocity: Vec3,
        fps_grounded: bool,
        fps_bob_phase: f32,
    }

    /// # Safety
    /// arg must be the live pointer created by Box::into_raw in run().
    /// Emscripten serializes this callback on the browser main thread.
    unsafe fn state_from_arg<'a>(arg: *mut c_void) -> &'a mut RuntimeState {
        unsafe { &mut *(arg as *mut RuntimeState) }
    }

    extern "C" fn frame(arg: *mut c_void) {
        let state = unsafe { state_from_arg(arg) };
        let now = unsafe { emscripten_get_now() };
        let dt = (((now - state.last_ms) * 0.001) as f32).clamp(0.001, 0.1);
        state.last_ms = now;

        let (width, height) = state.rhi.surface_size();
        if width == 0 || height == 0 {
            return;
        }
        if width != state.width || height != state.height {
            state.width = width;
            state.height = height;
            state.renderer.resize(&mut state.rhi, width, height);
        }

        state.scene.time_sec += dt;
        state.scene.camera.aspect = width as f32 / height as f32;

        let forward = state.scene.camera.forward.normalize_or_zero();
        if state.camera_mode == 1 {
            let yaw_forward = Vec3::new(state.camera_yaw.sin(), 0.0, state.camera_yaw.cos())
                .normalize_or_zero();
            let right = yaw_forward.cross(Vec3::Y).normalize_or_zero();
            let move_x = (state.keys[3] as i8 - state.keys[2] as i8) as f32;
            let move_z = (state.keys[0] as i8 - state.keys[1] as i8) as f32;
            let wish_dir = (yaw_forward * move_z + right * move_x).normalize_or_zero();
            let speed = 6.2 * if state.keys[6] { 1.65 } else { 1.0 };
            let target_velocity = wish_dir * speed;
            let acceleration = if state.fps_grounded { 18.0 } else { 5.5 };
            let blend = (acceleration * dt).clamp(0.0, 1.0);
            state.fps_velocity.x += (target_velocity.x - state.fps_velocity.x) * blend;
            state.fps_velocity.z += (target_velocity.z - state.fps_velocity.z) * blend;

            if state.fps_grounded && state.keys[7] {
                state.fps_velocity.y = 8.0;
                state.fps_grounded = false;
            }
            state.fps_velocity.y -= 21.0 * dt;
            state.fps_feet += state.fps_velocity * dt;
            if state.fps_feet.y <= 0.0 {
                state.fps_feet.y = 0.0;
                state.fps_velocity.y = 0.0;
                state.fps_grounded = true;
            } else {
                state.fps_grounded = false;
            }

            let horizontal_speed = state.fps_velocity.x.hypot(state.fps_velocity.z);
            if state.fps_grounded && horizontal_speed > 0.4 {
                state.fps_bob_phase += dt * horizontal_speed * 2.1;
            } else {
                state.fps_bob_phase *= (1.0 - 10.0 * dt).max(0.0);
            }
            let bob = if state.fps_grounded {
                state.fps_bob_phase.sin() * 0.055
            } else {
                0.0
            };
            state.scene.camera.position = state.fps_feet + Vec3::Y * (1.72 + bob);
            state.scene.camera.forward = Vec3::new(
                state.camera_pitch.cos() * state.camera_yaw.sin(),
                state.camera_pitch.sin(),
                state.camera_pitch.cos() * state.camera_yaw.cos(),
            )
            .normalize_or_zero();
        } else {
            // Free-fly controls: mouse drag to look, WASD/arrows to move,
            // Q/E vertically, Shift to sprint, and wheel to dolly.
            let right = Vec3::new(forward.z, 0.0, -forward.x).normalize_or_zero();
            let speed = 6.0 * dt * if state.keys[6] { 1.65 } else { 1.0 };
            if state.keys[0] { state.scene.camera.position += forward * speed; }
            if state.keys[1] { state.scene.camera.position -= forward * speed; }
            if state.keys[2] { state.scene.camera.position -= right * speed; }
            if state.keys[3] { state.scene.camera.position += right * speed; }
            if state.keys[4] { state.scene.camera.position.y -= speed; }
            if state.keys[5] { state.scene.camera.position.y += speed; }
        }

        let surface_view = match state.rhi.acquire_surface_view() {
            Ok(view) => view,
            Err(error) => {
                log::warn!("Runtime surface acquisition failed: {error}");
                return;
            }
        };
        let mut encoder = state.rhi.create_command_encoder("Voodoo Runtime Frame");
        state.renderer.render_frame(
            &mut state.rhi,
            &state.scene,
            surface_view,
            encoder.as_mut(),
        );
        state.rhi.submit_and_present(encoder, surface_view);
    }

    pub fn run() {
        let mut rhi = EmdawnRhiDevice::new("#canvas", 1280, 720)
            .expect("initialize Voodoo Emscripten RHI");
        let (width, height) = rhi.surface_size();
        let mut renderer = VoodooRenderer::new(&mut rhi);
        let (scene, camera_mode) = match load_project(&mut rhi, &mut renderer) {
            Ok(project) => project,
            Err(error) => {
                panic!("Voodoo Runtime project startup failed: {error}");
            }
        };
        let forward = scene.camera.forward.normalize_or_zero();
        let fps_feet = scene.camera.position - Vec3::Y * 1.72;
        let boxed = Box::new(RuntimeState {
            rhi,
            renderer,
            scene,
            last_ms: unsafe { emscripten_get_now() },
            width,
            height,
            camera_yaw: forward.x.atan2(forward.z),
            camera_pitch: forward.y.clamp(-1.0, 1.0).asin(),
            cursor_x: 0.0,
            cursor_y: 0.0,
            cursor_initialized: false,
            look_dragging: false,
            keys: [false; 8],
            camera_mode,
            fps_feet,
            fps_velocity: Vec3::ZERO,
            fps_grounded: true,
            fps_bob_phase: 0.0,
        });
        let state_ptr = Box::into_raw(boxed) as *mut c_void;
        register_runtime_input(state_ptr);
        unsafe {
            emscripten_set_main_loop_arg(frame, state_ptr, 0, 1);
        }
    }
}

#[cfg(target_os = "emscripten")]
fn main() {
    web::run();
}

#[cfg(not(target_os = "emscripten"))]
fn main() {
    eprintln!("voodoo-runtime-web must be built for wasm32-unknown-emscripten");
}
