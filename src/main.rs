mod apu;
mod audio;
mod ffi;
mod ppu;
#[cfg(test)]
mod thumb;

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

const PPU_SHADER: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(2.0, 1.0),
        vec2<f32>(0.0, -1.0),
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

@group(0) @binding(0) var screen_tex: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(screen_tex, screen_sampler, in.uv);
}
"#;

struct GpuState {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    screen_texture: wgpu::Texture,
    render_pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    rgba_buf: Vec<u8>,
    /// Whether `present` returns at once, so the game has to time its own frames.
    self_paced: bool,
    /// How long the last frame took to draw (software PPU) and to upload and present.
    last_ppu: Duration,
    last_present: Duration,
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

        // A present that does not wait for the display (mailbox) cannot stall a frame by a whole
        // refresh when the compositor is late; the game is then timed by `about_to_wait`.
        // ZOIDS_VSYNC=1 keeps the display's own pacing.
        let present_mode = if std::env::var_os("ZOIDS_VSYNC").is_none()
            && surface_caps.present_modes.contains(&wgpu::PresentMode::Mailbox)
        {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::AutoVsync
        };
        eprintln!("[present] {:?}", present_mode);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let screen_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("GBA Screen Texture"),
            size: wgpu::Extent3d {
                width: GBA_WIDTH,
                height: GBA_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let screen_view = screen_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Nearest Sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("PPU Quad Shader"),
            source: wgpu::ShaderSource::Wgsl(PPU_SHADER.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PPU Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PPU Bind Group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&screen_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PPU Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PPU Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Self {
            surface,
            device,
            queue,
            config,
            screen_texture,
            render_pipeline,
            bind_group,
            rgba_buf: vec![0u8; (GBA_WIDTH * GBA_HEIGHT * 4) as usize],
            self_paced: present_mode == wgpu::PresentMode::Mailbox,
            last_ppu: Duration::ZERO,
            last_present: Duration::ZERO,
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
        let started = Instant::now();
        ppu::render_frame_with_scanlines(
            ffi::io(),
            ffi::palette(),
            ffi::vram(),
            ffi::oam(),
            ffi::ewram(),
            ffi::iwram(),
            ffi::scanline_states(),
            &mut self.rgba_buf,
        );
        self.last_ppu = started.elapsed();
        let uploading = Instant::now();
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.screen_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.rgba_buf,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(GBA_WIDTH * 4),
                rows_per_image: Some(GBA_HEIGHT),
            },
            wgpu::Extent3d {
                width: GBA_WIDTH,
                height: GBA_HEIGHT,
                depth_or_array_layers: 1,
            },
        );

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
                label: Some("PPU Blit Encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("PPU Blit Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            render_pass.set_pipeline(&self.render_pipeline);
            render_pass.set_bind_group(0, &self.bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
        self.last_present = uploading.elapsed();
    }
}

/// Frame timing, printed every 120 frames when ZOIDS_PERF is set: where the time goes, and how
/// evenly frames arrive (the game should see one every 16.74 ms).
struct Perf {
    enabled: bool,
    last_start: Option<Instant>,
    count: u32,
    sums: [f64; 4],
    worst: [f64; 4],
    gaps: Vec<f64>,
}

impl Perf {
    fn new() -> Self {
        Perf { enabled: std::env::var_os("ZOIDS_PERF").is_some(), last_start: None, count: 0, sums: [0.0; 4], worst: [0.0; 4], gaps: Vec::new() }
    }

    fn frame(&mut self, started: Instant, tick: Duration, ppu: Duration, present: Duration) {
        if !self.enabled {
            return;
        }
        if let Some(last) = self.last_start {
            self.gaps.push(started.duration_since(last).as_secs_f64() * 1000.0);
        }
        self.last_start = Some(started);
        let ms = [tick, ppu, present, started.elapsed()].map(|d| d.as_secs_f64() * 1000.0);
        if ms[3] > 20.0 {
            eprintln!("[spike] frame took {:.1} ms: game {:.1}, ppu {:.1}, upload+present {:.1}", ms[3], ms[0], ms[1], ms[2]);
        }
        for i in 0..4 {
            self.sums[i] += ms[i];
            self.worst[i] = self.worst[i].max(ms[i]);
        }
        self.count += 1;
        if self.count == 120 {
            let n = self.count as f64;
            let late = self.gaps.iter().filter(|&&g| g > 20.0).count();
            let (min, max) = self.gaps.iter().fold((f64::MAX, 0.0f64), |(a, b), &g| (a.min(g), b.max(g)));
            eprintln!(
                "[perf] per frame (avg/worst ms): game {:.2}/{:.2}, ppu {:.2}/{:.2}, upload+present {:.2}/{:.2}, total {:.2}/{:.2}; gap between frames {:.1}..{:.1}, {} over 20 ms",
                self.sums[0] / n, self.worst[0], self.sums[1] / n, self.worst[1], self.sums[2] / n, self.worst[2], self.sums[3] / n, self.worst[3], min, max, late
            );
            *self = Perf { enabled: true, ..Perf::new() };
        }
    }
}

/// When the game should step. On a display close to the GBA's own refresh rate the game takes one
/// step per displayed frame (the vsync keeps it even, and the sound follows); otherwise steps are
/// due by elapsed time, so the game runs at its real speed whatever the display does.
struct Pacer {
    locked: bool,
    epoch: Instant,
    done: u64,
}

impl Pacer {
    fn new() -> Self {
        Pacer { locked: false, epoch: Instant::now(), done: 0 }
    }

    /// Chooses the mode from the display's refresh rate (millihertz), if it is known.
    fn set_display(&mut self, millihertz: Option<u32>) {
        let gba = 1.0 / GBA_FRAME_DURATION.as_secs_f64();
        self.locked = millihertz.is_some_and(|m| (m as f64 / 1000.0 / gba - 1.0).abs() < 0.02);
        self.epoch = Instant::now();
        self.done = 0;
        eprintln!(
            "[pacing] display {:?} mHz: {}",
            millihertz,
            if self.locked { "one game step per displayed frame" } else { "game steps by elapsed time" }
        );
    }

    fn steps_due(&mut self, now: Instant) -> u32 {
        if self.locked {
            return 1;
        }
        let due = (now.duration_since(self.epoch).as_secs_f64() / GBA_FRAME_DURATION.as_secs_f64()) as u64;
        if due > self.done + 6 {
            // far behind (a stall, or the window was hidden): carry on from here
            self.epoch = now;
            self.done = 1;
            return 1;
        }
        let steps = due.saturating_sub(self.done);
        self.done += steps;
        steps as u32
    }
}

struct App {
    gpu: Option<GpuState>,
    window: Option<Arc<Window>>,
    input: GbaInput,
    next_frame_time: Instant,
    frame_count: u64,
    perf: Perf,
    pacer: Pacer,
    self_paced: bool,
}

impl App {
    fn new() -> Self {
        Self {
            gpu: None,
            window: None,
            input: GbaInput::default(),
            next_frame_time: Instant::now(),
            frame_count: 0,
            perf: Perf::new(),
            pacer: Pacer::new(),
            self_paced: false,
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
            self.self_paced = gpu.self_paced;
            self.pacer.set_display(window.current_monitor().and_then(|m| m.refresh_rate_millihertz()));
            if gpu.self_paced {
                self.pacer.locked = true; // redraws come on the GBA's clock: one step each
            }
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
            WindowEvent::CloseRequested => {
                // Drop wgpu surface (and its EGL/Vulkan Wayland handles) before the winit Window.
                self.gpu = None;
                self.window = None;
                event_loop.exit();
            }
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
                let started = Instant::now();
                for _ in 0..self.pacer.steps_due(started) {
                    self.tick_game();
                }
                let ticked = started.elapsed();
                if let Some(gpu) = &mut self.gpu {
                    gpu.render();
                    self.perf.frame(started, ticked, gpu.last_ppu, gpu.last_present);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // the swap chain waits for the display's vsync, which sets the pace; this only stops a
        // surface that does not wait from drawing as fast as it can
        let now = Instant::now();
        let earliest = self.next_frame_time;
        if now >= earliest {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            self.next_frame_time = if self.self_paced {
                // the GBA's clock; if the loop fell behind, carry on from now
                (earliest + GBA_FRAME_DURATION).max(now)
            } else {
                now + Duration::from_millis(4)
            };
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame_time));
    }
}

fn parse_cli_args() -> (Option<PathBuf>, Option<PathBuf>, Option<u64>) {
    let mut args = std::env::args().skip(1);
    let mut rom_path = None;
    let mut sav_path = None;
    let mut headless_frames = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--rom" => {
                rom_path = args.next().map(PathBuf::from);
            }
            "--sav" => {
                sav_path = args.next().map(PathBuf::from);
            }
            "--headless-frames" => {
                headless_frames = args.next().and_then(|v| v.parse::<u64>().ok());
            }
            _ => {}
        }
    }
    (rom_path, sav_path, headless_frames)
}

fn main() {
    env_logger::init();
    let (rom_path, sav_path, headless_frames) = parse_cli_args();

    let effective_sav = sav_path.or_else(|| {
        if headless_frames.is_some() {
            None
        } else if let Some(rom) = &rom_path {
            Some(rom.with_extension("sav"))
        } else {
            Some(PathBuf::from("ZoidsLegacy.sav"))
        }
    });
    ffi::set_sram_path(effective_sav.as_deref());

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

    // sound goes to the default output device, if there is one
    let _audio = audio::start();
    if _audio.is_none() {
        eprintln!("[audio] no output device: running without sound");
    }

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop error");
}