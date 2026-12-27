use std::{cell::RefCell, rc::Rc};

use voodoo_editor::app::VoodooEditorApp;
use voodoo_editor::run_example;
use voodoo_runtime::fluid::{FluidGpuLimits, FluidGpuSolver, FluidParticleBlock, FluidSettings};

#[derive(Default)]
struct SmokeStats {
    accumulator: f32,
    simulated_seconds: f32,
    submitted_steps: u64,
    dropped_steps: u64,
    error: Option<String>,
}

fn main() {
    run_example("11 — GPU SPH Falling Block (GPU Render Test)", |rhi| {
        let mut app = VoodooEditorApp::new_blank(rhi);
        app.node_canvas.script_running = false;
        app.controllers.orbit.distance = 12.0;

        let base = FluidSettings::default();
        let block = FluidParticleBlock::falling_block(
            &base,
            [8, 8, 8],
            0.14,
            [0.0, 2.0, 0.0],
        );
        let stats = Rc::new(RefCell::new(SmokeStats::default()));
        let solver = match block {
            Ok(block) => FluidGpuSolver::new(
                rhi,
                &block.settings,
                FluidGpuLimits {
                    memory_budget_bytes: 32 * 1024 * 1024,
                },
                &block.positions,
                &block.velocities,
            )
            .map_err(|error| format!("GPU solver creation failed: {error:?}")),
            Err(error) => Err(format!("Particle block creation failed: {error:?}")),
        };
        let solver = match solver {
            Ok(solver) => Some(solver),
            Err(error) => {
                stats.borrow_mut().error = Some(error);
                None
            }
        };
        let solver = Rc::new(RefCell::new(solver));
        if let Some(solver) = solver.borrow().as_ref() {
            if let Err(error) = app.renderer.set_fluid_particles(
                rhi,
                0,
                solver.position_buffers(),
                solver.active_position_index(),
                solver.active_particle_count(),
                solver.particle_radius(),
            ) {
                stats.borrow_mut().error = Some(format!("Particle renderer creation failed: {error:?}"));
            }
        }

        let compute_solver = Rc::clone(&solver);
        let compute_stats = Rc::clone(&stats);
        let fixed_dt = base.fixed_time_step;
        let max_substeps = base.max_substeps;
        app.gpu_compute_hook = Some(Box::new(move |_ed, rhi, encoder, frame_dt| {
            let mut stats = compute_stats.borrow_mut();
            let mut solver_binding = compute_solver.borrow_mut();
            let Some(solver) = solver_binding.as_mut() else {
                return;
            };

            stats.accumulator += frame_dt.clamp(0.0, 0.1);
            let mut steps = 0;
            while stats.accumulator >= fixed_dt && steps < max_substeps {
                solver.record_step(rhi, encoder, fixed_dt);
                stats.accumulator -= fixed_dt;
                stats.simulated_seconds += fixed_dt;
                stats.submitted_steps += 1;
                steps += 1;
            }
            if stats.accumulator >= fixed_dt {
                let dropped = (stats.accumulator / fixed_dt).floor() as u64;
                stats.dropped_steps += dropped;
                stats.accumulator -= dropped as f32 * fixed_dt;
            }
            if let Err(error) = _ed.renderer.set_fluid_particles(
                rhi,
                0,
                solver.position_buffers(),
                solver.active_position_index(),
                solver.active_particle_count(),
                solver.particle_radius(),
            ) {
                stats.error = Some(format!("Particle renderer update failed: {error:?}"));
            }
        }));

        let hud_stats = Rc::clone(&stats);
        let hud_solver = Rc::clone(&solver);
        app.hud_hook = Some(Box::new(move |_ed, ctx| {
            let stats = hud_stats.borrow();
            egui::Window::new("GPU SPH — Falling Block")
                .anchor(egui::Align2::LEFT_TOP, [14.0, 42.0])
                .resizable(false)
                .show(ctx, |ui| {
                    if let Some(error) = &stats.error {
                        ui.colored_label(egui::Color32::LIGHT_RED, error);
                    } else if let Some(solver) = hud_solver.borrow().as_ref() {
                        ui.label(format!("GPU solver: active"));
                        ui.label(format!("Particles: {}", solver.active_particle_count()));
                        ui.label(format!("Capacity: {}", solver.capacity()));
                        ui.label(format!("Simulated time: {:.2} s", stats.simulated_seconds));
                        ui.label(format!("GPU substeps submitted: {}", stats.submitted_steps));
                        ui.label(format!("Dropped substeps: {}", stats.dropped_steps));
                        ui.separator();
                        ui.label("GPU sphere impostors: active");
                        ui.label("Positions read directly from solver buffers.");
                    } else {
                        ui.label("GPU solver unavailable.");
                    }
                });
        }));

        app
    });
}
