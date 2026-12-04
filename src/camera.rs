use crate::config::Config;
use std::time::Instant;

/// Smooth physics-based 2D camera supporting zoom-to-cursor, drag inertia, and horizontal mirroring.
#[derive(Debug, Clone)]
pub struct Camera {
    /// Offset from the center of the captured image, in image pixels.
    pub position: [f32; 2],
    /// Pan velocity in image pixels per second.
    pub velocity: [f32; 2],
    /// Logical zoom multiplier relative to the fit-to-window base scale.
    pub scale: f32,
    /// Exponential zoom velocity (`d(ln scale)/dt`).
    pub delta_scale: f32,
    /// Zoom pivot in window physical pixels (top-left origin).
    pub scale_pivot: [f32; 2],
    /// Whether the image is horizontally mirrored.
    pub mirrored: bool,
    /// Whether the user is currently dragging with the mouse.
    pub dragging: bool,
    last_drag_pos: [f32; 2],
    last_drag_time: Option<Instant>,
}

impl Default for Camera {
    fn default() -> Self {
        Self::new()
    }
}

impl Camera {
    /// Creates a new camera centered on the image at 1.0x scale.
    pub fn new() -> Self {
        Self {
            position: [0.0, 0.0],
            velocity: [0.0, 0.0],
            scale: 1.0,
            delta_scale: 0.0,
            scale_pivot: [0.0, 0.0],
            mirrored: false,
            dragging: false,
            last_drag_pos: [0.0, 0.0],
            last_drag_time: None,
        }
    }

    /// Computes the base scale that fits `img_size` inside `win_size`.
    pub fn base_scale(win_size: [f32; 2], img_size: [f32; 2]) -> f32 {
        if win_size[0] > 0.0 && win_size[1] > 0.0 && img_size[0] > 0.0 && img_size[1] > 0.0 {
            (win_size[0] / img_size[0]).min(win_size[1] / img_size[1])
        } else {
            1.0
        }
    }

    /// Effective screen-pixels-per-image-pixel ratio.
    pub fn effective_scale(&self, win_size: [f32; 2], img_size: [f32; 2]) -> f32 {
        Self::base_scale(win_size, img_size) * self.scale
    }

    /// Horizontal mirror sign (`-1.0` when mirrored, `1.0` otherwise).
    #[inline]
    pub fn mirror_sign(&self) -> f32 {
        if self.mirrored { -1.0 } else { 1.0 }
    }

    /// Applies an exponential zoom impulse around `pivot_px` (physical window coordinates).
    pub fn zoom_impulse(&mut self, amount: f32, pivot_px: [f32; 2], config: &Config) {
        self.scale_pivot = pivot_px;
        self.delta_scale += amount * config.scroll_speed;
    }

    /// Begins a mouse drag operation at `pos_px` (physical window coordinates).
    pub fn start_drag(&mut self, pos_px: [f32; 2], now: Instant) {
        self.dragging = true;
        self.velocity = [0.0, 0.0];
        self.last_drag_pos = pos_px;
        self.last_drag_time = Some(now);
    }

    /// Updates position and smoothed throw velocity while dragging.
    pub fn drag_to(
        &mut self,
        pos_px: [f32; 2],
        now: Instant,
        win_size: [f32; 2],
        img_size: [f32; 2],
    ) {
        if !self.dragging {
            return;
        }
        let dx = pos_px[0] - self.last_drag_pos[0];
        let dy = pos_px[1] - self.last_drag_pos[1];
        let eff = self.effective_scale(win_size, img_size).max(1e-4);
        let mirror_sign = self.mirror_sign();

        let delta_img_x = -dx * mirror_sign / eff;
        let delta_img_y = -dy / eff;
        self.position[0] += delta_img_x;
        self.position[1] += delta_img_y;

        if let Some(prev_t) = self.last_drag_time {
            let dt = now.duration_since(prev_t).as_secs_f32();
            if dt > 0.1 {
                // Ignore stale pauses before release so holding still doesn't cause a spurious throw.
                self.velocity = [0.0, 0.0];
            } else {
                let dt_clamped = dt.max(0.001);
                let inst_vx = delta_img_x / dt_clamped;
                let inst_vy = delta_img_y / dt_clamped;
                let alpha = 0.5;
                self.velocity[0] = self.velocity[0] * (1.0 - alpha) + inst_vx * alpha;
                self.velocity[1] = self.velocity[1] * (1.0 - alpha) + inst_vy * alpha;
            }
        }

        self.last_drag_pos = pos_px;
        self.last_drag_time = Some(now);
    }

    /// Ends the current mouse drag operation, preserving inertia velocity if recent.
    pub fn end_drag(&mut self, now: Instant) {
        if let Some(prev_t) = self.last_drag_time
            && now.duration_since(prev_t).as_secs_f32() > 0.08
        {
            self.velocity = [0.0, 0.0];
        }
        self.dragging = false;
        self.last_drag_time = None;
    }

    /// Applies a keyboard pan impulse (`dir_x`, `dir_y` typically in `-1.0..=1.0`).
    pub fn pan_impulse(&mut self, dir_x: f32, dir_y: f32, win_size: [f32; 2], img_size: [f32; 2]) {
        let eff = self.effective_scale(win_size, img_size).max(1e-4);
        let step_px = 450.0 / eff;
        self.velocity[0] += dir_x * self.mirror_sign() * step_px;
        self.velocity[1] += dir_y * step_px;
    }

    /// Toggles horizontal mirroring.
    pub fn toggle_mirror(&mut self) {
        self.mirrored = !self.mirrored;
    }

    /// Resets position, velocity, scale, and mirror state back to defaults.
    pub fn reset(&mut self) {
        self.position = [0.0, 0.0];
        self.velocity = [0.0, 0.0];
        self.scale = 1.0;
        self.delta_scale = 0.0;
        self.mirrored = false;
        self.dragging = false;
        self.last_drag_time = None;
    }

    /// Advances camera physics by `dt` seconds while preserving the world point under `scale_pivot`.
    pub fn update(&mut self, dt: f32, win_size: [f32; 2], img_size: [f32; 2], config: &Config) {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return;
        }

        if !self.dragging {
            self.position[0] += self.velocity[0] * dt;
            self.position[1] += self.velocity[1] * dt;

            let damp = (-config.drag_friction * dt).exp();
            self.velocity[0] *= damp;
            self.velocity[1] *= damp;

            if self.velocity[0].hypot(self.velocity[1]) < 0.5 {
                self.velocity = [0.0, 0.0];
            }
        }

        if self.delta_scale.abs() > 1e-4 {
            let base = Self::base_scale(win_size, img_size).max(1e-6);
            let s0 = (base * self.scale).max(1e-6);
            let raw_scale = self.scale * (self.delta_scale * dt).exp();
            let new_scale = raw_scale.clamp(config.min_scale, config.max_scale);
            let s1 = (base * new_scale).max(1e-6);

            let dx = (self.scale_pivot[0] - win_size[0] * 0.5) * self.mirror_sign();
            let dy = self.scale_pivot[1] - win_size[1] * 0.5;
            let inv_delta = (1.0 / s0) - (1.0 / s1);
            self.position[0] += dx * inv_delta;
            self.position[1] += dy * inv_delta;

            self.scale = new_scale;
            if (new_scale - raw_scale).abs() > 1e-6 {
                self.delta_scale = 0.0;
            } else {
                self.delta_scale *= (-config.scale_friction * dt).exp();
                if self.delta_scale.abs() <= 1e-4 {
                    self.delta_scale = 0.0;
                }
            }
        }
    }

    /// Maps a physical window coordinate to image pixel coordinates.
    #[cfg(test)]
    pub fn screen_to_image(
        &self,
        screen_px: [f32; 2],
        win_size: [f32; 2],
        img_size: [f32; 2],
    ) -> [f32; 2] {
        let eff = self.effective_scale(win_size, img_size).max(1e-6);
        let centered_x = (screen_px[0] - 0.5 * win_size[0]) * self.mirror_sign();
        let centered_y = screen_px[1] - 0.5 * win_size[1];
        [
            0.5 * img_size[0] + self.position[0] + centered_x / eff,
            0.5 * img_size[1] + self.position[1] + centered_y / eff,
        ]
    }

    /// Returns true while inertia or zoom animation is still active.
    pub fn is_animating(&self) -> bool {
        self.delta_scale.abs() > 1e-4
            || (!self.dragging && self.velocity[0].hypot(self.velocity[1]) >= 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn zoom_to_cursor_preserves_world_point_normal_and_mirrored() {
        let cfg = Config::default();
        let win = [1920.0, 1080.0];
        let img = [1920.0, 1080.0];
        let pivot = [1420.0, 310.0];

        for mirrored in [false, true] {
            let mut cam = Camera::new();
            cam.mirrored = mirrored;
            let before = cam.screen_to_image(pivot, win, img);
            cam.zoom_impulse(2.0, pivot, &cfg);
            for _ in 0..30 {
                cam.update(0.016, win, img, &cfg);
            }
            let after = cam.screen_to_image(pivot, win, img);
            assert!(
                (before[0] - after[0]).abs() < 1e-3 && (before[1] - after[1]).abs() < 1e-3,
                "mirrored={mirrored}: before={before:?}, after={after:?}"
            );
            assert!(cam.scale > 1.0);
        }
    }

    #[test]
    fn scale_clamps_to_min_and_max() {
        let cfg = Config::default();
        let win = [1280.0, 720.0];
        let img = [1280.0, 720.0];

        let mut cam = Camera::new();
        cam.zoom_impulse(100.0, [640.0, 360.0], &cfg);
        for _ in 0..200 {
            cam.update(0.016, win, img, &cfg);
        }
        assert!((cam.scale - cfg.max_scale).abs() < 1e-4);
        assert_eq!(cam.delta_scale, 0.0);

        cam.zoom_impulse(-100.0, [640.0, 360.0], &cfg);
        for _ in 0..200 {
            cam.update(0.016, win, img, &cfg);
        }
        assert!((cam.scale - cfg.min_scale).abs() < 1e-4);
        assert_eq!(cam.delta_scale, 0.0);
    }

    #[test]
    fn friction_decays_to_idle_and_reset_restores_defaults() {
        let cfg = Config::default();
        let win = [1280.0, 720.0];
        let img = [1280.0, 720.0];
        let mut cam = Camera::new();

        let t0 = Instant::now();
        cam.start_drag([100.0, 100.0], t0);
        cam.drag_to([200.0, 150.0], t0 + Duration::from_millis(16), win, img);
        cam.end_drag(t0 + Duration::from_millis(20));
        cam.zoom_impulse(1.0, [400.0, 300.0], &cfg);
        assert!(cam.is_animating());

        for _ in 0..400 {
            cam.update(0.016, win, img, &cfg);
        }
        assert!(!cam.is_animating());

        let pos_before = cam.position;
        cam.pan_impulse(1.0, -0.5, win, img);
        assert!(cam.is_animating());
        for _ in 0..200 {
            cam.update(0.016, win, img, &cfg);
        }
        assert!(cam.position[0] > pos_before[0]);
        assert!(cam.position[1] < pos_before[1]);

        cam.toggle_mirror();
        cam.reset();
        assert_eq!(cam.position, [0.0, 0.0]);
        assert_eq!(cam.velocity, [0.0, 0.0]);
        assert_eq!(cam.scale, 1.0);
        assert_eq!(cam.delta_scale, 0.0);
        assert!(!cam.mirrored);
        assert!(!cam.dragging);
    }
}
