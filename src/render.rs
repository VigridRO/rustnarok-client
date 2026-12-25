//! 2D drawing on wgpu: textured rectangles in logical pixels, in order.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::RgbaImage;
use rustnarok_client::grf::Grf;
use rustnarok_client::text::{self, Font};
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::screen;

const SHADER: &str = r"
struct Screen { size: vec2<f32> };
@group(0) @binding(0) var<uniform> screen: Screen;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct VertexOutput { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) alpha: f32, @location(2) @interpolate(flat) crisp: f32 };

@vertex fn vs(@location(0) pixel: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) alpha: f32, @location(3) crisp: f32) -> VertexOutput {
    var out: VertexOutput;
    out.position = vec4(pixel.x / screen.size.x * 2.0 - 1.0, 1.0 - pixel.y / screen.size.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    out.alpha = alpha;
    out.crisp = crisp;
    return out;
}

@fragment fn fs(in: VertexOutput) -> @location(0) vec4<f32> {
    // A picture for the nearest sampler (the game's own art), at a scale that isn't whole: its pixels stay flat and only
    // the screen pixels their seams cross are blended, so none comes out wider than its neighbour. At a whole scale this
    // is the nearest sample.
    let size = vec2<f32>(textureDimensions(image));
    let at = in.uv * size - 0.5;
    let step = max(fwidth(at), vec2(1e-4));
    var color = textureSample(image, image_sampler, in.uv);
    if in.crisp > 0.5 {
        let base = floor(at);
        let part = clamp((at - base - 0.5) / step + 0.5, vec2(0.0), vec2(1.0));
        let last = vec2<i32>(size) - 1;
        let low = clamp(vec2<i32>(base), vec2(0), last);
        let high = clamp(vec2<i32>(base) + 1, vec2(0), last);
        let a = textureLoad(image, low, 0);
        let b = textureLoad(image, vec2(high.x, low.y), 0);
        let c = textureLoad(image, vec2(low.x, high.y), 0);
        let d = textureLoad(image, high, 0);
        // Weighed by alpha: a clear pixel's colour doesn't bleed into the edge.
        let mixed = mix(mix(vec4(a.rgb * a.a, a.a), vec4(b.rgb * b.a, b.a), part.x), mix(vec4(c.rgb * c.a, c.a), vec4(d.rgb * d.a, d.a), part.x), part.y);
        color = vec4(mixed.rgb / max(mixed.a, 1e-5), mixed.a);
    }
    return vec4(color.rgb, color.a * in.alpha);
}
";

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pixel: [f32; 2],
    uv: [f32; 2],
    alpha: f32,
    crisp: f32,
}

/// A `Texture` that can be painted over (`Gpu::canvas`).
pub struct Canvas {
    texture: wgpu::Texture,
    pub picture: Texture,
}

#[derive(Clone)]
pub struct Texture {
    bind_group: wgpu::BindGroup,
    pub size: [f32; 2],
    /// Where the image sits in the GPU texture it's bound with, in texture coordinates: left, top, width, height (the
    /// whole of it, 0 0 1 1, for an image with a texture of its own).
    rect: [f32; 4],
    /// Made for the nearest sampler: the UI's shader keeps its pixels even at any scale.
    crisp: bool,
    /// Its place on an atlas page, given back when the last copy goes.
    _slot: Option<Rc<Slot>>,
}

impl Texture {
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// The texture coordinates of the point `[u, v]` (0 to 1 across the image) in the GPU texture it's bound with.
    pub fn uv(&self, [u, v]: [f32; 2]) -> [f32; 2] {
        [self.rect[0] + u * self.rect[2], self.rect[1] + v * self.rect[3]]
    }
}

/// The side of an atlas page in pixels: 4 MB. 300 monsters of 15 kinds take about 0.64 M of its pixels, 180 players in
/// one look 0.26 M, so a crowd draws in a run or two.
// ponytail: a scene past one page spreads its units over two, which splits the runs between them; draws cost little
// next to the rest of a frame (measured on Metal), so pages stay this small rather than 16 MB each.
const PAGE: u32 = 1024;

/// Sprite frames packed into one large texture: neighbours on screen share its bind group and go in one draw, and a
/// crowd's hundreds of frames cost one GPU allocation instead of one each.
// ponytail: the shelf allocator merges freed shelves but never moves what's left, so a long stay can leave a page
// patchy; a new page takes what doesn't fit, and an emptied one is given back.
struct Page {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    allocator: RefCell<etagere::AtlasAllocator>,
}

/// An image's place on a page, freed when dropped.
struct Slot {
    page: Rc<Page>,
    id: etagere::AllocId,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.page.allocator.borrow_mut().deallocate(self.id);
    }
}

/// `image` with a 1 px border repeating its edge pixels: the nearest sampler then reads past an edge (a scaled or turned
/// sprite's last pixels) as it would clamped to an image of its own, never the neighbour on the page.
// ponytail: 1 px is enough for the nearest sampler only; a smooth (linear) or mipmapped atlas would need a wider border.
fn padded(image: &RgbaImage) -> RgbaImage {
    let [width, height] = [image.width(), image.height()];
    RgbaImage::from_fn(width + 2, height + 2, |x, y| *image.get_pixel(x.saturating_sub(1).min(width - 1), y.saturating_sub(1).min(height - 1)))
}

/// A texture drawn at a position with a size, in logical pixels.
pub type Sprite<'a> = (&'a Texture, [f32; 2], [f32; 2]);
/// How opaque a sprite is drawn (0 to 1), and the rectangle on screen it is cut to, if any.
pub type Shade = (f32, Option<[f32; 4]>);

/// A grow-only GPU vertex buffer reused across frames via `queue.write_buffer`, avoiding per-frame allocations.
#[derive(Default)]
pub struct ScratchBuffer {
    buffer: RefCell<Option<(wgpu::Buffer, u64)>>,
}

impl ScratchBuffer {
    pub fn upload(&self, gpu: &Gpu, label: &'static str, bytes: &[u8]) -> Option<wgpu::Buffer> {
        if bytes.is_empty() {
            return None;
        }
        let needed = bytes.len() as u64;
        let mut slot = self.buffer.borrow_mut();
        if slot.as_ref().is_none_or(|(_, cap)| *cap < needed) {
            let cap = needed.next_power_of_two().max(4096);
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: cap,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            *slot = Some((buffer, cap));
        }
        let (buffer, _) = slot.as_ref().unwrap();
        gpu.queue.write_buffer(buffer, 0, bytes);
        Some(buffer.clone())
    }
}

pub struct Gpu {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// Maximum safe anisotropic clamp for world samplers (4 when supported, 1 on GLES adapters without anisotropy).
    pub max_anisotropy: u16,
    /// Mesa D3D12 OpenGL ES (WSL2) fails to clear depth to 1.0 via `glClearDepthf(1.0)`; reset depth with a quad.
    pub clear_depth_via_quad: bool,
    pipeline: wgpu::RenderPipeline,
    screen_buffer: wgpu::Buffer,
    screen_bind_group: wgpu::BindGroup,
    /// Texture + sampler at bindings 0 and 1; shared by UI images, ground textures, lightmaps and sprites.
    pub texture_layout: wgpu::BindGroupLayout,
    pixel_sampler: wgpu::Sampler,
    smooth_sampler: wgpu::Sampler,
    /// Reusable dynamic vertex buffer for 2D UI quads.
    ui_vb: ScratchBuffer,
    /// Reusable CPU staging vector for 2D UI quads.
    ui_verts: RefCell<Vec<Vertex>>,
    /// The window was fully covered at the last draw, so nothing was presented and nothing waits for the display; and
    /// when that draw began. `request_frame` paces frames by them.
    occluded: bool,
    drawn_at: Instant,
    /// How long the last draw waited for the display to hand it a frame to draw into (not the client's own work).
    pub waited: Duration,
    /// How close two presented frames may come (`frame_floor`).
    frame_floor: Duration,
    /// Lines of text as textures, with the frame each was last drawn in; and the frame count.
    texts: RefCell<TextCache>,
    frame: Cell<u64>,
    /// The atlas pages sprite frames go on.
    pages: RefCell<Vec<Rc<Page>>>,
}

/// Lines of text (with their color and pixel size) as textures, with the frame each was last drawn in.
type TextCache = HashMap<(String, [u8; 3], u32, bool), (Texture, u64)>;

/// How many frames a line of text stays rasterized without being drawn.
const TEXT_FRAMES: u64 = 120;

/// Where the canvas goes in a target of `size` pixels: at `screen_scale`, or smaller to fit (a 1x screenshot), centered
/// (left, top, width, height).
pub fn viewport(size: [u32; 2]) -> [f32; 4] {
    let [width, height] = size.map(|side| side as f32);
    let scale = crate::screen_scale().min(width / screen()[0]).min(height / screen()[1]);
    let [canvas_width, canvas_height] = [screen()[0] * scale, screen()[1] * scale];
    [((width - canvas_width) / 2.0).floor(), ((height - canvas_height) / 2.0).floor(), canvas_width, canvas_height]
}

/// Something drawn before the UI (the 3D world), into a target of the given pixel size.
pub trait WorldPass {
    fn encode(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, size: [u32; 2]);
}

/// The graphics API and a GPU opened before there is a window: half a second on Windows (the Vulkan instance and
/// adapter), which `start` spends on a thread of its own while the game's tables load.
pub struct Started {
    instance: wgpu::Instance,
    opened: Option<(wgpu::Adapter, wgpu::Device, wgpu::Queue)>,
}

/// Ranks adapters so real hardware GPUs always beat software CPU renderers (e.g. Mesa `llvmpipe` Vulkan vs
/// hardware D3D12 OpenGL on WSL2), while preferring native modern backends within the same hardware tier.
fn adapter_rank(device_type: wgpu::DeviceType, backend: wgpu::Backend) -> (u8, u8) {
    let hardware = match device_type {
        wgpu::DeviceType::DiscreteGpu => 4,
        wgpu::DeviceType::IntegratedGpu => 3,
        wgpu::DeviceType::VirtualGpu => 2,
        wgpu::DeviceType::Other => 1,
        wgpu::DeviceType::Cpu => 0,
    };
    let api = match backend {
        wgpu::Backend::Metal | wgpu::Backend::Dx12 | wgpu::Backend::Vulkan => 2,
        wgpu::Backend::Gl => 1,
        _ => 0,
    };
    (hardware, api)
}

fn pick_adapter(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Option<wgpu::Adapter> {
    pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
        .into_iter()
        .filter(|adapter| surface.is_none_or(|surface| adapter.is_surface_supported(surface)))
        .max_by_key(|adapter| {
            let info = adapter.get_info();
            adapter_rank(info.device_type, info.backend)
        })
}

/// Opens the graphics API and a hardware GPU if one is available without a window, for `Gpu::new`.
/// Software CPU adapters (like Vulkan `llvmpipe` on WSL2) are skipped here so `Gpu::new` can try display-backed
/// EGL/GL hardware acceleration once the window exists.
pub fn start() -> Started {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let opened = pick_adapter(&instance, None).filter(|adapter| adapter.get_info().device_type != wgpu::DeviceType::Cpu).and_then(|adapter| {
        let (device, queue) = pollster::block_on(adapter.request_device(&device_descriptor(&adapter))).ok()?;
        Some((adapter, device, queue))
    });
    Started { instance, opened }
}

fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() }
}

impl Gpu {
    pub fn new(window: Arc<Window>, Started { instance, opened }: Started) -> Self {
        let preopened_surface = opened.as_ref().and_then(|_| instance.create_surface(window.clone()).ok());
        let (surface, adapter, device, queue) = match (opened, preopened_surface) {
            (Some((adapter, device, queue)), Some(surface)) if adapter.is_surface_supported(&surface) => (surface, adapter, device, queue),
            // None opened, software-only headless probe, or another GPU drives this display: create a display-backed
            // instance so EGL/OpenGL (e.g. WSL2 D3D12 hardware acceleration) can bind the window surface too.
            _ => {
                let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(window.clone())));
                let surface = instance.create_surface(window.clone()).expect("create surface");
                let adapter = pick_adapter(&instance, Some(&surface))
                    .or_else(|| {
                        let options = wgpu::RequestAdapterOptions {
                            power_preference: wgpu::PowerPreference::HighPerformance,
                            compatible_surface: Some(&surface),
                            ..Default::default()
                        };
                        pollster::block_on(instance.request_adapter(&options)).ok()
                    })
                    .expect("no GPU adapter");
                let (device, queue) = pollster::block_on(adapter.request_device(&device_descriptor(&adapter))).expect("request device");
                (surface, adapter, device, queue)
            }
        };
        let info = adapter.get_info();
        eprintln!("gpu: {} ({:?}, {:?})", info.name, info.backend, info.device_type);
        let max_anisotropy = if adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING) { 4 } else { 1 };
        let clear_depth_via_quad = info.backend == wgpu::Backend::Gl && info.name.contains("D3D12");

        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width, size.height).expect("surface unsupported");
        // Metal keeps latency + 1 drawables, so 1 saves a window-sized one; a frame takes ~1.5 ms, well inside 8.3 ms.
        // ponytail: macOS only, where frame pacing was measured; Vulkan and DX12 count frame latency differently.
        if cfg!(target_os = "macos") {
            config.desired_maximum_frame_latency = 1;
        }
        // Original assets are sRGB; keep them unchanged on screen when the surface supports an sRGB format.
        let caps = surface.get_capabilities(&adapter);
        let srgb = config.format.add_srgb_suffix();
        if caps.formats.contains(&srgb) {
            config.format = srgb;
        } else if let Some(&format) = caps.formats.iter().find(|format| format.is_srgb()) {
            config.format = format;
        }
        surface.configure(&device, &config);
        crate::fit_screen([config.width, config.height], window.scale_factor());

        let screen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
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

        let screen_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&screen()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let screen_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &screen_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: screen_buffer.as_entire_binding() }],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&screen_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Float32],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let pixel_sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let smooth_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let frame_floor = frame_floor(&window);
        Self {
            window,
            surface,
            config,
            device,
            queue,
            max_anisotropy,
            clear_depth_via_quad,
            pipeline,
            screen_buffer,
            screen_bind_group,
            texture_layout,
            pixel_sampler,
            smooth_sampler,
            ui_vb: ScratchBuffer::default(),
            ui_verts: RefCell::new(Vec::new()),
            occluded: false,
            drawn_at: Instant::now(),
            waited: Duration::ZERO,
            frame_floor,
            texts: RefCell::new(HashMap::new()),
            frame: Cell::new(0),
            pages: RefCell::default(),
        }
    }

    /// Screen pixels per canvas pixel (2 on a Retina display, more in fullscreen).
    pub fn ui_scale(&self) -> f32 {
        viewport([self.config.width, self.config.height])[3] / screen()[1]
    }

    /// A line of UI text, rasterized at the screen's own pixel size so it stays sharp however the canvas is scaled,
    /// and kept while it's drawn.
    pub fn text(&self, font: &Font, line: &str, color: [u8; 3]) -> Texture {
        self.text_sized(font, line, color, text::SIZE)
    }

    /// The same at another pixel size (an announcement comes in the server's own).
    pub fn text_sized(&self, font: &Font, line: &str, color: [u8; 3], size: f32) -> Texture {
        self.text_styled(font, line, color, size, false)
    }

    /// The same in bold.
    pub fn bold_sized(&self, font: &Font, line: &str, color: [u8; 3], size: f32) -> Texture {
        self.text_styled(font, line, color, size, true)
    }

    /// A line of UI text in bold (`Font::render_bold`).
    pub fn bold_text(&self, font: &Font, line: &str, color: [u8; 3]) -> Texture {
        self.text_styled(font, line, color, text::SIZE, true)
    }

    /// A line of UI text in bold at a custom logical size (e.g. loading screen map titles).
    pub fn bold_text_sized(&self, font: &Font, line: &str, color: [u8; 3], size: f32) -> Texture {
        self.text_styled(font, line, color, size, true)
    }

    fn text_styled(&self, font: &Font, line: &str, color: [u8; 3], size: f32, bold: bool) -> Texture {
        let frame = self.frame.get();
        let mut texts = self.texts.borrow_mut();
        let key = (line.to_owned(), color, size.to_bits(), bold);
        if let Some((texture, drawn)) = texts.get_mut(&key) {
            *drawn = frame;
            return texture.clone();
        }
        let scale = self.ui_scale();
        let image = if bold { font.render_ui_bold(line, color, size * scale) } else { font.render_sized(line, color, size * scale) };
        let mut texture = self.texture(&image, scale != 1.0);
        texture.size = [image.width() as f32 / scale, image.height() as f32 / scale];
        texts.insert(key, (texture.clone(), frame));
        texture
    }

    /// Drops the lines of text rasterized so far (another font).
    pub fn forget_texts(&self) {
        self.texts.borrow_mut().clear();
    }

    /// Decodes an image from the GRF; magenta (the client's color key) becomes transparent. One the data lacks (another
    /// region's data has other files) is said on stderr and stands as a blank pixel, so the client still starts.
    pub fn load_texture(&self, grf: &Grf, path: &str, smooth: bool) -> Texture {
        self.try_load_texture(grf, path, smooth).unwrap_or_else(|error| {
            eprintln!("missing image: {error}");
            self.texture(&RgbaImage::new(1, 1), false)
        })
    }

    /// A client image with its magenta background keyed out, or why it couldn't be loaded.
    pub fn try_load_texture(&self, grf: &Grf, path: &str, smooth: bool) -> Result<Texture, String> {
        Ok(self.texture(&load_image(grf, path)?, smooth))
    }

    pub fn texture(&self, image: &RgbaImage, smooth: bool) -> Texture {
        self.texture_with_sampler(image, if smooth { &self.smooth_sampler } else { &self.pixel_sampler })
    }

    /// Uploads a high-DPI (`scale`×) RGBA image with smooth linear filtering while reporting its logical size (`w/scale, h/scale`).
    pub fn texture_hd(&self, image: &RgbaImage, scale: f32) -> Texture {
        let mut tex = self.texture(image, true);
        tex.size = [image.width() as f32 / scale, image.height() as f32 / scale];
        tex
    }

    /// Loads a job icon at HD resolution (`24×24` logical size backed by high-DPI pixels):
    /// 1. Checks for a custom HD PNG override (`data\texture\vigrid\jobs\<id>.png`, or `bmp_path` with `.png`)
    ///    so servers/patches can drop native 128×128 / 256×256 job emblems directly into `data/` or their GRF.
    /// 2. Falls back to the RO `24×24` `.bmp` icon upscaled 4× (`96×96`) with edge-aware pixel-art smoothing so
    ///    diagonal sword/wing/crest edges render cleanly without jagged 1.33× nearest-neighbor stairsteps.
    pub fn try_load_job_icon(&self, grf: &Grf, bmp_path: &str, grey: bool) -> Option<Texture> {
        let mut hd_png = None;
        for candidate in job_icon_png_candidates(bmp_path) {
            if let Ok(bytes) = grf.read(&candidate)
                && let Ok(img) = decode_image(&candidate, &bytes)
            {
                let mut rgba = img.to_rgba8();
                if rgba.pixels().all(|p| p.0[3] == 255) {
                    rgba = key_out(rgba);
                }
                hd_png = Some(rgba);
                break;
            }
        }
        let (image, scale) = if let Some(png) = hd_png {
            let s = (png.width().max(png.height()) as f32 / 24.0).max(1.0);
            (png, s)
        } else {
            let bmp = load_image(grf, bmp_path).ok()?;
            let s = if bmp.width() <= 32 && bmp.height() <= 32 { 4.0 } else { (bmp.width().max(bmp.height()) as f32 / 24.0).max(1.0) };
            let out = if bmp.width() <= 32 && bmp.height() <= 32 { upscale_pixel_art_4x(&bmp) } else { bmp };
            (out, s)
        };
        let image = if grey { crate::party::greyed(image) } else { image };
        Some(self.texture_hd(&image, scale))
    }

    /// A picture painted anew each frame (a window drawn on the CPU): `old`'s texture rewritten in place when it is the
    /// same size, else a new one. Saves a texture and a bind group a frame.
    pub fn canvas(&self, old: Option<Canvas>, image: &RgbaImage) -> Canvas {
        let size = wgpu::Extent3d { width: image.width(), height: image.height(), depth_or_array_layers: 1 };
        if let Some(canvas) = old.filter(|canvas| canvas.texture.size() == size) {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &canvas.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                image,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.width * 4), rows_per_image: None },
                size,
            );
            return canvas;
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("canvas"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.pixel_sampler) },
            ],
        });
        let canvas = Canvas {
            texture,
            picture: Texture { bind_group, size: [image.width() as f32, image.height() as f32], rect: [0.0, 0.0, 1.0, 1.0], crisp: true, _slot: None },
        };
        self.canvas(Some(canvas), image)
    }

    pub fn texture_with_sampler(&self, image: &RgbaImage, sampler: &wgpu::Sampler) -> Texture {
        let texture = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: image.width(), height: image.height(), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            image,
        );
        let view = texture.create_view(&Default::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });

        Texture {
            bind_group,
            size: [image.width() as f32, image.height() as f32],
            rect: [0.0, 0.0, 1.0, 1.0],
            crisp: std::ptr::eq(sampler, &self.pixel_sampler),
            _slot: None,
        }
    }

    /// Uploads a 3D world texture with a full premultiplied-alpha mipmap chain so distant terrain, cobbles, trees, and
    /// buildings stay sharp and shimmer-free under 16× anisotropic filtering without dark fringe halos on cutout leaves.
    pub fn texture_mipmapped(&self, image: &RgbaImage, sampler: &wgpu::Sampler) -> Texture {
        let max_dim = image.width().max(image.height()).max(1);
        let mip_level_count = (max_dim.ilog2() + 1).min(5);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: image.width().max(1), height: image.height().max(1), depth_or_array_layers: 1 },
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut level_img = image.clone();
        for level in 0..mip_level_count {
            let (w, h) = (level_img.width(), level_img.height());
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &level_img,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            if level + 1 < mip_level_count {
                level_img = downsample_2x_alpha_aware(&level_img);
            }
        }
        let view = texture.create_view(&Default::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        Texture { bind_group, size: [image.width() as f32, image.height() as f32], rect: [0.0, 0.0, 1.0, 1.0], crisp: false, _slot: None }
    }

    /// A full-screen picture, often drawn far smaller than it is: its smaller copies keep fine lines from flickering.
    pub fn picture(&self, image: &RgbaImage) -> Texture {
        self.texture_mipmapped(image, &self.smooth_sampler)
    }

    /// A sprite frame, drawn with the nearest sampler: on an atlas page, or in a texture of its own when it's too big for
    /// one (over a quarter of a page's side).
    pub fn sprite_texture(&self, image: &RgbaImage) -> Texture {
        let size = [image.width() + 2, image.height() + 2];
        if image.width() == 0 || image.height() == 0 || size.iter().any(|&side| side > PAGE / 4) {
            return self.texture(image, false);
        }
        let mut pages = self.pages.borrow_mut();
        // A page emptied since (its units gone) gives its memory back; one is kept for what comes next.
        let mut kept = false;
        pages.retain(|page| !page.allocator.borrow().is_empty() || !std::mem::replace(&mut kept, true));
        let wanted = etagere::size2(size[0] as i32, size[1] as i32);
        let found = pages.iter().find_map(|page| Some((page.clone(), page.allocator.borrow_mut().allocate(wanted)?)));
        let (page, allocation) = match found {
            Some(found) => found,
            None => {
                let page = Rc::new(self.page());
                let allocation = page.allocator.borrow_mut().allocate(wanted).expect("a sprite frame fits an empty page");
                pages.push(page.clone());
                (page, allocation)
            }
        };
        let [x, y] = [allocation.rectangle.min.x as u32, allocation.rectangle.min.y as u32];
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &page.texture, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
            &padded(image),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 4), rows_per_image: None },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        let side = PAGE as f32;
        let [width, height] = [image.width() as f32, image.height() as f32];
        Texture {
            bind_group: page.bind_group.clone(),
            size: [width, height],
            rect: [(x + 1) as f32 / side, (y + 1) as f32 / side, width / side, height / side],
            crisp: true,
            _slot: Some(Rc::new(Slot { page, id: allocation.id })),
        }
    }

    /// An empty atlas page.
    fn page(&self) -> Page {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sprite atlas"),
            size: wgpu::Extent3d { width: PAGE, height: PAGE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprite atlas"),
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.pixel_sampler) },
            ],
        });
        Page { texture, bind_group, allocator: RefCell::new(etagere::AtlasAllocator::new(etagere::size2(PAGE as i32, PAGE as i32))) }
    }

    /// A 1x1 texture, stretched to draw solid rectangles.
    pub fn solid(&self, rgba: [u8; 4]) -> Texture {
        self.texture(&RgbaImage::from_pixel(1, 1, image::Rgba(rgba)), false)
    }

    pub fn resize(&mut self) {
        let size = self.window.inner_size();
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        self.surface.configure(&self.device, &self.config);
        crate::fit_screen([self.config.width, self.config.height], self.window.scale_factor());
        self.queue.write_buffer(&self.screen_buffer, 0, bytemuck::cast_slice(&screen()));
        // Text rasterized for the old size would be blurry or wasteful now.
        self.texts.borrow_mut().clear();
    }

    /// Asks for the next frame once it's due, and says when to look again: when it's due, or a `FRAME_TIME` away.
    /// Presenting usually waits for the display, but a display gone to sleep waits for nothing, so presented frames are
    /// kept `frame_floor` apart too; a covered window presents nothing, and its frames are kept `COVERED_FRAME_TIME` apart.
    pub fn request_frame(&self) -> Instant {
        let due = self.drawn_at + frame_gap(self.occluded, crate::control::driven(), self.frame_floor);
        let now = Instant::now();
        if now < due {
            return due.min(now + crate::FRAME_TIME);
        }
        // The frame asked for wakes the loop itself; a wait already over would spin it until the frame is drawn.
        self.window.request_redraw();
        now + crate::FRAME_TIME
    }

    /// Whether a frame now would come too close to the last presented one. A packet, the pointer or a command asks for
    /// a frame of its own; a covered window still draws it (it presents nothing), else `request_frame` does.
    pub fn too_soon(&self) -> bool {
        !self.occluded && self.drawn_at.elapsed() < self.frame_floor
    }

    /// The window moved, maybe onto a display with another refresh rate.
    pub fn moved(&mut self) {
        self.frame_floor = frame_floor(&self.window);
    }

    /// Draws the world and then `sprites` in order, each at its `alphas` opacity and cut (opaque and whole past the list's end).
    pub fn draw(&mut self, world: Option<&dyn WorldPass>, sprites: &[Sprite], alphas: &[Shade]) {
        crate::control::on_draw(self, world, sprites, alphas);
        // The frame counts whether or not it shows: a covered window still lays out its text every frame, and the lines
        // it no longer draws must go then too (they piled up by the thousand behind other windows).
        let now = self.frame.get() + 1;
        self.frame.set(now);
        self.texts.borrow_mut().retain(|_, (_, drawn)| now - *drawn < TEXT_FRAMES);
        self.drawn_at = Instant::now();
        let acquired = self.surface.get_current_texture();
        self.waited = self.drawn_at.elapsed();
        let frame = match acquired {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                // Covered: the uploads still go out, or they'd pile up (gigabytes in a minute) until it shows again.
                self.occluded = true;
                self.queue.submit([]);
                return;
            }
            _ => return self.resize(),
        };
        self.occluded = false;
        let size = [self.config.width, self.config.height];
        let encoder = self.encode(&frame.texture.create_view(&Default::default()), size, world, sprites, alphas);
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
    }

    /// Whether the window was covered at the last draw.
    pub fn occluded(&self) -> bool {
        self.occluded
    }

    /// How many lines of text are rasterized now (the control socket's `memory.texts`).
    pub fn text_count(&self) -> usize {
        self.texts.borrow().len()
    }

    /// Renders one frame at 1x into a PNG, for checking output against the real client.
    pub fn capture(&self, world: Option<&dyn WorldPass>, sprites: &[Sprite], alphas: &[Shade], path: &str) {
        self.snapshot(world, sprites, alphas).save(path).expect("save screenshot");
    }

    /// Renders one frame at 1x.
    pub fn snapshot(&self, world: Option<&dyn WorldPass>, sprites: &[Sprite], alphas: &[Shade]) -> RgbaImage {
        let [width, height] = screen().map(|value| value as u32);
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let bytes_per_row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(bytes_per_row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self.encode(&target.create_view(&Default::default()), [width, height], world, sprites, alphas);
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: Some(height) },
            },
            size,
        );
        self.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |result| result.expect("map screenshot"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");

        let mapped = buffer.slice(..).get_mapped_range().expect("screenshot mapped");
        let bgra = matches!(self.config.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in mapped.chunks(bytes_per_row as usize) {
            for pixel in row[..(width * 4) as usize].chunks(4) {
                rgba.extend_from_slice(&if bgra { [pixel[2], pixel[1], pixel[0], 255] } else { [pixel[0], pixel[1], pixel[2], 255] });
            }
        }
        RgbaImage::from_raw(width, height, rgba).expect("frame size")
    }

    fn encode(&self, view: &wgpu::TextureView, size: [u32; 2], world: Option<&dyn WorldPass>, sprites: &[Sprite], alphas: &[Shade]) -> wgpu::CommandEncoder {
        let [left, top, width, height] = viewport(size);
        // At a scale that isn't whole (a window under 1024×768, the Extras' UI scale) every edge goes to the target's
        // nearest pixel: text, rasterized at that scale, lands on its own pixels, and pictures side by side still meet.
        // The pictures' own pixels are evened out by the shader, which blends only at their seams.
        let scale = width / screen()[0];
        let snap = |at: f32| (at * scale).round() / scale;
        let mut vertices = self.ui_verts.borrow_mut();
        vertices.clear();
        vertices.reserve(sprites.len() * 6);
        for (index, &(texture, [x, y], [w, h])) in sprites.iter().enumerate() {
            let alpha = alphas.get(index).map_or(1.0, |shade| shade.0);
            let corner = |dx: f32, dy: f32| Vertex {
                pixel: [snap(x + dx * w), snap(y + dy * h)],
                uv: texture.uv([dx, dy]),
                alpha,
                crisp: f32::from(u8::from(texture.crisp)),
            };
            vertices.extend_from_slice(&[corner(0., 0.), corner(1., 0.), corner(0., 1.), corner(0., 1.), corner(1., 0.), corner(1., 1.)]);
        }
        let vertex_buffer = self.ui_vb.upload(self, "ui", bytemuck::cast_slice(&vertices));
        drop(vertices);

        let mut encoder = self.device.create_command_encoder(&Default::default());
        if let Some(world) = world {
            world.encode(self, &mut encoder, view, size);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if world.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(left, top, width, height, 0.0, 1.0);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.screen_bind_group, &[]);
            // No sprites (the black frame a new window gets) leave an empty buffer, which can't be bound.
            if let Some(vertex_buffer) = &vertex_buffer {
                pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            }
            // A cut sprite draws only inside its rectangle, in the target's pixels.
            let target = |[x, y, w, h]: [f32; 4]| {
                let [x0, y0] = [(left + x * scale).round().clamp(0.0, size[0] as f32), (top + y * scale).round().clamp(0.0, size[1] as f32)];
                let [x1, y1] = [(left + (x + w) * scale).round().clamp(x0, size[0] as f32), (top + (y + h) * scale).round().clamp(y0, size[1] as f32)];
                [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32]
            };
            let mut cut = None;
            // Neighbours on one texture under one cut go in one draw (a grid of slots, a line of the same icon).
            let mut run: Option<(&wgpu::BindGroup, std::ops::Range<u32>)> = None;
            let flush = |pass: &mut wgpu::RenderPass, run: &mut Option<(&wgpu::BindGroup, std::ops::Range<u32>)>| {
                if let Some((bind_group, range)) = run.take() {
                    pass.set_bind_group(1, bind_group, &[]);
                    pass.draw(range, 0..1);
                }
            };
            for (index, (texture, ..)) in sprites.iter().enumerate() {
                let clip = alphas.get(index).and_then(|shade| shade.1);
                let [x, y, w, h] = clip.map_or([0, 0, size[0], size[1]], target);
                if w == 0 || h == 0 {
                    continue;
                }
                if clip != cut {
                    flush(&mut pass, &mut run);
                    pass.set_scissor_rect(x, y, w, h);
                    cut = clip;
                }
                let first = index as u32 * 6;
                match &mut run {
                    Some((bind_group, range)) if *bind_group == &texture.bind_group && range.end == first => range.end += 6,
                    _ => {
                        flush(&mut pass, &mut run);
                        run = Some((&texture.bind_group, first..first + 6));
                    }
                }
            }
            flush(&mut pass, &mut run);
        }
        encoder
    }
}

/// A client image with its magenta background keyed out.
pub fn load_image(grf: &Grf, path: &str) -> Result<RgbaImage, String> {
    let bytes = grf.read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => format!("{path}: not in the game data"),
        _ => format!("{path}: {error}"),
    })?;
    Ok(key_out(decode_image(path, &bytes).map_err(|error| format!("{path}: {error}"))?.to_rgba8()))
}

/// An item's picture off its white paper: the white around it and in its holes goes, and what fades into it (a soft
/// shadow, a glow, the edge's blend) keeps only its own colour. White the drawing encloses stays.
pub fn cut_out(mut image: RgbaImage) -> RgbaImage {
    const PAPER: u8 = 248;
    /// The darkest a faded pixel may be, the most a fade changes from one pixel to the next, and how much of flat white
    /// makes a hole in the drawing (less is an eye or a shine).
    const LIGHT: u8 = 200;
    const STEP: u8 = 6;
    const HOLE: usize = 120;
    /// The darkest a shadow on its own gets, and how many pixels the drawing's edge takes to turn solid.
    const SHADOW: u8 = 170;
    const SOFT: u8 = 4;
    let (w, h) = image.dimensions();
    let source = image.clone();
    let index = |x: u32, y: u32| (y * w + x) as usize;
    // A pixel's least channel: 255 is white, and nothing drawn.
    let least: Vec<u8> = source.pixels().map(|p| if p.0[3] == 0 { 255 } else { p.0[0].min(p.0[1]).min(p.0[2]) }).collect();
    let near = |x: u32, y: u32, reach: &'static [(i32, i32)]| {
        reach.iter().filter_map(move |&(dx, dy)| Some((x.checked_add_signed(dx)?, y.checked_add_signed(dy)?))).filter(move |&(x, y)| x < w && y < h)
    };
    const SIDES: &[(i32, i32)] = &[(-1, 0), (1, 0), (0, -1), (0, 1)];
    const ALL: &[(i32, i32)] = &[(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];

    // Whether something is drawn inside a patch, as the eyes in a white face are; a hole is empty.
    let surrounds = |patch: &[(u32, u32)]| {
        // Everything reachable from outside the patch.
        let mut reached = vec![false; least.len()];
        patch.iter().for_each(|&(x, y)| reached[index(x, y)] = true);
        let mut open: Vec<(u32, u32)> = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)])).collect();
        while let Some((x, y)) = open.pop() {
            if !std::mem::replace(&mut reached[index(x, y)], true) {
                open.extend(near(x, y, ALL).filter(|&(x, y)| !reached[index(x, y)]));
            }
        }
        reached.contains(&false)
    };

    // The paper: flat white from the picture's edge, and the holes.
    let mut paper = vec![false; least.len()];
    let mut seen = vec![false; least.len()];
    let mut fading = Vec::new();
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
        if seen[index(x, y)] || least[index(x, y)] < PAPER {
            continue;
        }
        seen[index(x, y)] = true;
        let (mut patch, mut next, mut edge) = (vec![(x, y)], 0, false);
        while let Some(&(x, y)) = patch.get(next) {
            next += 1;
            edge |= x == 0 || y == 0 || x + 1 == w || y + 1 == h;
            for (x, y) in near(x, y, SIDES) {
                if !seen[index(x, y)] && least[index(x, y)] >= PAPER {
                    seen[index(x, y)] = true;
                    patch.push((x, y));
                }
            }
        }
        // Bare paper is pure white, a drawn white seldom is.
        let bare = patch.iter().filter(|&&(x, y)| least[index(x, y)] == 255).count() * 10 >= patch.len() * 9;
        if edge || (patch.len() >= HOLE && bare && !surrounds(&patch)) {
            patch.iter().for_each(|&(x, y)| paper[index(x, y)] = true);
            fading.extend(patch);
        }
    }
    // What fades out of it, only ever darker, so it doesn't climb into a light drawing.
    while let Some((x, y)) = fading.pop() {
        let here = least[index(x, y)];
        for (x, y) in near(x, y, SIDES) {
            let there = least[index(x, y)];
            if !paper[index(x, y)] && there >= LIGHT && there <= here.saturating_add(1) && here.saturating_sub(there) <= STEP {
                paper[index(x, y)] = true;
                fading.push((x, y));
            }
        }
    }
    // A shadow or a glint on its own, with nothing dark in it, fades as a whole.
    let mut seen = paper.clone();
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
        if seen[index(x, y)] {
            continue;
        }
        seen[index(x, y)] = true;
        let (mut patch, mut next, mut darkest) = (vec![(x, y)], 0, 255);
        while let Some(&(x, y)) = patch.get(next) {
            next += 1;
            darkest = darkest.min(least[index(x, y)]);
            for (x, y) in near(x, y, ALL) {
                if !seen[index(x, y)] {
                    seen[index(x, y)] = true;
                    patch.push((x, y));
                }
            }
        }
        if darkest >= SHADOW {
            patch.iter().for_each(|&(x, y)| paper[index(x, y)] = true);
        }
    }
    // How far into the drawing each pixel is, up to SOFT; a dark outline closes what is behind it.
    let mut depth: Vec<u8> = paper.iter().map(|&paper| if paper { 0 } else { SOFT }).collect();
    for ring in 1..SOFT {
        let rim: Vec<usize> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| depth[index(x, y)] == SOFT && near(x, y, SIDES).any(|(x, y)| depth[index(x, y)] == ring - 1 && least[index(x, y)] >= SHADOW))
            .map(|(x, y)| index(x, y))
            .collect();
        rim.into_iter().for_each(|pixel| depth[pixel] = ring);
    }

    for (x, y, pixel) in image.enumerate_pixels_mut().filter(|(.., pixel)| pixel.0[3] > 0) {
        // Without the paper's white a pixel is as solid as it's dark; the drawing's edge goes from that to solid.
        let own = f32::from(255 - least[index(x, y)]) / 255.0;
        let opacity = own + (1.0 - own) * f32::from(depth[index(x, y)]) / f32::from(SOFT);
        for channel in 0..3 {
            pixel.0[channel] = ((f32::from(pixel.0[channel]) - 255.0 * (1.0 - opacity)) / opacity.max(0.01)).clamp(0.0, 255.0) as u8;
        }
        pixel.0[3] = (opacity * 255.0).round() as u8;
    }
    image
}

/// Decodes an image file of the data by its contents, or, for TGA, which has no magic number to recognize it by, by
/// its name.
pub fn decode_image(path: &str, bytes: &[u8]) -> image::ImageResult<image::DynamicImage> {
    if path.to_lowercase().ends_with(".tga") { image::load_from_memory_with_format(bytes, image::ImageFormat::Tga) } else { image::load_from_memory(bytes) }
}

/// A glow drawn on black (effect pictures): black becomes transparent, the brightest channel the opacity.
pub fn glow(mut image: RgbaImage) -> RgbaImage {
    for pixel in image.pixels_mut() {
        let [r, g, b, _] = pixel.0;
        let alpha = r.max(g).max(b);
        let lift = |channel: u8| (u16::from(channel) * 255 / u16::from(alpha.max(1))) as u8;
        pixel.0 = [lift(r), lift(g), lift(b), alpha];
    }
    image
}

/// STR textures are loaded with a black key too: a texel whose colour is 0 in the 16-bit format the game keeps the
/// picture in becomes transparent. A BMP is A1R5G5B5 (r, g and b all below 8), a TGA A4R4G4B4 (all below 16).
pub fn key_out_black(mut image: RgbaImage, tga: bool) -> RgbaImage {
    let below = if tga { 16 } else { 8 };
    for pixel in image.pixels_mut() {
        if pixel.0[..3].iter().all(|&channel| channel < below) {
            pixel.0 = [0; 4];
        }
    }
    image
}

/// Magenta, the client's color key, becomes transparent.
pub fn key_out(mut image: RgbaImage) -> RgbaImage {
    for pixel in image.pixels_mut() {
        let [r, g, b, _] = pixel.0;
        if r >= 0xFE && g <= 0x03 && b >= 0xFE {
            pixel.0 = [0; 4];
        }
    }
    image
}

/// Custom HD PNG override paths for a job icon BMP (e.g. `...\icon_jobs_4252.bmp` ->
/// `data\texture\vigrid\jobs\4252.png` and `...\icon_jobs_4252.png`).
fn job_icon_png_candidates(bmp_path: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(2);
    let file = bmp_path.rsplit(['\\', '/']).next().unwrap_or(bmp_path);
    if let Some(rest) = file.strip_prefix("icon_jobs_")
        && let Some(stem) = rest.strip_suffix(".bmp").or_else(|| rest.strip_suffix(".BMP"))
    {
        out.push(format!("data\\texture\\vigrid\\jobs\\{stem}.png"));
    }
    if let Some(stem) = bmp_path.strip_suffix(".bmp").or_else(|| bmp_path.strip_suffix(".BMP")) {
        out.push(format!("{stem}.png"));
    }
    out
}

/// Edge-aware 2× pixel-art upscaler (EPX / xBRZ-inspired corner beveling that preserves 1px outlines & diagonals
/// while smoothing staircase diagonals and transparent silhouettes).
fn upscale_pixel_art_2x(src: &RgbaImage) -> RgbaImage {
    let (w, h) = (src.width(), src.height());
    let sample =
        |x: i32, y: i32| -> [u8; 4] { if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { [0, 0, 0, 0] } else { src.get_pixel(x as u32, y as u32).0 } };
    let similar = |a: [u8; 4], b: [u8; 4]| -> bool {
        if a[3] < 32 && b[3] < 32 {
            return true;
        }
        if a[3] < 32 || b[3] < 32 {
            return false;
        }
        let dr = i32::from(a[0]) - i32::from(b[0]);
        let dg = i32::from(a[1]) - i32::from(b[1]);
        let db = i32::from(a[2]) - i32::from(b[2]);
        // Weighted perceptual RGB distance (tight enough to protect crisp black outlines).
        2 * dr * dr + 4 * dg * dg + 3 * db * db <= 20_000
    };
    let avg = |a: [u8; 4], b: [u8; 4]| -> [u8; 4] {
        if a[3] == 0 && b[3] == 0 {
            return [0, 0, 0, 0];
        }
        let wa = u32::from(a[3]);
        let wb = u32::from(b[3]);
        let sum = (wa + wb).max(1);
        [
            ((u32::from(a[0]) * wa + u32::from(b[0]) * wb) / sum) as u8,
            ((u32::from(a[1]) * wa + u32::from(b[1]) * wb) / sum) as u8,
            ((u32::from(a[2]) * wa + u32::from(b[2]) * wb) / sum) as u8,
            ((wa + wb) / 2) as u8,
        ]
    };
    let blend = |base: [u8; 4], target: [u8; 4], weight_num: u32, weight_den: u32| -> [u8; 4] {
        let inv = weight_den - weight_num;
        let wa = u32::from(base[3]) * inv;
        let wb = u32::from(target[3]) * weight_num;
        let a = (wa + wb) / weight_den;
        if a == 0 {
            return [0, 0, 0, 0];
        }
        let sum = (wa + wb).max(1);
        [
            ((u32::from(base[0]) * wa + u32::from(target[0]) * wb) / sum) as u8,
            ((u32::from(base[1]) * wa + u32::from(target[1]) * wb) / sum) as u8,
            ((u32::from(base[2]) * wa + u32::from(target[2]) * wb) / sum) as u8,
            a as u8,
        ]
    };
    let corner = |p: [u8; 4], n1: [u8; 4], n2: [u8; 4], opp1: [u8; 4], opp2: [u8; 4], diag_keep1: [u8; 4], diag_keep2: [u8; 4]| -> [u8; 4] {
        if similar(n1, n2) && !similar(n1, opp1) && !similar(n2, opp2) && !similar(p, n1) {
            let fill = avg(n1, n2);
            // If P forms a 1px diagonal stroke (matching either perpendicular diagonal), soften gently instead of erasing it.
            if p[3] >= 128 && (similar(p, diag_keep1) || similar(p, diag_keep2)) { blend(p, fill, 1, 3) } else { fill }
        } else {
            p
        }
    };

    let mut out = RgbaImage::new(w * 2, h * 2);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let p = sample(x, y);
            let a = sample(x, y - 1);
            let b = sample(x + 1, y);
            let c = sample(x - 1, y);
            let d = sample(x, y + 1);
            let e = sample(x - 1, y - 1);
            let f = sample(x + 1, y - 1);
            let g = sample(x - 1, y + 1);
            let hh = sample(x + 1, y + 1);
            let tl = corner(p, a, c, d, b, f, g);
            let tr = corner(p, a, b, d, c, e, hh);
            let bl = corner(p, d, c, a, b, e, hh);
            let br = corner(p, d, b, a, c, f, g);
            let (ox, oy) = (x as u32 * 2, y as u32 * 2);
            out.put_pixel(ox, oy, image::Rgba(tl));
            out.put_pixel(ox + 1, oy, image::Rgba(tr));
            out.put_pixel(ox, oy + 1, image::Rgba(bl));
            out.put_pixel(ox + 1, oy + 1, image::Rgba(br));
        }
    }
    out
}

/// 4× edge-aware pixel-art upscaler (`24×24` -> `96×96`) for RO job emblems.
pub fn upscale_pixel_art_4x(src: &RgbaImage) -> RgbaImage {
    upscale_pixel_art_2x(&upscale_pixel_art_2x(src))
}

/// A sprite frame at 4×, its own drawing with smooth edges: the staircases are bevelled, then each output pixel takes the
/// colour group its neighbourhood leans to, so outlines become curves and shades run into each other.
pub fn sharpen_4x(src: &RgbaImage) -> RgbaImage {
    /// Output pixels a bevelled one is worked out at (halved after), and how far it looks, in bevelled pixels.
    const FINE: usize = 4;
    const REACH: i32 = 2;
    const SIDE: usize = 2 * REACH as usize + 1;
    /// How wide the leaning is, in bevelled pixels.
    const SPREAD: f32 = 0.7;
    let near = |a: [u8; 4], b: [u8; 4]| {
        let gap = |i: usize| (i32::from(a[i]) - i32::from(b[i])).pow(2);
        (a[3] == 0) == (b[3] == 0) && 2 * gap(0) + 4 * gap(1) + 3 * gap(2) <= 12_000
    };
    let weight: [[f32; SIDE]; FINE] = std::array::from_fn(|sub| {
        std::array::from_fn(|step| {
            let away = (sub as f32 + 0.5) / FINE as f32 - 0.5 - (step as f32 - REACH as f32);
            (-away * away / (2.0 * SPREAD * SPREAD)).exp()
        })
    });
    let bevelled = upscale_pixel_art_2x(src);
    let (w, h) = bevelled.dimensions();
    let at = |x: i32, y: i32| match (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
        true => Some(bevelled.get_pixel(x as u32, y as u32).0).filter(|pixel| pixel[3] > 0).unwrap_or_default(),
        false => [0; 4],
    };
    let mut fine = RgbaImage::new(w * FINE as u32, h * FINE as u32);
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
        let around: [[[u8; 4]; SIDE]; SIDE] = std::array::from_fn(|j| std::array::from_fn(|i| at(x as i32 + i as i32 - REACH, y as i32 + j as i32 - REACH)));
        let mut colours: Vec<[u8; 4]> = Vec::with_capacity(SIDE * SIDE);
        let which = around.map(|row| {
            row.map(|colour| {
                colours.iter().position(|&known| known == colour).unwrap_or_else(|| {
                    colours.push(colour);
                    colours.len() - 1
                })
            })
        });
        for (sub_x, sub_y) in (0..FINE).flat_map(|sub_y| (0..FINE).map(move |sub_x| (sub_x, sub_y))) {
            let mut votes = [0.0f32; SIDE * SIDE];
            for (j, row) in which.iter().enumerate() {
                for (i, &colour) in row.iter().enumerate() {
                    votes[colour] += weight[sub_x][i] * weight[sub_y][j];
                }
            }
            let group = |colour: [u8; 4]| colours.iter().zip(votes).filter(move |(other, _)| near(colour, **other));
            let lean = |index: usize| group(colours[index]).map(|(_, vote)| vote).sum::<f32>() + votes[index] * 0.01;
            let best = (0..colours.len()).map(|index| (index, lean(index))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |(index, _)| index);
            if colours[best][3] == 0 {
                continue;
            }
            let total: f32 = group(colours[best]).map(|(_, vote)| vote).sum();
            let mixed = std::array::from_fn(|channel| {
                (group(colours[best]).map(|(colour, vote)| f32::from(colour[channel]) * vote).sum::<f32>() / total).round() as u8
            });
            fine.put_pixel(x * FINE as u32 + sub_x as u32, y * FINE as u32 + sub_y as u32, image::Rgba(mixed));
        }
    }
    downsample_2x_alpha_aware(&fine)
}

/// Alpha-weighted 2×2 box downsample for 3D texture mipmaps so transparent cutout borders never bleed black halos
/// into sakura petals, leaves, or iron fences at distance.
pub(crate) fn downsample_2x_alpha_aware(src: &RgbaImage) -> RgbaImage {
    let (sw, sh) = (src.width(), src.height());
    let (dw, dh) = ((sw / 2).max(1), (sh / 2).max(1));
    RgbaImage::from_fn(dw, dh, |x, y| {
        let mut r = 0u32;
        let mut g = 0u32;
        let mut b = 0u32;
        let mut a = 0u32;
        for dy in 0..2 {
            let sy = (y * 2 + dy).min(sh - 1);
            for dx in 0..2 {
                let sx = (x * 2 + dx).min(sw - 1);
                let [pr, pg, pb, pa] = src.get_pixel(sx, sy).0;
                let w = u32::from(pa);
                r += u32::from(pr) * w;
                g += u32::from(pg) * w;
                b += u32::from(pb) * w;
                a += w;
            }
        }
        let out_a = ((a + 2) / 4) as u8;
        let Some(div) = std::num::NonZeroU32::new(a) else {
            return image::Rgba([0, 0, 0, 0]);
        };
        let d = div.get();
        image::Rgba([((r + d / 2) / div) as u8, ((g + d / 2) / div) as u8, ((b + d / 2) / div) as u8, out_a])
    })
}
/// How often a covered or minimised window draws while nothing happens. Packets, input and control commands each ask
/// for a frame of their own, so they aren't held back; this only slows the idle animation no one can see.
const COVERED_FRAME_TIME: Duration = Duration::from_millis(250);

/// How long after a frame began the next may: `frame_floor` while frames are presented, else `COVERED_FRAME_TIME`. A
/// client driven over the control socket, often launched behind other windows, keeps a frame time: its scenarios' shots
/// follow the camera's easing frame by frame.
fn frame_gap(occluded: bool, driven: bool, floor: Duration) -> Duration {
    if !occluded {
        floor
    } else if driven {
        crate::FRAME_TIME
    } else {
        COVERED_FRAME_TIME
    }
}

/// How close presented frames may come: three quarters of a refresh of the window's display (6.25 ms at 120 Hz), or zero
/// when the system doesn't say. A display awake paces them itself; a whole refresh would let each frame begin a little
/// later than the last until one misses its refresh (108 of 120 fps). A display asleep paces nothing: about 150 fps
/// then, not as many as the GPU can draw.
fn frame_floor(window: &Window) -> Duration {
    window
        .current_monitor()
        .and_then(|monitor| monitor.refresh_rate_millihertz())
        .filter(|&millihertz| millihertz > 0)
        .map_or(Duration::ZERO, |millihertz| Duration::from_nanos(750_000_000_000 / u64::from(millihertz)))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    #[test]
    fn decodes_a_tga_by_its_name() {
        // An uncompressed 24-bit 1x1 TGA (the pixel stored blue, green, red): nothing in it says TGA.
        let tga = [0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 24, 0, 0x30, 0x20, 0x10];
        assert_eq!(super::decode_image("texture\\hero\\hero07.TGA", &tga).unwrap().to_rgba8().get_pixel(0, 0).0, [0x10, 0x20, 0x30, 255]);
        assert!(super::decode_image("hero07.bmp", &tga).is_err());
    }

    #[test]
    fn presented_frames_keep_a_floor_apart() {
        let floor = Duration::from_micros(6250);
        // Presenting: the floor, even while the display sleeps and waits for nothing; none known, none.
        assert_eq!(super::frame_gap(false, false, floor), floor);
        assert_eq!(super::frame_gap(false, true, floor), floor);
        assert_eq!(super::frame_gap(false, false, Duration::ZERO), Duration::ZERO);
        // Covered: `COVERED_FRAME_TIME`; driven over the control socket, a frame time, as before.
        assert_eq!(super::frame_gap(true, false, floor), super::COVERED_FRAME_TIME);
        assert_eq!(super::frame_gap(true, true, floor), crate::FRAME_TIME);
    }

    #[test]
    fn atlas_images_are_padded_with_their_own_edges() {
        // 2x2: red green over blue white. The border repeats the nearest edge pixel, corners included, so a sample past
        // the image reads it as a clamped texture of its own would.
        let [r, g, b, w] = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255; 4]];
        let image = image::RgbaImage::from_fn(2, 2, |x, y| image::Rgba([[r, g], [b, w]][y as usize][x as usize]));
        let rows: Vec<Vec<[u8; 4]>> = super::padded(&image).rows().map(|row| row.map(|pixel| pixel.0).collect()).collect();
        assert_eq!(rows, [[r, r, g, g], [r, r, g, g], [b, b, w, w], [b, b, w, w]]);
    }

    #[test]
    fn job_icon_png_candidates_check_vigrid_override_then_sibling_png() {
        let got = super::job_icon_png_candidates("data\\texture\\유저인터페이스\\renewalparty\\icon_jobs_4252.bmp");
        assert_eq!(got, ["data\\texture\\vigrid\\jobs\\4252.png", "data\\texture\\유저인터페이스\\renewalparty\\icon_jobs_4252.png"]);
    }

    #[test]
    fn upscale_pixel_art_4x_quadruples_size_and_bevels_staircase_corners() {
        let mut src = image::RgbaImage::new(4, 4);
        let gold = image::Rgba([0xF0, 0xC0, 0x40, 255]);
        // L-shaped solid corner in top-left -> transparent (1,1) should bevel its top-left subpixel toward gold.
        src.put_pixel(0, 0, gold);
        src.put_pixel(1, 0, gold);
        src.put_pixel(0, 1, gold);
        let hd = super::upscale_pixel_art_4x(&src);
        assert_eq!((hd.width(), hd.height()), (16, 16));
        assert_eq!(hd.get_pixel(2, 2).0, gold.0, "solid interior of top-left pixel stays gold");
        assert_eq!(hd.get_pixel(0, 0).0[3], 0, "outer 90-degree corner bevels cleanly");
        assert!(hd.get_pixel(4, 4).0[3] > 0, "inner staircase notch should bevel smoothly");
        assert_eq!(hd.get_pixel(15, 15).0[3], 0, "far transparent exterior stays clear");
    }

    #[test]
    fn cutting_out_takes_the_paper_and_leaves_the_white_inside() {
        // A black ring with white in it on white paper, and a light grey shadow beside it.
        let image = image::RgbaImage::from_fn(16, 12, |x, y| {
            let ring = (3..9).contains(&x) && (3..9).contains(&y);
            let inside = (4..8).contains(&x) && (4..8).contains(&y);
            let grey = if x == 12 && y == 6 { 245 } else { 255 };
            image::Rgba(if ring && !inside { [0, 0, 0, 255] } else { [grey, grey, grey, 255] })
        });
        let cut = super::cut_out(image);
        assert_eq!(cut.get_pixel(0, 0).0[3], 0);
        assert_eq!(cut.get_pixel(3, 3).0, [0, 0, 0, 255]);
        assert_eq!(cut.get_pixel(5, 5).0, [255; 4]);
        // The shadow is a faint black, not a light spot.
        let [r, _, _, a] = cut.get_pixel(12, 6).0;
        assert!(r < 10 && (5..20).contains(&a), "{r} {a}");
        // A big white middle is a hole, unless something is drawn in it.
        let framed = |eye: bool| {
            super::cut_out(image::RgbaImage::from_fn(24, 24, |x, y| {
                let ring = (3..21).contains(&x) && (3..21).contains(&y) && !((5..19).contains(&x) && (5..19).contains(&y));
                image::Rgba(if ring || (eye && (x, y) == (10, 10)) { [0, 0, 0, 255] } else { [255; 4] })
            }))
        };
        assert_eq!(framed(false).get_pixel(12, 12).0[3], 0);
        assert_eq!(framed(true).get_pixel(12, 12).0, [255; 4]);
    }

    #[test]
    fn sharpening_keeps_the_drawing() {
        let (ink, white) = (image::Rgba([40, 20, 40, 255]), image::Rgba([255, 255, 255, 255]));
        // A white disc with a one-pixel line across it.
        let disc = image::RgbaImage::from_fn(24, 24, |x, y| match (x as i32 - 12).pow(2) + (y as i32 - 12).pow(2) {
            0..100 if y == 12 && (6..18).contains(&x) => ink,
            0..100 => white,
            _ => image::Rgba([0; 4]),
        });
        let sharp = super::sharpen_4x(&disc);
        assert_eq!(sharp.dimensions(), (96, 96));
        assert_eq!([sharp.get_pixel(50, 50).0, sharp.get_pixel(50, 30).0, sharp.get_pixel(1, 1).0], [ink.0, white.0, [0; 4]]);
        // As much of it is filled as before, and only its rim is part see-through.
        let filled = |image: &image::RgbaImage| image.pixels().map(|pixel| f32::from(pixel.0[3]) / 255.0).sum::<f32>();
        assert!((filled(&sharp) / 16.0 / filled(&disc) - 1.0).abs() < 0.03);
        assert!(sharp.enumerate_pixels().all(|(x, y, pixel)| matches!(pixel.0[3], 0 | 255) || (x as f32 - 50.0).hypot(y as f32 - 50.0) > 32.0));
    }

    #[test]
    fn hardware_gpu_outranks_software_cpu_across_backends() {
        use wgpu::{Backend, DeviceType};
        assert!(super::adapter_rank(DeviceType::IntegratedGpu, Backend::Gl) > super::adapter_rank(DeviceType::Cpu, Backend::Vulkan));
        assert!(super::adapter_rank(DeviceType::VirtualGpu, Backend::Gl) > super::adapter_rank(DeviceType::Cpu, Backend::Vulkan));
        assert!(super::adapter_rank(DeviceType::DiscreteGpu, Backend::Vulkan) > super::adapter_rank(DeviceType::IntegratedGpu, Backend::Vulkan));
        assert!(super::adapter_rank(DeviceType::IntegratedGpu, Backend::Vulkan) > super::adapter_rank(DeviceType::IntegratedGpu, Backend::Gl));
    }

    #[test]
    fn downsample_2x_preserves_color_without_dark_alpha_bleed() {
        let mut src = image::RgbaImage::new(2, 2);
        src.put_pixel(0, 0, image::Rgba([255, 180, 210, 255]));
        src.put_pixel(1, 0, image::Rgba([0, 0, 0, 0]));
        src.put_pixel(0, 1, image::Rgba([0, 0, 0, 0]));
        src.put_pixel(1, 1, image::Rgba([0, 0, 0, 0]));
        let mip = super::downsample_2x_alpha_aware(&src);
        assert_eq!((mip.width(), mip.height()), (1, 1));
        assert_eq!(mip.get_pixel(0, 0).0, [255, 180, 210, 64]);
    }
}
