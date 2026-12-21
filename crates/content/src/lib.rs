//! Data-driven configuration defaults and item catalog for EYDORA.

pub mod goods;
pub mod items;

use eydora_core::PerformanceProfile;

#[derive(Debug, Clone)]
pub struct GraphicsProfileConfig {
    pub profile: PerformanceProfile,
    pub target_fps: u32,
    pub shadows_enabled: bool,
    pub lod_enabled: bool,
    pub lod_switch_distance: f32,
    pub default_window_width: f32,
    pub default_window_height: f32,
}

impl GraphicsProfileConfig {
    /// Default Low-End First preset matching 07_PERFORMANCE/GRAPHICS_TARGETS.json (Survival).
    pub fn survival_default() -> Self {
        Self {
            profile: PerformanceProfile::Survival,
            target_fps: 30,
            shadows_enabled: false,
            lod_enabled: true,
            lod_switch_distance: 18.0,
            default_window_width: 1280.0,
            default_window_height: 720.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survival_profile_disables_shadows_and_targets_30_fps() {
        let cfg = GraphicsProfileConfig::survival_default();
        assert_eq!(cfg.profile, PerformanceProfile::Survival);
        assert_eq!(cfg.target_fps, 30);
        assert!(!cfg.shadows_enabled);
        assert!(cfg.lod_enabled);
    }
}
