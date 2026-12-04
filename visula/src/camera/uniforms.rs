use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::mem::size_of;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CameraUniforms {
    pub view_matrix: Mat4,
    pub model_view_projection_matrix: Mat4,
    pub center: Vec3,
    pub dummy0: f32,
    pub view_vector: Vec3,
    pub dummy1: f32,
    pub position: Vec3,
    pub dummy2: f32,
    pub up: Vec3,
    pub dummy3: f32,
    pub inverse_view_projection_matrix: Mat4,
    pub screen_size: [f32; 2],
    pub dummy4: [f32; 2],
    pub projection_matrix: Mat4,
    pub inverse_projection_matrix: Mat4,
}

impl CameraUniforms {
    /// Uniforms for a camera at `eye` looking at `center`,
    /// with `projection_matrix` for a target of `screen_size` pixels.
    pub fn look_at(
        eye: Vec3,
        center: Vec3,
        up: Vec3,
        projection_matrix: Mat4,
        screen_size: [f32; 2],
    ) -> CameraUniforms {
        let view_matrix = Mat4::look_at_rh(eye, center, up);
        let model_view_projection_matrix = projection_matrix * view_matrix;
        CameraUniforms {
            view_matrix,
            model_view_projection_matrix,
            center,
            dummy0: 0.0,
            view_vector: center - eye,
            dummy1: 0.0,
            position: eye,
            dummy2: 0.0,
            up,
            dummy3: 0.0,
            inverse_view_projection_matrix: model_view_projection_matrix.inverse(),
            screen_size,
            dummy4: [0.0; 2],
            projection_matrix,
            inverse_projection_matrix: projection_matrix.inverse(),
        }
    }
}

unsafe impl Pod for CameraUniforms {}
unsafe impl Zeroable for CameraUniforms {}

impl AsRef<[f32; size_of::<CameraUniforms>() / size_of::<f32>()]> for CameraUniforms {
    #[inline]
    fn as_ref(&self) -> &[f32; size_of::<CameraUniforms>() / size_of::<f32>()] {
        unsafe {
            &*(self as *const CameraUniforms
                as *const [f32; size_of::<CameraUniforms>() / size_of::<f32>()])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec4;

    #[test]
    fn look_at_puts_the_center_in_the_middle_of_the_screen() {
        let eye = Vec3::new(3.0, 4.0, 5.0);
        let projection = Mat4::perspective_rh(0.8, 1.5, 0.1, 100.0);
        let uniforms =
            CameraUniforms::look_at(eye, Vec3::ZERO, Vec3::Y, projection, [300.0, 200.0]);
        let clip = uniforms.model_view_projection_matrix * Vec4::new(0.0, 0.0, 0.0, 1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 1e-5 && ndc.y.abs() < 1e-5, "{}", ndc);
        assert_eq!(uniforms.view_vector, -eye);
        assert_eq!(uniforms.position, eye);
    }
}
