#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::HtmlCanvasElement;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::event_loop::EventLoop;
use winit::event_loop::EventLoopProxy;
#[cfg(target_arch = "wasm32")]
use winit::platform::web::WindowAttributesExtWebSys;
#[cfg(target_arch = "wasm32")]
use winit::platform::web::WindowExtWebSys;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
use winit::window::WindowId;

use std::future::Future;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;
use winit::window::Window;

use winit::event::Event;

extern crate self as visula;

pub mod derive {
    pub use visula_derive::*;
}
pub use bytemuck;
pub use egui_wgpu;
pub use visula_core;
pub use visula_core::{
    clamp, colormap, glam, max, min, mix, naga, smoothstep, srgb, srgb_to_linear, srgb_u8, step,
    uuid, vec2, vec3, vec4, wgpu, Colormap, Expression, InstanceBuffer, InstanceDeviceExt,
    TextureInput, UniformBuffer,
};

mod activation;
pub mod application;
pub mod camera;
pub mod custom_event;
pub mod drop_event;
pub mod error;
pub mod io;
pub mod light;
pub mod painter;
pub mod pipelines;
pub mod post_process;
pub mod primitives;
pub mod rendering_controls;
pub mod rendering_descriptor;
pub mod simulation;
pub mod text;
pub mod vec_to_buffer;
pub mod view;

pub use application::{Application, PendingScreenshot};
pub use camera::controller::{CameraController, CameraControllerResponse, CameraTransform};
pub use camera::Camera;
pub use custom_event::CustomEvent;
pub use drop_event::DropEvent;
pub use light::DirectionalLight;
pub use pipelines::*;
pub use primitives::*;
pub use rendering_controls::RenderingControls;
pub use rendering_descriptor::RenderingDescriptor;
pub use simulation::*;
pub use view::{Frame, Scene, View, ViewDescriptor};

pub use egui;
pub use wasm_bindgen;
pub use web_sys;
pub use winit;

pub struct RunConfig {
    pub canvas_name: String,
    pub click_to_activate: bool,
    pub app_id: Option<String>,
    pub when_occluded: WhenOccluded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhenOccluded {
    Pause,
    KeepRunning,
}

struct App<F, S> {
    config: RunConfig,
    application: Option<Application>,
    simulation: Option<S>,
    event_loop_proxy: EventLoopProxy<CustomEvent>,
    main_window_id: Option<WindowId>,
    visibility: Visibility,
    init_simulation: F,
    #[cfg(not(target_arch = "wasm32"))]
    auto_screenshot: Option<AutoScreenshot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Visibility {
    Visible,
    Occluded,
}

#[cfg(not(target_arch = "wasm32"))]
struct AutoScreenshot {
    path: PathBuf,
    capture_after_frames: u32,
    frames_rendered: u32,
    captured: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl AutoScreenshot {
    fn from_env() -> Option<Self> {
        let path = std::env::var_os("VISULA_SCREENSHOT")?;
        let capture_after_frames = std::env::var("VISULA_SCREENSHOT_FRAMES")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(30);
        Some(AutoScreenshot {
            path: PathBuf::from(path),
            capture_after_frames,
            frames_rendered: 0,
            captured: false,
        })
    }
}

impl<F, S> ApplicationHandler<CustomEvent> for App<F, S>
where
    F: FnMut(&mut Application) -> S + 'static,
    S: Simulation + 'static,
{
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let window =
            create_window_with_config(&self.config, event_loop).expect("Failed to create window");
        self.main_window_id = Some(window.id());
        create_application(window, &self.event_loop_proxy);
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        if let WindowEvent::Occluded(occluded) = event {
            if self.main_window_id == Some(window_id) {
                self.visibility = if occluded {
                    Visibility::Occluded
                } else {
                    Visibility::Visible
                };
            }
        }
        let Some(ref mut application) = self.application else {
            return;
        };
        if self.simulation.is_none() {
            let simulation = (self.init_simulation)(application);
            self.simulation = Some(simulation);
        };
        let Some(ref mut simulation) = self.simulation else {
            panic!("Simulation must be set at this point!");
        };
        if !application.window_event(window_id, &event) {
            simulation.handle_event(
                application,
                &Event::<CustomEvent>::WindowEvent {
                    window_id,
                    event: event.clone(),
                },
            );
        }
        if self.main_window_id.is_none_or(|id| id != window_id) {
            return;
        }
        match event {
            WindowEvent::RedrawRequested => {
                application.update();
                simulation.update(application);
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(auto) = self.auto_screenshot.as_mut() {
                    if !auto.captured && auto.frames_rendered >= auto.capture_after_frames {
                        application.request_screenshot(auto.path.clone());
                        auto.captured = true;
                    }
                }
                application.render(simulation);
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(auto) = self.auto_screenshot.as_mut() {
                    auto.frames_rendered = auto.frames_rendered.saturating_add(1);
                    if auto.captured {
                        event_loop.exit();
                        return;
                    }
                }
                match (self.config.when_occluded, self.visibility) {
                    (WhenOccluded::KeepRunning, _) | (WhenOccluded::Pause, Visibility::Visible) => {
                        application.window.request_redraw()
                    }
                    (WhenOccluded::Pause, Visibility::Occluded) => {}
                }
            }
            WindowEvent::Occluded(false) => application.window.request_redraw(),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                application.update();
                application.render(simulation);
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &winit::event_loop::ActiveEventLoop, event: CustomEvent) {
        match event {
            CustomEvent::Application(mut application) => {
                if cfg!(target_arch = "wasm32") && self.config.click_to_activate {
                    application.enable_click_to_activate();
                }
                application.resize(application.window.inner_size());
                application.window.request_redraw();
                self.application = Some(*application);
            }
            CustomEvent::DropEvent(_) => {}
        }
    }
}

pub fn run<F, S>(init: F)
where
    F: FnMut(&mut Application) -> S + 'static,
    S: Simulation + 'static,
{
    run_with_config(
        RunConfig {
            canvas_name: "glcanvas".to_string(),
            click_to_activate: false,
            app_id: None,
            when_occluded: WhenOccluded::Pause,
        },
        init,
    )
}

pub fn initialize_panic_hook() {
    #[cfg(target_arch = "wasm32")]
    {
        std::panic::set_hook(Box::new(console_error_panic_hook::hook));
    }
}

pub fn initialize_logger() {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = console_log::init();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        env_logger::init();
    }
}

pub fn create_event_loop() -> Result<EventLoop<CustomEvent>, error::Error> {
    Ok(EventLoop::<CustomEvent>::with_user_event().build()?)
}

pub fn create_window_with_config(
    config: &RunConfig,
    event_loop: &ActiveEventLoop,
) -> Result<Arc<Window>, error::Error> {
    let mut builder = winit::window::Window::default_attributes();
    builder = builder.with_title("Visula");

    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    if let Some(app_id) = &config.app_id {
        use winit::platform::wayland::WindowAttributesExtWayland;
        builder = builder.with_name(app_id, app_id);
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        log::info!(
            "Ignoring canvas name on non-wasm platforms: '{}'",
            config.canvas_name
        );
        Ok(Arc::new(event_loop.create_window(builder)?))
    }

    #[cfg(target_arch = "wasm32")]
    {
        let mut canvas_existed = false;
        let web_window = web_sys::window().expect("no global `window` exists");
        let document = web_window
            .document()
            .expect("should have a document on window");
        if let Some(canvas) = document.get_element_by_id(&config.canvas_name) {
            let canvas = canvas
                .dyn_into::<HtmlCanvasElement>()
                .expect("could not cast to HtmlCanvasElement");
            builder = builder.with_canvas(Some(canvas));
            canvas_existed = true;
        }
        builder = builder.with_active(false);
        let window = event_loop.create_window(builder)?;
        if !canvas_existed {
            let window_canvas = window.canvas().expect("should have made canvas");
            window_canvas
                .set_attribute("style", "width: 100%; height: 100%")
                .expect("could not set canvas style");
            web_sys::window()
                .expect("no global `window` exists")
                .document()
                .expect("should have a document on window")
                .body()
                .expect("should have a body on document")
                .append_child(&web_sys::Element::from(window_canvas))
                .expect("couldn't append canvas to document body");
        }
        Ok(Arc::new(window))
    }
}

pub fn create_window(event_loop: &ActiveEventLoop) -> Result<Arc<Window>, error::Error> {
    create_window_with_config(
        &RunConfig {
            canvas_name: "glcanvas".to_owned(),
            click_to_activate: false,
            app_id: None,
            when_occluded: WhenOccluded::Pause,
        },
        event_loop,
    )
}

pub fn create_application(window: Arc<Window>, event_loop_proxy: &EventLoopProxy<CustomEvent>) {
    let proxy = event_loop_proxy.clone();
    let window_handle = window.clone();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let application = pollster::block_on(async move {
            Application::new(window_handle)
                .await
                .expect("Failed to create application")
        });
        let _ = proxy.send_event(CustomEvent::Application(Box::new(application)));
    }

    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(async move {
            let application = Application::new(window_handle)
                .await
                .expect("Failed to create application");
            let _ = proxy.send_event(CustomEvent::Application(Box::new(application)));
        });
    }
}

pub fn spawn<F>(f: F)
where
    F: Future<Output = ()> + 'static,
{
    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(f);
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        pollster::block_on(f);
    }
}

pub fn run_with_config<F, S>(config: RunConfig, init: F)
where
    F: FnMut(&mut Application) -> S + 'static,
    S: Simulation + 'static,
{
    initialize_logger();
    initialize_panic_hook();
    let event_loop = create_event_loop().expect("Failed to create event loop");
    let mut app = App {
        config,
        application: None,
        simulation: None,
        init_simulation: init,
        event_loop_proxy: event_loop.create_proxy(),
        main_window_id: None,
        visibility: Visibility::Visible,
        #[cfg(not(target_arch = "wasm32"))]
        auto_screenshot: AutoScreenshot::from_env(),
    };

    event_loop
        .run_app(&mut app)
        .expect("Failed to run event loop")
}
