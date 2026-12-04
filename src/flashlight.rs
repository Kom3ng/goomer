use crate::config::Config;

/// Smooth spotlight/flashlight animation state.
#[derive(Debug, Clone)]
pub struct Flashlight {
    /// Whether the flashlight effect is currently enabled.
    pub enabled: bool,
    /// Current darkened background shadow intensity (`0.0..=config.flashlight_shadow`).
    pub shadow: f32,
    /// Current spotlight radius in logical pixels.
    pub radius: f32,
    /// Momentum for smooth radius adjustments.
    pub delta_radius: f32,
}

impl Flashlight {
    const MIN_RADIUS: f32 = 30.0;
    const MAX_RADIUS: f32 = 2000.0;

    /// Initializes the flashlight from configuration defaults.
    pub fn from_config(config: &Config) -> Self {
        Self {
            enabled: false,
            shadow: 0.0,
            radius: config.flashlight_radius.clamp(Self::MIN_RADIUS, Self::MAX_RADIUS),
            delta_radius: 0.0,
        }
    }

    /// Toggles flashlight mode on/off.
    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
    }

    /// Applies a scroll impulse to adjust the spotlight radius smoothly.
    pub fn adjust_radius(&mut self, amount: f32) {
        self.delta_radius += amount * 180.0;
    }

    /// Resets radius to the configured default while keeping current toggle/fade cleanly aligned.
    pub fn reset(&mut self, config: &Config) {
        self.radius = config.flashlight_radius.clamp(Self::MIN_RADIUS, Self::MAX_RADIUS);
        self.delta_radius = 0.0;
        if !self.enabled {
            self.shadow = 0.0;
        } else {
            self.shadow = config.flashlight_shadow;
        }
    }

    /// Advances flashlight opacity fade and radius momentum by `dt` seconds.
    pub fn update(&mut self, dt: f32, config: &Config) {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return;
        }

        let target_shadow = if self.enabled {
            config.flashlight_shadow
        } else {
            0.0
        };
        let fade_alpha = 1.0 - (-12.0 * dt).exp();
        self.shadow += (target_shadow - self.shadow) * fade_alpha;
        if (target_shadow - self.shadow).abs() < 1e-3 {
            self.shadow = target_shadow;
        }

        if self.delta_radius.abs() > 0.5 {
            let next_radius = self.radius + self.delta_radius * dt;
            let clamped = next_radius.clamp(Self::MIN_RADIUS, Self::MAX_RADIUS);
            self.radius = clamped;
            if (clamped - next_radius).abs() > 1e-3 {
                self.delta_radius = 0.0;
            } else {
                self.delta_radius *= (-10.0 * dt).exp();
                if self.delta_radius.abs() <= 0.5 {
                    self.delta_radius = 0.0;
                }
            }
        }
    }

    /// Returns true while shadow fade or radius adjustment is animating.
    pub fn is_animating(&self, config: &Config) -> bool {
        let target = if self.enabled {
            config.flashlight_shadow
        } else {
            0.0
        };
        (target - self.shadow).abs() >= 1e-3 || self.delta_radius.abs() > 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_in_and_out_smoothly_to_idle() {
        let cfg = Config::default();
        let mut fl = Flashlight::from_config(&cfg);
        assert!(!fl.is_animating(&cfg));

        fl.toggle();
        assert!(fl.is_animating(&cfg));
        for _ in 0..120 {
            fl.update(0.016, &cfg);
        }
        assert!((fl.shadow - cfg.flashlight_shadow).abs() < 1e-3);
        assert!(!fl.is_animating(&cfg));

        fl.toggle();
        assert!(fl.is_animating(&cfg));
        for _ in 0..120 {
            fl.update(0.016, &cfg);
        }
        assert_eq!(fl.shadow, 0.0);
        assert!(!fl.is_animating(&cfg));
    }

    #[test]
    fn radius_adjusts_and_clamps() {
        let cfg = Config::default();
        let mut fl = Flashlight::from_config(&cfg);

        fl.adjust_radius(100.0);
        assert!(fl.is_animating(&cfg));
        for _ in 0..120 {
            fl.update(0.016, &cfg);
        }
        assert_eq!(fl.radius, 2000.0);
        assert!(!fl.is_animating(&cfg));

        fl.adjust_radius(-200.0);
        for _ in 0..120 {
            fl.update(0.016, &cfg);
        }
        assert_eq!(fl.radius, 30.0);
        assert!(!fl.is_animating(&cfg));

        fl.reset(&cfg);
        assert_eq!(fl.radius, cfg.flashlight_radius);
    }
}
