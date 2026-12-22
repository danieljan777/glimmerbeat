//! Window surface and device: Vulkan first, OpenGL as the fallback.

use std::sync::Arc;
use winit::window::Window;

#[derive(Debug)]
pub struct GpuError(pub String);

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "cannot use the graphics card: {}", self.0)
    }
}

impl std::error::Error for GpuError {}

pub struct Gpu {
    instance: wgpu::Instance,
    window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub adapter_name: String,
}

impl Gpu {
    pub fn new(window: Arc<Window>) -> Result<Self, GpuError> {
        let mut problems = Vec::new();
        // A real card on either API beats drawing on the processor.
        let (vulkan, gl) = (wgpu::Backends::VULKAN, wgpu::Backends::GL);
        for (backends, software) in [(vulkan, false), (gl, false), (vulkan, true), (gl, true)] {
            match Self::with(window.clone(), backends, software) {
                Ok(gpu) => return Ok(gpu),
                Err(problem) => problems.push(problem),
            }
        }
        Err(GpuError(problems.join("; ")))
    }

    fn with(window: Arc<Window>, backends: wgpu::Backends, software: bool) -> Result<Self, String> {
        let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone()));
        descriptor.backends = backends;
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        if !software && adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return Err(format!("{} draws on the processor", adapter.get_info().name));
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the surface is not supported")?;
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(srgb) = formats.into_iter().find(|f| f.is_srgb()) {
            config.format = srgb;
        }
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&device, &config);
        let info = adapter.get_info();
        let adapter_name = format!("{} ({:?})", info.name, info.backend);
        Ok(Self { instance, window, surface, device, queue, config, adapter_name })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            (self.config.width, self.config.height) = (width, height);
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// The next frame to draw into, repairing the surface if it was lost.
    pub fn frame(&mut self) -> Option<wgpu::SurfaceTexture> {
        use wgpu::CurrentSurfaceTexture as Current;
        match self.surface.get_current_texture() {
            Current::Success(frame) | Current::Suboptimal(frame) => Some(frame),
            Current::Outdated => {
                self.surface.configure(&self.device, &self.config);
                None
            }
            Current::Lost => {
                if let Ok(surface) = self.instance.create_surface(self.window.clone()) {
                    self.surface = surface;
                    self.surface.configure(&self.device, &self.config);
                }
                None
            }
            Current::Timeout | Current::Occluded | Current::Validation => None,
        }
    }
}
