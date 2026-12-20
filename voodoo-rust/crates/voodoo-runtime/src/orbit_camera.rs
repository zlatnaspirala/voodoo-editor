//! Shared orbit-camera controller for native and Web runtimes.
use glam::Vec3;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitCameraController { target: Vec3, distance: f32, yaw: f32, pitch: f32 }
impl OrbitCameraController {
 pub const MIN_DISTANCE:f32=0.25; pub const MAX_DISTANCE:f32=10_000.0;
 const SENSITIVITY:f32=0.005; const PITCH_LIMIT:f32=1.52;
 pub fn new(target:Vec3,distance:f32,yaw:f32,pitch:f32)->Self{Self{target:if target.is_finite(){target}else{Vec3::ZERO},distance:if distance.is_finite(){distance.clamp(Self::MIN_DISTANCE,Self::MAX_DISTANCE)}else{10.0},yaw:if yaw.is_finite(){yaw}else{0.0},pitch:if pitch.is_finite(){pitch.clamp(-Self::PITCH_LIMIT,Self::PITCH_LIMIT)}else{0.0}}}
 pub fn target(&self)->Vec3{self.target}
 pub fn distance(&self)->f32{self.distance}
 pub fn forward(&self)->Vec3{Vec3::new(self.pitch.cos()*self.yaw.sin(),self.pitch.sin(),self.pitch.cos()*self.yaw.cos()).normalize_or_zero()}
 pub fn position(&self)->Vec3{self.target-self.forward()*self.distance}
 pub fn rotate(&mut self,dx:f32,dy:f32){if dx.is_finite()&&dy.is_finite(){self.yaw-=dx*Self::SENSITIVITY;self.pitch=(self.pitch-dy*Self::SENSITIVITY).clamp(-Self::PITCH_LIMIT,Self::PITCH_LIMIT)}}
 pub fn zoom(&mut self,amount:f32){if amount.is_finite(){self.distance=(self.distance-amount).clamp(Self::MIN_DISTANCE,Self::MAX_DISTANCE)}}
 pub fn pan(&mut self,horizontal:f32,vertical:f32,forward:f32){if !horizontal.is_finite()||!vertical.is_finite()||!forward.is_finite(){return}let flat=Vec3::new(self.yaw.sin(),0.0,self.yaw.cos()).normalize_or_zero();let right=flat.cross(Vec3::Y).normalize_or_zero();self.target+=right*horizontal+Vec3::Y*vertical+flat*forward}
}
#[cfg(test)] mod tests{use super::*;#[test]fn saved_transform(){let t=Vec3::new(2.0,3.0,4.0);let o=OrbitCameraController::new(t,8.0,0.0,0.0);assert_eq!(o.position(),Vec3::new(2.0,3.0,-4.0));assert_eq!(o.forward(),Vec3::Z)}#[test]fn rotation_preserves_radius(){let mut o=OrbitCameraController::new(Vec3::ZERO,5.0,0.0,0.0);o.rotate(100.0,-40.0);assert!((o.position().distance(o.target())-5.0).abs()<1e-4)}#[test]fn zoom_clamps(){let mut o=OrbitCameraController::new(Vec3::ZERO,5.0,0.0,0.0);o.zoom(100.0);assert_eq!(o.distance(),OrbitCameraController::MIN_DISTANCE);o.zoom(-100000.0);assert_eq!(o.distance(),OrbitCameraController::MAX_DISTANCE)}#[test]fn pan_preserves_radius(){let mut o=OrbitCameraController::new(Vec3::ZERO,7.0,0.0,0.0);o.pan(2.0,3.0,4.0);assert_eq!(o.target(),Vec3::new(2.0,3.0,4.0));assert!((o.position().distance(o.target())-7.0).abs()<1e-4)}}