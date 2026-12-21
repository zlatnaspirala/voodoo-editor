//! Shared cinematic camera path playback for editor previews and standalone runtimes.

use glam::Vec3;
use crate::project::{CameraPathInterpolation, CameraPathLoopMode, SavedCinematicPath};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinematicCameraPose {
    pub position: Vec3,
    pub look_at: Vec3,
    pub fov_deg: f32,
}

/// Allocation-free playback state. The project owns path assets; this state only
/// borrows their stable IDs during control and samples one pose per frame.
#[derive(Debug, Clone, Default)]
pub struct RuntimeCinematicPlayback {
    active_path_id: Option<u64>,
    elapsed_sec: f32,
    playing: bool,
}

impl RuntimeCinematicPlayback {
    pub fn active_path_id(&self) -> Option<u64> { self.active_path_id }
    pub fn is_playing(&self) -> bool { self.playing }

    pub fn control(&mut self, paths: &[SavedCinematicPath], path_id: u64, action: &str) -> bool {
        let action = action.trim().to_ascii_lowercase();
        if action == "stop" {
            if self.active_path_id == Some(path_id) || path_id == 0 {
                self.playing = false;
                self.elapsed_sec = 0.0;
            }
            return true;
        }
        let Some(asset) = paths.iter().find(|asset| asset.id == path_id) else {
            return false;
        };
        match action.as_str() {
            "set" | "select" => {
                self.active_path_id = Some(path_id);
                self.elapsed_sec = 0.0;
                self.playing = false;
            }
            "play" => {
                if asset.path.keyframes.len() < 2 { return false; }
                self.active_path_id = Some(path_id);
                self.elapsed_sec = 0.0;
                self.playing = true;
            }
            "pause" => self.playing = false,
            "resume" => {
                if self.active_path_id == Some(path_id) && asset.path.keyframes.len() >= 2 {
                    self.playing = true;
                }
            }
            _ => return false,
        }
        true
    }

    pub fn update(&mut self, paths: &[SavedCinematicPath], dt: f32) -> Option<CinematicCameraPose> {
        if !self.playing { return None; }
        let id = self.active_path_id?;
        let path = &paths.iter().find(|asset| asset.id == id)?.path;
        let keys = &path.keyframes;
        if keys.len() < 2 { self.playing = false; return None; }
        let duration = path.duration_sec.max(0.01);
        if self.playing { self.elapsed_sec += dt.max(0.0); }
        let mut progress = self.elapsed_sec / duration;
        match path.loop_mode {
            CameraPathLoopMode::Once => {
                progress = progress.clamp(0.0, 1.0);
                if self.elapsed_sec >= duration { self.playing = false; }
            }
            CameraPathLoopMode::Loop => progress = progress.rem_euclid(1.0),
            CameraPathLoopMode::PingPong => {
                let cycle = progress.floor() as i64;
                let local = progress.fract();
                progress = if cycle.rem_euclid(2) == 0 { local } else { 1.0 - local };
            }
        }
        let segment = progress * (keys.len() - 1) as f32;
        let index = (segment.floor() as usize).min(keys.len() - 2);
        let t = (segment - index as f32).clamp(0.0, 1.0);
        let key = |i: usize| &keys[i.min(keys.len() - 1)];
        let p0 = Vec3::from_array(key(index.saturating_sub(1)).position);
        let p1 = Vec3::from_array(key(index).position);
        let p2 = Vec3::from_array(key(index + 1).position);
        let p3 = Vec3::from_array(key(index + 2).position);
        let l0 = Vec3::from_array(key(index.saturating_sub(1)).look_at);
        let l1 = Vec3::from_array(key(index).look_at);
        let l2 = Vec3::from_array(key(index + 1).look_at);
        let l3 = Vec3::from_array(key(index + 2).look_at);
        let sample = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| match path.interpolation {
            CameraPathInterpolation::Linear => b.lerp(c, t),
            CameraPathInterpolation::CatmullRom => catmull_rom(a, b, c, d, t),
        };
        let fov0 = key(index).fov_deg;
        let fov1 = key(index + 1).fov_deg;
        Some(CinematicCameraPose {
            position: sample(p0, p1, p2, p3),
            look_at: sample(l0, l1, l2, l3),
            fov_deg: (fov0 + (fov1 - fov0) * t).clamp(10.0, 120.0),
        })
    }
}

fn catmull_rom(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1) + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}
