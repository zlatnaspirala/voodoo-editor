use crate::app::VoodooEditorApp;
use crate::emscripten_input::em_input::*;
use crate::input::CameraControlMode;
use voodoo_rhi::RhiDevice;
use voodoo_rhi_emdawn::EmdawnRhiDevice;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};

static MOUSE_MOVE_DIAGNOSTIC_LOGGED: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn emscripten_set_main_loop_arg(
        func: extern "C" fn(*mut c_void),
        arg: *mut c_void,
        fps: i32,
        simulate_infinite_loop: i32,
    );
    fn emscripten_get_now() -> f64;
    fn emscripten_console_log(message: *const c_char);
}

struct EmState {
    rhi: EmdawnRhiDevice,
    app: VoodooEditorApp,
    last_ms: f64,
    events: Vec<egui::Event>,
    cursor: egui::Pos2,
    cursor_initialized: bool,
    orbit_dragging: bool,
}

/// # Safety
/// `arg` must be the live pointer produced by `Box::into_raw` in `run_with_setup`.
/// Emscripten must serialize callbacks on the main thread; concurrent or
/// reentrant callbacks would create aliased mutable references to this state.
unsafe fn callback_state<'a>(arg: *mut c_void) -> &'a mut EmState {
    unsafe { &mut *(arg as *mut EmState) }
}

extern "C" fn on_mouse_move(
    _event_type: c_int,
    ev: *const EmscriptenMouseEvent,
    arg: *mut c_void,
) -> c_int {
    if !MOUSE_MOVE_DIAGNOSTIC_LOGGED.swap(true, Ordering::Relaxed) {
        // Bypass the Rust `log` facade: the Emscripten target does not install
        // a logger, so this message must go directly to the browser console.
        static MESSAGE: &[u8] = b"VOODOO INPUT: mouse move callback reached\0";
        unsafe { emscripten_console_log(MESSAGE.as_ptr().cast()); }
    }
    let state = unsafe { callback_state(arg) };
    let e = unsafe { &*ev };
    // Document-level listeners receive bubbled canvas events. Client coordinates
    // are viewport-relative, matching the full-window canvas coordinate space.
    let pos = egui::pos2(e.client_x as f32, e.client_y as f32);
    let delta = pos - state.cursor;
    state.cursor = pos;
    let cursor_was_initialized = state.cursor_initialized;
    state.cursor_initialized = true;
    let fps_look = state.app.node_canvas.script_running
        && state.app.controllers.active == CameraControlMode::FirstPerson
        && !state.app.is_pointer_over_ui();
    let look_active = cursor_was_initialized
        && (state.orbit_dragging || fps_look)
        && !state.app.gizmo.is_dragging();
    if look_active && (!state.app.node_canvas.script_running || state.app.controllers.active != CameraControlMode::Ortho2D) {
        if state.app.node_canvas.script_running {
            state.app.controllers.orbit.yaw -= delta.x * 0.005;
            state.app.controllers.orbit.pitch = (state.app.controllers.orbit.pitch - delta.y * 0.005).clamp(-1.42, 1.42);
        } else if state.orbit_dragging {
            state.app.editor_camera.look_by(delta);
        }
    }
    state.events.push(egui::Event::PointerMoved(pos));
    0
}

extern "C" fn on_mouse_button(
    event_type: c_int,
    ev: *const EmscriptenMouseEvent,
    arg: *mut c_void,
) -> c_int {
    let state = unsafe { callback_state(arg) };
    let e = unsafe { &*ev };
    let pressed = event_type == 5;
    let ui_blocked = state.app.is_pointer_over_ui();
    state.cursor = egui::pos2(e.client_x as f32, e.client_y as f32);
    state.cursor_initialized = true;
    state.events.push(egui::Event::PointerMoved(state.cursor));
    if e.button == 2 {
        state.orbit_dragging = pressed && !ui_blocked;
    }
    let btn = match e.button {
        0 => Some(egui::PointerButton::Primary),
        2 => Some(egui::PointerButton::Secondary),
        1 => Some(egui::PointerButton::Middle),
        _ => None,
    };
    if let Some(button) = btn {
        state.events.push(egui::Event::PointerButton {
            pos: state.cursor,
            button,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
    }
    0
}

extern "C" fn on_wheel(
    _event_type: c_int,
    ev: *const EmscriptenWheelEvent,
    arg: *mut c_void,
) -> c_int {
    let state = unsafe { callback_state(arg) };
    let e = unsafe { &*ev };
    let dy = -(e.delta_y as f32) * 0.02;
    state.events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, dy),
        modifiers: egui::Modifiers::default(),
    });
    if !state.app.is_pointer_over_ui() {
        if state.app.node_canvas.script_running {
            if state.app.controllers.active == CameraControlMode::Ortho2D {
                state.app.controllers.ortho_height = (state.app.controllers.ortho_height - dy).clamp(4.0, 40.0);
            } else {
                state.app.controllers.orbit.distance = (state.app.controllers.orbit.distance - dy).clamp(3.0, 60.0);
            }
        } else {
            state.app.editor_camera.move_speed =
                (state.app.editor_camera.move_speed * (dy * 0.08).exp()).clamp(0.5, 100.0);
        }
    }
    0
}

fn handle_key(state: &mut EmState, ev: *const EmscriptenKeyboardEvent, pressed: bool) -> c_int {
    let e = unsafe { &*ev };
    let code = unsafe { CStr::from_ptr(e.code.as_ptr()) }.to_string_lossy();
    if !pressed || !state.app.egui_ctx.wants_keyboard_input() {
        state.app.keys.set_code(&code, pressed);
    }
    if matches!(
        code.as_ref(),
        "Space" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight"
    ) {
        1
    } else {
        0
    }
}

extern "C" fn on_key_down(
    _event_type: c_int,
    ev: *const EmscriptenKeyboardEvent,
    arg: *mut c_void,
) -> c_int {
    let state = unsafe { callback_state(arg) };
    handle_key(state, ev, true)
}

extern "C" fn on_key_up(
    _event_type: c_int,
    ev: *const EmscriptenKeyboardEvent,
    arg: *mut c_void,
) -> c_int {
    let state = unsafe { callback_state(arg) };
    handle_key(state, ev, false)
}

extern "C" fn main_loop_tick(arg: *mut c_void) {
    let state = unsafe { callback_state(arg) };
    let now = unsafe { emscripten_get_now() };
    let dt = (((now - state.last_ms) * 0.001) as f32).clamp(0.001, 0.1);
    state.last_ms = now;
    let (w, h) = voodoo_rhi::RhiDevice::surface_size(&state.rhi);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(w as f32, h as f32),
        )),
        events: std::mem::take(&mut state.events),
        ..Default::default()
    };
    let _ = state.app.update_and_render(&mut state.rhi, dt, raw);
}

pub fn run() {
    run_with_setup(|rhi| VoodooEditorApp::new(rhi));
}

pub fn run_with_setup<F>(setup: F)
where
    F: FnOnce(&mut dyn RhiDevice) -> VoodooEditorApp,
{
    let mut rhi = EmdawnRhiDevice::new("#canvas", 1280, 720).expect("init emdawnwebgpu");
    let app = setup(&mut rhi);
    let boxed = Box::new(EmState {
        rhi,
        app,
        last_ms: unsafe { emscripten_get_now() },
        events: Vec::new(),
        cursor: egui::Pos2::ZERO,
        cursor_initialized: false,
        orbit_dragging: false,
    });
    // The main loop is registered as non-returning and owns this state for its
    // full lifetime. A future stoppable loop must unregister all callbacks and
    // reconstruct this Box exactly once after callbacks have quiesced.
    let raw_ptr = Box::into_raw(boxed) as *mut c_void;
    // Mouse input is bound directly to the WebGPU canvas. The HTML shell uses
    // Pointer Events + setPointerCapture so drags continue to reach this target
    // after the pointer leaves the canvas. Keyboard is registered on the canvas,
    // which the shell focuses on startup and pointer interaction.
    let canvas = CString::new("#canvas").unwrap();
    unsafe {
        let registrations = [
            emscripten_set_mousemove_callback_on_thread(canvas.as_ptr(), raw_ptr, 1, on_mouse_move, std::ptr::null_mut()),
            emscripten_set_mousedown_callback_on_thread(canvas.as_ptr(), raw_ptr, 1, on_mouse_button, std::ptr::null_mut()),
            emscripten_set_mouseup_callback_on_thread(canvas.as_ptr(), raw_ptr, 1, on_mouse_button, std::ptr::null_mut()),
            emscripten_set_wheel_callback_on_thread(canvas.as_ptr(), raw_ptr, 1, on_wheel, std::ptr::null_mut()),
            emscripten_set_keydown_callback_on_thread(canvas.as_ptr(), raw_ptr, 1, on_key_down, std::ptr::null_mut()),
            emscripten_set_keyup_callback_on_thread(canvas.as_ptr(), raw_ptr, 1, on_key_up, std::ptr::null_mut()),
        ];
        for (event, result) in ["canvas mousemove", "canvas mousedown", "canvas mouseup", "canvas wheel", "canvas keydown", "canvas keyup"].into_iter().zip(registrations) {
            if result != 0 {
                let message = CString::new(format!(
                    "VOODOO INPUT: Emscripten {event} callback registration failed: {result}"
                ))
                .expect("registration diagnostic contains no NUL bytes");
                emscripten_console_log(message.as_ptr());
            }
        }
        emscripten_set_main_loop_arg(main_loop_tick, raw_ptr, 0, 1);
    }
}
