mod ffi;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const GBA_WIDTH: u32 = 240;
const GBA_HEIGHT: u32 = 160;
const WINDOW_SCALE: u32 = 4;
const GBA_FRAME_DURATION: Duration = Duration::from_nanos(16_742_706);

#[repr(u16)]
#[derive(Copy, Clone, Debug)]
pub enum GbaButton {
    A      = 1 << 0,
    B      = 1 << 1,
    Select = 1 << 2,
    Start  = 1 << 3,
    Right  = 1 << 4,
    Left   = 1 << 5,
    Up     = 1 << 6,
    Down   = 1 << 7,
    R      = 1 << 8,
    L      = 1 << 9,
}

#[derive(Copy, Clone, Debug)]
pub struct GbaInput {
    pub keyinput: u16,
}

impl Default for GbaInput {
    fn default() -> Self {
        Self { keyinput: 0x03FF }
    }
}

impl GbaInput {
    pub fn set_button(&mut self, button: GbaButton, pressed: bool) {
        if pressed {
            self.keyinput &= !(button as u16);
        } else {
            self.keyinput |= button as u16;
        }
    }

    pub fn handle_key(&mut self, code: KeyCode, pressed: bool) {
        let button = match code {
            KeyCode::KeyZ | KeyCode::KeyJ | KeyCode::Enter => Some(GbaButton::A),
            KeyCode::KeyX | KeyCode::KeyK | KeyCode::Escape => Some(GbaButton::B),
            KeyCode::Backspace | KeyCode::ShiftRight => Some(GbaButton::Select),
            KeyCode::Space => Some(GbaButton::Start),
            KeyCode::ArrowRight | KeyCode::KeyD => Some(GbaButton::Right),
            KeyCode::ArrowLeft | KeyCode::KeyA => Some(GbaButton::Left),
            KeyCode::ArrowUp | KeyCode::KeyW => Some(GbaButton::Up),
            KeyCode::ArrowDown | KeyCode::KeyS => Some(GbaButton::Down),
            KeyCode::KeyE | KeyCode::BracketRight => Some(GbaButton::R),
            KeyCode::KeyQ | KeyCode::BracketLeft => Some(GbaButton::L),
            _ => None,
        };

        if let Some(btn) = button {
            self.set_button(btn, pressed);
        }
    }
}

struct GpuState {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

impl GpuState {
    fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        let surface = instance
            .create_surface(window)
            .expect("Failed to create wgpu surface");

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("Failed to find a suitable GPU adapter");

        println!("Using GPU: {}", adapter.get_info().name);

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor::default(),
            None,
        ))
        .expect("Failed to create wgpu device");

        let surface_caps = surface.get_capabilities(&adapter);
        let format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        Self {
            surface,
            device,
            queue,
            config,
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    fn render(&mut self) {
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(_) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Clear Encoder"),
            });

        {
            let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Clear Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.08,
                            b: 0.16,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }
}

struct App {
    window: Option<Arc<Window>>,
    gpu: Option<GpuState>,
    input: GbaInput,
    next_frame_time: Instant,
    frame_count: u64,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            gpu: None,
            input: GbaInput::default(),
            next_frame_time: Instant::now(),
            frame_count: 0,
        }
    }

    fn tick_game(&mut self) {
        ffi::set_keyinput(self.input.keyinput);
        ffi::tick();
        self.frame_count = ffi::frame_count();
        if (self.input.keyinput != 0x03FF && self.frame_count % 15 == 0) || self.frame_count == 1 {
            println!(
                "[Frame {}] KEYINPUT: 0x{:04X} | DISPCNT: 0x{:04X} | PAL[0]: 0x{:04X}",
                self.frame_count,
                self.input.keyinput,
                ffi::dispcnt(),
                ffi::palette()[0],
            );
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attrs = Window::default_attributes()
                .with_title("Zoids Legacy HD-2D")
                .with_inner_size(LogicalSize::new(
                    GBA_WIDTH * WINDOW_SCALE,
                    GBA_HEIGHT * WINDOW_SCALE,
                ));

            let window = Arc::new(
                event_loop
                    .create_window(attrs)
                    .expect("Failed to create window"),
            );
            let gpu = GpuState::new(window.clone());
            self.window = Some(window);
            self.gpu = Some(gpu);
            self.next_frame_time = Instant::now();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = &mut self.gpu {
                    gpu.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if !event.repeat {
                    if let PhysicalKey::Code(code) = event.physical_key {
                        let pressed = event.state == ElementState::Pressed;
                        self.input.handle_key(code, pressed);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.tick_game();
                if let Some(gpu) = &mut self.gpu {
                    gpu.render();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_frame_time {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            self.next_frame_time += GBA_FRAME_DURATION;
            if self.next_frame_time < now {
                self.next_frame_time = now + GBA_FRAME_DURATION;
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame_time));
    }
}

fn parse_cli_args() -> (Option<PathBuf>, Option<u64>) {
    let mut args = std::env::args().skip(1);
    let mut rom_path = None;
    let mut headless_frames = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--rom" => {
                rom_path = args.next().map(PathBuf::from);
            }
            "--headless-frames" => {
                headless_frames = args.next().and_then(|v| v.parse::<u64>().ok());
            }
            _ => {}
        }
    }
    (rom_path, headless_frames)
}

fn main() {
    env_logger::init();
    let (rom_path, headless_frames) = parse_cli_args();

    ffi::init(rom_path.as_deref()).expect("Failed to initialize GBA native engine");
    println!(
        "Initialized C game engine (rom_loaded={}, DISPCNT=0x{:04X})",
        ffi::is_rom_loaded(),
        ffi::dispcnt()
    );

    if let Some(frames) = headless_frames {
        for _ in 0..frames {
            ffi::set_keyinput(0x03FF);
            ffi::tick();
        }
        println!(
            "Headless run complete: {} frames ticked (DISPCNT=0x{:04X}, PAL[0]=0x{:04X})",
            ffi::frame_count(),
            ffi::dispcnt(),
            ffi::palette()[0]
        );
        return;
    }

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop error");
}