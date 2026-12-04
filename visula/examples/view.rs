use visula::camera::uniforms::CameraUniforms;
use visula::glam::{Mat4, Vec3};
use visula::post_process::config::{PostProcessConfig, SkyConfig, SkyMode};
use visula::{
    egui, srgb, wgpu, DirectionalLight, Expression, RenderData, Renderable, RenderingDescriptor,
    Scene, ShadowRenderData, SphereGeometry, SphereMaterial, Spheres, View, ViewDescriptor,
};

const INSET_WIDTH: u32 = 360;
const INSET_HEIGHT: u32 = 240;
const INSET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Ring {
    spheres: Spheres,
}

impl Ring {
    fn new(
        application: &visula::Application,
        descriptor: &RenderingDescriptor,
        count: usize,
        radius: f32,
        color: Vec3,
    ) -> Ring {
        let positions: Vec<Vec3> = (0..count)
            .map(|index| {
                let angle = index as f32 / count as f32 * std::f32::consts::TAU;
                Vec3::new(radius * angle.cos(), 0.0, radius * angle.sin())
            })
            .collect();
        let spheres = Spheres::new(
            descriptor,
            &SphereGeometry {
                position: application.instances(&positions),
                radius: 2.0.into(),
                color: color.into(),
            },
            &SphereMaterial {
                color: Expression::InputColor,
            },
        )
        .unwrap();
        Ring { spheres }
    }
}

impl Scene for Ring {
    fn render(&mut self, data: &mut RenderData) {
        self.spheres.render(data);
    }

    fn render_shadow(&mut self, data: &mut ShadowRenderData) {
        self.spheres.render_shadow(data);
    }

    fn clear_color(&self) -> wgpu::Color {
        let ground = srgb(0xEFF1F5);
        wgpu::Color {
            r: ground.x as f64,
            g: ground.y as f64,
            b: ground.z as f64,
            a: 1.0,
        }
    }
}

struct Inset {
    view: View,
    light: DirectionalLight,
    ring: Ring,
    output: wgpu::TextureView,
    texture_id: egui::TextureId,
}

impl Inset {
    fn new(application: &mut visula::Application) -> Inset {
        let device = &application.device;
        let view = View::new(
            device,
            &application.queue,
            ViewDescriptor {
                width: INSET_WIDTH,
                height: INSET_HEIGHT,
                output_format: INSET_FORMAT,
                sample_count: application.view.sample_count(),
                post_process: PostProcessConfig {
                    sky: SkyConfig { mode: SkyMode::Off },
                    ..PostProcessConfig::default()
                },
            },
        );
        let mut light = DirectionalLight::with_shadow_map_size(device, 1024);
        light.shadow_extent = 20.0;
        let ring = Ring::new(
            application,
            &view.rendering_descriptor(device, &light),
            7,
            10.0,
            srgb(0xD8865A),
        );
        let output = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("inset"),
                size: wgpu::Extent3d {
                    width: INSET_WIDTH,
                    height: INSET_HEIGHT,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: INSET_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let texture_id = application.egui_renderer.renderer.register_native_texture(
            device,
            &output,
            wgpu::FilterMode::Linear,
        );
        Inset {
            view,
            light,
            ring,
            output,
            texture_id,
        }
    }

    fn render(&mut self, application: &visula::Application, angle: f32) {
        let (width, height) = (INSET_WIDTH as f32, INSET_HEIGHT as f32);
        let eye = Vec3::new(30.0 * angle.cos(), 20.0, 30.0 * angle.sin());
        let projection = Mat4::perspective_rh(0.8, width / height, 0.1, 500.0);
        let uniforms =
            CameraUniforms::look_at(eye, Vec3::ZERO, Vec3::Y, projection, [width, height]);
        self.view.camera.update(&uniforms, &application.queue);
        self.light.update(&application.queue);
        let commands = self.view.render(
            &application.device,
            &application.queue,
            &self.light,
            &mut self.ring,
            &self.output,
        );
        application.queue.submit(commands);
    }
}

struct Example {
    ring: Ring,
    inset: Inset,
    angle: f32,
}

impl Example {
    fn new(application: &mut visula::Application) -> Example {
        let ring = Ring::new(
            application,
            &application.rendering_descriptor(),
            12,
            20.0,
            srgb(0x6E8FC9),
        );
        let inset = Inset::new(application);
        Example {
            ring,
            inset,
            angle: 0.0,
        }
    }
}

impl visula::Simulation for Example {
    fn update(&mut self, application: &mut visula::Application) {
        self.angle += 0.01;
        self.inset.render(application, self.angle);
    }

    fn render(&mut self, data: &mut RenderData) {
        self.ring.spheres.render(data);
    }

    fn render_shadow(&mut self, data: &mut ShadowRenderData) {
        self.ring.spheres.render_shadow(data);
    }

    fn gui(&mut self, _application: &visula::Application, context: &egui::Context) {
        let size = egui::vec2(INSET_WIDTH as f32, INSET_HEIGHT as f32) / context.pixels_per_point();
        egui::Window::new("View").show(context, |ui| {
            ui.image((self.inset.texture_id, size));
        });
    }
}

fn main() {
    visula::run(Example::new);
}
