use crate::camera::Camera;
use crate::light::DirectionalLight;
use crate::post_process::config::PostProcessConfig;
use crate::post_process::PostProcessor;
use crate::rendering_descriptor::RenderingDescriptor;
use crate::simulation::{PrepareData, RenderData, ShadowRenderData, TransparencyRenderData};

const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// What a [`View`] draws each frame.
pub trait Scene {
    /// Records work that must run before the scene, such as compute passes.
    fn prepare(&mut self, _data: &mut PrepareData) {}
    fn render(&mut self, _data: &mut RenderData) {}
    fn render_shadow(&mut self, _data: &mut ShadowRenderData) {}
    /// The background color in linear RGB. Convert hex colors with [`crate::srgb`].
    fn clear_color(&self) -> wgpu::Color {
        wgpu::Color {
            r: 0.1,
            g: 0.2,
            b: 0.3,
            a: 1.0,
        }
    }
}

pub struct ViewDescriptor {
    pub width: u32,
    pub height: u32,
    /// The format of the texture that the view tonemaps into.
    pub output_format: wgpu::TextureFormat,
    pub sample_count: u32,
    pub post_process: PostProcessConfig,
}

/// One camera with its render targets and post-processing, which records whole frames of a
/// [`Scene`] into a texture, such as the window surface or a texture that an app shows in egui.
/// Pipelines that draw in the view are built from [`View::rendering_descriptor`].
#[derive(Debug)]
pub struct View {
    pub camera: Camera,
    pub post_processor: PostProcessor,
    depth_texture: wgpu::TextureView,
    multisampled_framebuffer: wgpu::TextureView,
    width: u32,
    height: u32,
    sample_count: u32,
}

/// A frame that [`View::render_scene`] recorded up to tonemapping.
/// Record the tonemap pass and anything after it into `encoder`, then submit [`Frame::finish`].
pub struct Frame {
    scene: wgpu::CommandBuffer,
    pub encoder: wgpu::CommandEncoder,
}

impl Frame {
    pub fn finish(self) -> [wgpu::CommandBuffer; 2] {
        [self.scene, self.encoder.finish()]
    }
}

fn target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    sample_count: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

fn depth_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    sample_count: u32,
) -> wgpu::TextureView {
    target(
        device,
        width,
        height,
        DEPTH_FORMAT,
        sample_count,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    )
}

fn multisampled_framebuffer(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    sample_count: u32,
) -> wgpu::TextureView {
    target(
        device,
        width,
        height,
        SCENE_FORMAT,
        sample_count,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    )
}

fn scene_color_attachment<'a>(
    multisampled: Option<&'a wgpu::TextureView>,
    resolved: &'a wgpu::TextureView,
    keep: bool,
    clear: wgpu::Color,
) -> wgpu::RenderPassColorAttachment<'a> {
    wgpu::RenderPassColorAttachment {
        view: multisampled.unwrap_or(resolved),
        resolve_target: (multisampled.is_some() && keep).then_some(resolved),
        depth_slice: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(clear),
            store: if keep && multisampled.is_none() {
                wgpu::StoreOp::Store
            } else {
                wgpu::StoreOp::Discard
            },
        },
    }
}

impl View {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, descriptor: ViewDescriptor) -> View {
        let ViewDescriptor {
            width,
            height,
            output_format,
            sample_count,
            post_process,
        } = descriptor;
        let camera = Camera::new(device);
        let depth_texture = depth_texture(device, width, height, sample_count);
        let post_processor = PostProcessor::new(
            device,
            queue,
            width,
            height,
            output_format,
            &camera,
            &depth_texture,
            sample_count,
            post_process,
        );
        View {
            camera,
            post_processor,
            depth_texture,
            multisampled_framebuffer: multisampled_framebuffer(device, width, height, sample_count),
            width,
            height,
            sample_count,
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn sample_count(&self) -> u32 {
        self.sample_count
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == (self.width, self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        self.depth_texture = depth_texture(device, width, height, self.sample_count);
        self.multisampled_framebuffer =
            multisampled_framebuffer(device, width, height, self.sample_count);
        self.post_processor
            .resize(device, width, height, &self.depth_texture, &self.camera);
    }

    pub fn enable_ssao(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.post_processor.enable_ssao(
            device,
            queue,
            self.width,
            self.height,
            &self.camera,
            &self.depth_texture,
        );
    }

    pub fn enable_bloom(&mut self, device: &wgpu::Device) {
        self.post_processor
            .enable_bloom(device, self.width, self.height);
    }

    pub fn rendering_descriptor<'a>(
        &'a self,
        device: &'a wgpu::Device,
        light: &'a DirectionalLight,
    ) -> RenderingDescriptor<'a> {
        RenderingDescriptor {
            device,
            format: SCENE_FORMAT,
            camera: &self.camera,
            light,
            sample_count: self.sample_count,
        }
    }

    /// Records a frame of `scene` lit by `light`, up to tonemapping:
    /// [`Scene::prepare`], the light's shadow map, the scene, and the post-processing passes.
    /// Update the camera and the light before, and tonemap with [`View::render_tonemap`] after.
    pub fn render_scene(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        light: &DirectionalLight,
        scene: &mut impl Scene,
    ) -> Frame {
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        let mut transparent_encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        scene.prepare(&mut PrepareData {
            encoder: &mut encoder,
            camera: &self.camera,
            light,
        });

        let shadow_pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &light.shadow_texture_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        scene.render_shadow(&mut ShadowRenderData {
            pass: shadow_pass,
            light,
        });

        let msaa = self.sample_count > 1;
        let post_processor = &self.post_processor;
        let mut scene_pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[
                    Some(scene_color_attachment(
                        msaa.then_some(&self.multisampled_framebuffer),
                        &post_processor.hdr_view,
                        true,
                        scene.clear_color(),
                    )),
                    Some(scene_color_attachment(
                        msaa.then_some(&post_processor.normal_msaa_view),
                        &post_processor.normal_resolve_view,
                        post_processor.reads_normals(),
                        wgpu::Color::TRANSPARENT,
                    )),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_texture,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            })
            .forget_lifetime();

        post_processor.render_sky(&mut scene_pass, queue, &self.camera);

        let transparency_used = {
            let mut render_data = RenderData {
                pass: scene_pass,
                camera: &self.camera,
                light,
                transparency: TransparencyRenderData::new(
                    &mut transparent_encoder,
                    &post_processor.transparency,
                    &self.depth_texture,
                ),
            };
            scene.render(&mut render_data);
            render_data.transparency.used()
        };

        let mut frame = Frame {
            scene: encoder.finish(),
            encoder: transparent_encoder,
        };
        post_processor.render_ssao(&mut frame.encoder, queue);
        post_processor.render_outline(&mut frame.encoder, queue);
        if transparency_used {
            post_processor.render_transparency(&mut frame.encoder);
        }
        post_processor.render_bloom(&mut frame.encoder, queue);
        frame
    }

    /// Tonemaps the frame into `pass`, which targets a texture of the view's output format.
    pub fn render_tonemap(&self, pass: &mut wgpu::RenderPass<'_>, queue: &wgpu::Queue) {
        self.post_processor.render_tonemap(pass, queue);
    }

    /// Records a whole frame of `scene` into `output`, a texture of the view's size and output
    /// format, and returns the command buffers to submit.
    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        light: &DirectionalLight,
        scene: &mut impl Scene,
        output: &wgpu::TextureView,
    ) -> [wgpu::CommandBuffer; 2] {
        let mut frame = self.render_scene(device, queue, light, scene);
        let mut pass = frame
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tonemap"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
        self.render_tonemap(&mut pass, queue);
        drop(pass);
        frame.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::post_process::config::SsaoConfig;

    #[derive(Default)]
    struct Steps {
        steps: Vec<&'static str>,
    }

    impl Scene for Steps {
        fn prepare(&mut self, _data: &mut PrepareData) {
            self.steps.push("prepare");
        }

        fn render(&mut self, data: &mut RenderData) {
            data.transparent_pass();
            self.steps.push("render");
        }

        fn render_shadow(&mut self, _data: &mut ShadowRenderData) {
            self.steps.push("shadow");
        }
    }

    #[test]
    fn a_view_renders_a_scene_into_a_texture_of_its_own() {
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits {
                max_bind_groups: 8,
                ..Default::default()
            },
            ..Default::default()
        });
        let mut view = View::new(
            &device,
            &queue,
            ViewDescriptor {
                width: 16,
                height: 8,
                output_format: wgpu::TextureFormat::Rgba8Unorm,
                sample_count: 4,
                post_process: PostProcessConfig {
                    ssao: Some(SsaoConfig::default()),
                    ..PostProcessConfig::default()
                },
            },
        );
        let light = DirectionalLight::with_shadow_map_size(&device, 64);
        let mut scene = Steps::default();
        for (width, height) in [(16, 8), (24, 12)] {
            view.resize(&device, width, height);
            let output = target(
                &device,
                width,
                height,
                wgpu::TextureFormat::Rgba8Unorm,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            );
            queue.submit(view.render(&device, &queue, &light, &mut scene, &output));
        }
        assert_eq!(view.width(), 24);
        assert_eq!(
            scene.steps,
            ["prepare", "shadow", "render", "prepare", "shadow", "render"]
        );
    }
}
