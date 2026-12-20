//! Shared skeletal-animation playback state for native and web game runtimes.

use voodoo_core::{EntityId, TransformPool};
use voodoo_gltf::AnimationClip;

/// Runtime-owned playback instance for one imported animation clip.
pub struct RuntimeAnimation {
    clip: AnimationClip,
    node_entities: Vec<EntityId>,
    looping: bool,
    started_at: f32,
    speed: f32,
    paused_elapsed: f32,
    playing: bool,
    paused: bool,
}

impl RuntimeAnimation {
    pub fn new(clip: AnimationClip, node_entities: Vec<EntityId>) -> Self {
        Self {
            clip,
            node_entities,
            looping: true,
            started_at: 0.0,
            speed: 1.0,
            paused_elapsed: 0.0,
            playing: false,
            paused: false,
        }
    }

    fn elapsed_at(&self, now: f32) -> f32 {
        self.paused_elapsed + (now - self.started_at).max(0.0) * self.speed
    }

    fn sample(&self, elapsed: f32, transforms: &mut TransformPool) {
        self.clip.sample_with_looping(
            elapsed,
            transforms,
            &self.node_entities,
            self.looping,
        );
    }

    /// Apply a visual-script playback command. Repeated Play calls while already
    /// playing update speed/looping without restarting the clip (safe on OnTick).
    pub fn control(
        &mut self,
        clip_name: &str,
        action: &str,
        speed: f32,
        looping: bool,
        start_position: f32,
        now: f32,
        script_entity: Option<EntityId>,
        transforms: &mut TransformPool,
    ) {
        let requested = clip_name.trim();
        if !requested.is_empty()
            && requested != "*"
            && !self.clip.name.eq_ignore_ascii_case(requested)
        {
            return;
        }
        if let Some(owner) = script_entity {
            if !self.node_entities.contains(&owner) {
                return;
            }
        }

        let action = action.trim();
        let next_speed = if speed.is_finite() {
            speed.abs().max(0.01)
        } else {
            1.0
        };

        if action.eq_ignore_ascii_case("Play") {
            if self.playing {
                self.paused_elapsed = self.elapsed_at(now);
            } else {
                self.paused_elapsed =
                    self.clip.duration_sec.max(0.0) * start_position.clamp(0.0, 1.0);
            }
            self.started_at = now;
            self.speed = next_speed;
            self.looping = looping;
            self.playing = true;
            self.paused = false;
        } else if action.eq_ignore_ascii_case("Pause") {
            if self.playing {
                self.paused_elapsed = self.elapsed_at(now);
                self.playing = false;
                self.paused = true;
                self.sample(self.paused_elapsed, transforms);
            }
        } else if action.eq_ignore_ascii_case("Resume") {
            if self.paused {
                self.started_at = now;
                self.speed = next_speed;
                self.looping = looping;
                self.playing = true;
                self.paused = false;
            }
        } else if action.eq_ignore_ascii_case("Stop") {
            self.playing = false;
            self.paused = false;
            self.paused_elapsed = 0.0;
            self.sample(0.0, transforms);
        } else {
            log::warn!("[RuntimeAnimation] Unknown animation action '{action}'");
        }
    }

    /// Sample active playback once per frame. No allocations are performed here.
    pub fn update(&mut self, now: f32, transforms: &mut TransformPool) {
        if !self.playing {
            return;
        }
        let elapsed = self.elapsed_at(now);
        self.sample(elapsed, transforms);
        if !self.looping && elapsed >= self.clip.duration_sec {
            self.paused_elapsed = self.clip.duration_sec.max(0.0);
            self.playing = false;
            self.paused = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use voodoo_gltf::{AnimationChannel, AnimationValues};

    fn test_clip() -> AnimationClip {
        AnimationClip {
            name: "Walk".into(),
            duration_sec: 2.0,
            channels: vec![AnimationChannel {
                node_index: 0,
                timestamps: vec![0.0, 2.0],
                values: AnimationValues::Translations(vec![Vec3::ZERO, Vec3::X * 2.0]),
            }],
        }
    }

    #[test]
    fn play_pause_resume_and_stop_preserve_expected_time() {
        let mut transforms = TransformPool::new();
        let entity = voodoo_core::Scene::new().entities.keys().next().unwrap_or_else(|| {
            // Use a real entity ID without depending on scene construction details.
            let mut scene = voodoo_core::Scene::new();
            scene.spawn_entity("Animated", Default::default(), None)
        });
        // The pool is populated independently so the test exercises clip sampling.
        transforms.insert(entity, Default::default());
        let mut animation = RuntimeAnimation::new(test_clip(), vec![entity]);

        animation.control("Walk", "Play", 1.0, false, 0.0, 0.0, None, &mut transforms);
        animation.update(0.5, &mut transforms);
        assert!((transforms.local(entity).unwrap().translation.x - 0.5).abs() < 1e-4);

        animation.control("Walk", "Pause", 1.0, false, 0.0, 0.5, None, &mut transforms);
        animation.update(1.0, &mut transforms);
        assert!((transforms.local(entity).unwrap().translation.x - 0.5).abs() < 1e-4);

        animation.control("Walk", "Resume", 1.0, false, 0.0, 1.0, None, &mut transforms);
        animation.update(1.5, &mut transforms);
        assert!((transforms.local(entity).unwrap().translation.x - 1.0).abs() < 1e-4);

        animation.control("Walk", "Stop", 1.0, false, 0.0, 1.5, None, &mut transforms);
        assert!(transforms.local(entity).unwrap().translation.abs_diff_eq(Vec3::ZERO, 1e-4));
    }

    #[test]
    fn play_on_every_tick_does_not_restart_active_clip() {
        let mut scene = voodoo_core::Scene::new();
        let entity = scene.spawn_entity("Animated", Default::default(), None);
        let mut animation = RuntimeAnimation::new(test_clip(), vec![entity]);

        animation.control("Walk", "Play", 1.0, false, 0.0, 0.0, None, &mut scene.transforms);
        animation.control("Walk", "Play", 1.0, false, 0.0, 0.5, None, &mut scene.transforms);
        animation.update(1.0, &mut scene.transforms);
        assert!((scene.transforms.local(entity).unwrap().translation.x - 1.0).abs() < 1e-4);
    }
}
