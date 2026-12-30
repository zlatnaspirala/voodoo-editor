//! Shared touch controls for standalone game runtimes.
//!
//! Platform adapters feed screen-space touch events into this type. Keeping
//! finger ownership and axis mapping here makes native and browser adapters
//! share the same movement/look behavior without depending on a windowing API.

const JOYSTICK_RADIUS: f32 = 92.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeTouchPhase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RuntimeTouchControls {
    movement_finger: Option<u64>,
    movement_origin: [f32; 2],
    movement_axes: [f32; 2],
    look_finger: Option<u64>,
    look_position: [f32; 2],
    look_delta: [f32; 2],
}

impl RuntimeTouchControls {
    /// Assign one finger to movement or look based on its starting screen half.
    pub fn begin(&mut self, finger: u64, position: [f32; 2], screen_width: f32) {
        if position[0] < screen_width * 0.5 {
            if self.movement_finger.is_none() {
                self.movement_finger = Some(finger);
                self.movement_origin = position;
                self.movement_axes = [0.0; 2];
            }
        } else if self.look_finger.is_none() {
            self.look_finger = Some(finger);
            self.look_position = position;
        }
    }

    /// Update a tracked finger. The return value is relative camera-look motion in pixels.
    pub fn moved(&mut self, finger: u64, position: [f32; 2]) -> [f32; 2] {
        if self.movement_finger == Some(finger) {
            let dx = position[0] - self.movement_origin[0];
            let dy = position[1] - self.movement_origin[1];
            self.movement_axes = [
                (dx / JOYSTICK_RADIUS).clamp(-1.0, 1.0),
                (-dy / JOYSTICK_RADIUS).clamp(-1.0, 1.0),
            ];
            [0.0; 2]
        } else if self.look_finger == Some(finger) {
            let delta = [
                position[0] - self.look_position[0],
                position[1] - self.look_position[1],
            ];
            self.look_position = position;
            self.look_delta[0] += delta[0];
            self.look_delta[1] += delta[1];
            delta
        } else {
            [0.0; 2]
        }
    }

    pub fn end(&mut self, finger: u64) {
        if self.movement_finger == Some(finger) {
            self.movement_finger = None;
            self.movement_axes = [0.0; 2];
        }
        if self.look_finger == Some(finger) {
            self.look_finger = None;
            self.look_delta = [0.0; 2];
        }
    }

    /// Drop all contacts after focus loss so a stale finger cannot keep moving the player.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn movement_axes(&self) -> [f32; 2] {
        self.movement_axes
    }

    pub fn take_look_delta(&mut self) -> [f32; 2] {
        let delta = self.look_delta;
        self.look_delta = [0.0; 2];
        delta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_finger_maps_to_clamped_movement_axes() {
        let mut input = RuntimeTouchControls::default();
        input.begin(1, [80.0, 200.0], 800.0);
        input.moved(1, [172.0, 108.0]);
        assert_eq!(input.movement_axes(), [1.0, 1.0]);
        input.end(1);
        assert_eq!(input.movement_axes(), [0.0, 0.0]);
    }

    #[test]
    fn right_finger_reports_relative_look_delta() {
        let mut input = RuntimeTouchControls::default();
        input.begin(7, [600.0, 200.0], 800.0);
        assert_eq!(input.moved(7, [612.0, 194.0]), [12.0, -6.0]);
        assert_eq!(input.take_look_delta(), [12.0, -6.0]);
        assert_eq!(input.take_look_delta(), [0.0, 0.0]);
    }

    #[test]
    fn unrelated_finger_cannot_steal_an_active_control() {
        let mut input = RuntimeTouchControls::default();
        input.begin(1, [40.0, 40.0], 800.0);
        input.begin(2, [700.0, 40.0], 800.0);
        input.begin(3, [700.0, 40.0], 800.0);
        assert_eq!(input.moved(3, [740.0, 40.0]), [0.0, 0.0]);
        assert_eq!(input.moved(2, [710.0, 40.0]), [10.0, 0.0]);
    }
}
