//! Standalone Emscripten game-runtime entry point.
//!
//! This binary owns runtime systems only. It does not import the editor app,
//! egui, winit, editor project panels, or packaging code. Project loading and
//! gameplay host registration are intentionally left for the next extraction
//! from the editor's current application composition root.

#[cfg(target_os = "emscripten")]
mod web {
    use std::ffi::c_void;

    use voodoo_runtime::{core::Scene, render::VoodooRenderer, rhi::RhiDevice};
    use voodoo_rhi_emdawn::EmdawnRhiDevice;

    unsafe extern "C" {
        fn emscripten_set_main_loop_arg(
            func: extern "C" fn(*mut c_void),
            arg: *mut c_void,
            fps: i32,
            simulate_infinite_loop: i32,
        );
        fn emscripten_get_now() -> f64;
    }

    struct RuntimeState {
        rhi: EmdawnRhiDevice,
        renderer: VoodooRenderer,
        scene: Scene,
        last_ms: f64,
        width: u32,
        height: u32,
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
        let renderer = VoodooRenderer::new(&mut rhi);
        let boxed = Box::new(RuntimeState {
            rhi,
            renderer,
            scene: Scene::new(),
            last_ms: unsafe { emscripten_get_now() },
            width,
            height,
        });
        let state_ptr = Box::into_raw(boxed) as *mut c_void;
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
