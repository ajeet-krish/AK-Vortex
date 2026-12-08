use glam::{Mat4, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraPreset {
    Front,
    Top,
    Right,
    Iso,
    Fit,
}

#[derive(Debug, Clone)]
pub struct OrbitCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    pub pan_offset: [f32; 2],
    pub zoom_2d: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            distance: 3.0,
            target: Vec3::ZERO,
            pan_offset: [0.0, 0.0],
            zoom_2d: 1.0,
        }
    }
}

impl OrbitCamera {
    pub fn apply_preset(&mut self, preset: CameraPreset) {
        match preset {
            CameraPreset::Front => {
                self.yaw = 0.0;
                self.pitch = 0.0;
                self.pan_offset = [0.0, 0.0];
                self.zoom_2d = 1.0;
            }
            CameraPreset::Top => {
                self.yaw = 0.0;
                self.pitch = 1.45;
                self.pan_offset = [0.0, 0.0];
            }
            CameraPreset::Right => {
                self.yaw = std::f32::consts::FRAC_PI_2;
                self.pitch = 0.0;
                self.pan_offset = [0.0, 0.0];
            }
            CameraPreset::Iso => {
                self.yaw = 0.65;
                self.pitch = 0.45;
                self.pan_offset = [0.0, 0.0];
            }
            CameraPreset::Fit => {
                *self = Self::default();
            }
        }
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * 0.01;
        self.pitch = (self.pitch + dy * 0.01).clamp(-1.5, 1.5);
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.pan_offset[0] += dx;
        self.pan_offset[1] += dy;
    }

    pub fn zoom(&mut self, factor: f32) {
        self.zoom_2d = (self.zoom_2d * factor).clamp(0.35, 6.0);
        self.distance = (self.distance / factor).clamp(0.5, 25.0);
    }

    pub fn view_proj_matrix(&self, aspect: f32) -> Mat4 {
        let eye_x = self.distance * self.pitch.cos() * self.yaw.sin();
        let eye_y = self.distance * self.pitch.sin();
        let eye_z = self.distance * self.pitch.cos() * self.yaw.cos();
        let view = Mat4::look_at_rh(
            self.target + Vec3::new(eye_x, eye_y, eye_z),
            self.target,
            Vec3::Y,
        );
        let proj = Mat4::perspective_rh(45.0_f32.to_radians(), aspect.max(0.1), 0.05, 100.0);
        proj * view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_presets_and_zoom_stay_finite() {
        let mut cam = OrbitCamera::default();
        cam.apply_preset(CameraPreset::Iso);
        assert!(cam.yaw > 0.0);
        cam.zoom(100.0);
        assert!(cam.zoom_2d <= 6.0);
        let mat = cam.view_proj_matrix(16.0 / 9.0);
        assert!(mat.is_finite());
    }
}
