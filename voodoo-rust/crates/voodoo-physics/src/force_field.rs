//! Backend-neutral force-field settings and spatial evaluation.
//!
//! Force fields produce impulses rather than depending on a specific physics
//! backend. Jolt and lightweight/custom movers can consume the same result.

use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForceFieldFalloff {
    Constant,
    Linear,
    Quadratic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForceFieldKind {
    /// Pushes away from (or pulls toward, for negative strength) the field origin.
    Radial,
    /// Applies the configured direction throughout the field volume.
    Directional,
}

/// Compact shared settings for explosion, wind, suction and other force fields.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ForceFieldSettings {
    pub kind: ForceFieldKind,
    pub radius: f32,
    /// Signed impulse magnitude at full influence. Negative values attract.
    pub strength: f32,
    /// Additional world-up component, useful for explosion lift.
    pub upward_bias: f32,
    pub falloff: ForceFieldFalloff,
    /// Used only by directional fields.
    pub direction: Vec3,
}

impl Default for ForceFieldSettings {
    fn default() -> Self {
        Self {
            kind: ForceFieldKind::Radial,
            radius: 5.0,
            strength: 10.0,
            upward_bias: 0.15,
            falloff: ForceFieldFalloff::Quadratic,
            direction: Vec3::Y,
        }
    }
}

impl ForceFieldSettings {
    /// Evaluate the impulse applied at a world-space point.
    /// Invalid settings and points outside the radius safely produce no impulse.
    pub fn impulse_at(self, origin: Vec3, point: Vec3) -> Vec3 {
        if !origin.is_finite()
            || !point.is_finite()
            || !self.radius.is_finite()
            || self.radius <= 0.0
            || !self.strength.is_finite()
            || !self.upward_bias.is_finite()
            || !self.direction.is_finite()
        {
            return Vec3::ZERO;
        }

        let offset = point - origin;
        let distance = offset.length();
        if !distance.is_finite() || distance > self.radius {
            return Vec3::ZERO;
        }

        let normalized_distance = (distance / self.radius).clamp(0.0, 1.0);
        let influence = match self.falloff {
            ForceFieldFalloff::Constant => 1.0,
            ForceFieldFalloff::Linear => 1.0 - normalized_distance,
            ForceFieldFalloff::Quadratic => (1.0 - normalized_distance).powi(2),
        };

        let direction = match self.kind {
            ForceFieldKind::Radial => {
                let radial = if distance > 1.0e-5 { offset / distance } else { Vec3::Y };
                (radial + Vec3::Y * self.upward_bias.max(0.0)).normalize_or_zero()
            }
            ForceFieldKind::Directional => {
                (self.direction.normalize_or_zero()
                    + Vec3::Y * self.upward_bias.max(0.0)).normalize_or_zero()
            }
        };

        direction * (self.strength * influence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadratic_radial_field_has_zero_influence_at_radius() {
        let field = ForceFieldSettings { radius: 4.0, strength: 12.0, upward_bias: 0.0, ..Default::default() };
        assert!((field.impulse_at(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0)).x - 3.0).abs() < 1.0e-5);
        assert_eq!(field.impulse_at(Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0)), Vec3::ZERO);
        assert_eq!(field.impulse_at(Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0)), Vec3::ZERO);
    }

    #[test]
    fn negative_strength_turns_radial_field_into_attraction() {
        let field = ForceFieldSettings { strength: -5.0, upward_bias: 0.0, ..Default::default() };
        let impulse = field.impulse_at(Vec3::ZERO, Vec3::X);
        assert!(impulse.x < 0.0);
    }

    #[test]
    fn directional_field_uses_configured_direction() {
        let field = ForceFieldSettings {
            kind: ForceFieldKind::Directional,
            direction: Vec3::X,
            strength: 3.0,
            upward_bias: 0.0,
            falloff: ForceFieldFalloff::Constant,
            ..Default::default()
        };
        assert_eq!(field.impulse_at(Vec3::ZERO, Vec3::Y), Vec3::X * 3.0);
    }

    #[test]
    fn invalid_settings_produce_no_impulse() {
        let field = ForceFieldSettings { radius: f32::NAN, ..Default::default() };
        assert_eq!(field.impulse_at(Vec3::ZERO, Vec3::ZERO), Vec3::ZERO);
    }
}
