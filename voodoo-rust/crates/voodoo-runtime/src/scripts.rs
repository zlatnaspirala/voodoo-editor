//! Backend-independent visual-script execution scheduling.
//!
//! The editor supplies an `EngineScriptHost` adapter for platform/editor-owned
//! services. This module owns only the order and lifecycle of VM event dispatch.

use std::collections::{HashMap, HashSet};

use voodoo_core::EntityId;
use voodoo_graph::{CompiledProgram, EngineScriptHost, EventKind, ScriptVm};

/// Dispatches the main gameplay script's per-frame events in their established order.
pub fn execute_main_script_frame<H: EngineScriptHost>(
    vm: &mut ScriptVm,
    program: &CompiledProgram,
    on_start_dispatched: &mut bool,
    has_collisions: bool,
    has_net_events: bool,
    host: &mut H,
) {
    if !*on_start_dispatched {
        vm.execute(program, EventKind::OnStart, host);
        *on_start_dispatched = true;
    }

    vm.execute(program, EventKind::OnTick, host);
    if has_collisions {
        vm.execute(program, EventKind::OnCollision, host);
    }
    if has_net_events {
        vm.execute(program, EventKind::OnNetEvent, host);
    }
}

/// Dispatches per-frame events for active entity-attached scripts.
pub fn execute_sub_script_frame<H: EngineScriptHost>(
    programs: &HashMap<EntityId, CompiledProgram>,
    vms: &mut HashMap<EntityId, ScriptVm>,
    loaded: &mut HashSet<EntityId>,
    active_entities: &[EntityId],
    collision_entities: &[EntityId],
    net_entities: &[EntityId],
    host: &mut H,
) {
    let mut ordered_entities = active_entities.to_vec();
    ordered_entities.sort_unstable();
    ordered_entities.dedup();
    for entity in ordered_entities {
        let Some(program) = programs.get(&entity) else {
            continue;
        };
        let vm = vms.entry(entity).or_insert_with(ScriptVm::new);
        host.set_script_entity_context(Some(entity));

        if !loaded.contains(&entity) {
            vm.execute(program, EventKind::LoadedInScene, host);
            vm.execute(program, EventKind::OnStart, host);
            loaded.insert(entity);
            log::info!("[SubScript] LoadedInScene/OnStart dispatched");
        }

        vm.execute(program, EventKind::OnTick, host);
        if collision_entities.contains(&entity) {
            vm.execute(program, EventKind::OnCollision, host);
        }
        if net_entities.contains(&entity) {
            vm.execute(program, EventKind::OnNetEvent, host);
        }
    }
    host.set_script_entity_context(None);
}

/// Resets all entity VM state at a Play/Stop boundary.
pub fn reset_sub_script_runtime(
    vms: &mut HashMap<EntityId, ScriptVm>,
    loaded: &mut HashSet<EntityId>,
) {
    vms.clear();
    loaded.clear();
}

/// Dispatches one event to active entity-attached scripts.
pub fn execute_sub_script_event<H: EngineScriptHost>(
    programs: &HashMap<EntityId, CompiledProgram>,
    vms: &mut HashMap<EntityId, ScriptVm>,
    active_entities: &[EntityId],
    event: EventKind,
    host: &mut H,
) {
    let mut ordered_entities = active_entities.to_vec();
    ordered_entities.sort_unstable();
    ordered_entities.dedup();
    for entity in ordered_entities {
        let Some(program) = programs.get(&entity) else {
            continue;
        };
        let vm = vms.entry(entity).or_insert_with(ScriptVm::new);
        host.set_script_entity_context(Some(entity));
        vm.execute(program, event, host);
    }
    host.set_script_entity_context(None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use voodoo_graph::{OpCode, Value};

    #[derive(Default)]
    struct MockHost {
        rotations: usize,
    }

    impl EngineScriptHost for MockHost {
        fn time_sec(&self) -> f32 {
            0.0
        }
        fn delta_time(&self) -> f32 {
            0.016
        }
        fn rotate_entity(&mut self, _slot: usize, _axis: Vec3, _angle_rad: f32) {
            self.rotations += 1;
        }
        fn apply_impulse(&mut self, _slot: usize, _impulse: Vec3) {}
        fn set_sun_intensity(&mut self, _intensity: f32) {}
    }

    #[test]
    fn main_script_dispatches_start_once_and_ticks_each_frame() {
        let rotate = vec![
            OpCode::LoadConst {
                dst: 0,
                val: Value::Float(0.0),
            },
            OpCode::LoadConst {
                dst: 1,
                val: Value::Vec3(Vec3::Y),
            },
            OpCode::LoadConst {
                dst: 2,
                val: Value::Float(1.0),
            },
            OpCode::RotateEntity {
                slot_reg: 0,
                axis_reg: 1,
                angle_reg: 2,
            },
        ];
        let program = CompiledProgram {
            on_start: rotate.clone(),
            on_tick: rotate,
            ..Default::default()
        };
        let mut vm = ScriptVm::new();
        let mut started = false;
        let mut host = MockHost::default();

        for _ in 0..2 {
            execute_main_script_frame(&mut vm, &program, &mut started, false, false, &mut host);
        }

        assert_eq!(host.rotations, 3);
    }
}
