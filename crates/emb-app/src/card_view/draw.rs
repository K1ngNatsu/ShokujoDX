//! The drawing of the 3D view with the graphics card (P35 Milestone 1, the
//! trial, ADR 0370; the program of the card is `card.wgsl`).
//!
//! [`Card`] has the pipelines of a device and the textures of one block.
//! [`Stitches`] has the laid threads of a design on the card: one record for
//! each thread and the heights of their middle lines. [`Card::light`] makes
//! the light of a view ([`Lit`]) in blocks: each block draws the threads at
//! the detail (16 pixels for each mm or more), lights them and takes the
//! means. [`Card::overlay`] makes the picture for the canvas from it (the
//! same meaning as `sheen::overlay`), and [`Card::tilt`] the picture from an
//! angle.

use eframe::egui_wgpu::wgpu;
use emb_geom::{BBox, Point, math};
use emb_model::Rgb;
use emb_render::fabric::{FabricLook, Ground};
use emb_render::light::to_linear;
#[cfg(test)]
use emb_render::raster::Picture;
use emb_render::sheen;
use emb_render::surface::{DETAIL_PX_PER_MM, Laid, card};
use emb_render::thread3d::Lighting;
use emb_render::tilt::{Camera, MAX_TILT_DEG};

/// The side of the textures of a block, pixels of the detail.
pub const BLOCK: u32 = 2048;
/// The threads of a group: a block draws the groups that it meets.
const GROUP: usize = 256;
/// The bytes of a thread record.
const RECORD: usize = 48;
/// The most pixels of the detail in a pixel of the picture, on a side.
const MAX_SMALLER: f64 = 16.0;
/// The side of the picture of the fabric for the tilt view, pixels.
const FABRIC_SIDE: usize = 1024;
/// The most pixels of the picture of the pieces.
const MAX_PIECE_PIXELS: f64 = 16.0e6;
/// The detail of the batting of a quilt, pixels for each mm.
const LOFT_PPM: f64 = 8.0;

type F = wgpu::TextureFormat;

const DEPTH: F = F::Depth32Float;
/// The picture for the screen (egui wants the colors of the screen).
pub const PICTURE: F = F::Rgba8Unorm;
const LIT_THREAD: F = F::Rgba16Float;
const LIT_GROUND: F = F::Rgba8Unorm;
const RELIEF: F = F::R16Float;

/// What a binding of the program is.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    /// A texture that is read pixel by pixel.
    Load,
    /// A texture that is read between its pixels.
    Smooth,
    Sampler,
}

/// The bindings of group 1 of each entry point.
fn slots(entry: &str) -> &'static [(u32, Slot)] {
    use Slot::{Load, Sampler, Smooth};
    match entry {
        "base_fs" => &[(0, Load), (1, Load)],
        "base_cover_fs" => &[(0, Load), (2, Load)],
        "thread_fs" => &[(0, Load), (4, Load)],
        "resolve_fs" => &[(0, Load), (2, Load), (5, Load), (6, Load), (8, Load)],
        "hole_fs" => &[(3, Load)],
        "mean_first_fs" => &[(3, Load), (7, Load)],
        "mean_down_fs" | "room_across_fs" | "room_down_fs" => &[(9, Load)],
        "shade_fs" => &[
            (0, Load),
            (2, Load),
            (3, Load),
            (6, Load),
            (7, Load),
            (9, Smooth),
            (10, Load),
            (11, Load),
            (12, Sampler),
            (13, Smooth),
            (14, Sampler),
        ],
        "smaller_fs" => &[(3, Load), (15, Load), (16, Load)],
        "overlay_fs" => &[(15, Load), (16, Load)],
        "tilt_fs" => &[
            (12, Sampler),
            (14, Sampler),
            (15, Smooth),
            (16, Smooth),
            (17, Smooth),
            (18, Smooth),
            (19, Smooth),
            (20, Smooth),
        ],
        _ => &[],
    }
}

/// A pipeline and the layout of its textures.
struct Pass {
    pipeline: wgpu::RenderPipeline,
    slots: &'static [(u32, Slot)],
    layout: wgpu::BindGroupLayout,
}

/// The textures of one block.
struct Block {
    depth: wgpu::TextureView,
    tops: wgpu::TextureView,
    color: wgpu::TextureView,
    aux: wgpu::TextureView,
    open: wgpu::TextureView,
    holes: wgpu::TextureView,
    heights: wgpu::TextureView,
    means: [wgpu::TextureView; 2],
    thread: wgpu::TextureView,
    ground: wgpu::TextureView,
    bytes: u64,
}

/// The pipelines of the trial on one device.
pub struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    numbers: wgpu::BindGroupLayout,
    tilt_numbers: wgpu::BindGroupLayout,
    base: Pass,
    base_cover: Pass,
    threads: Pass,
    cover: Pass,
    resolve: Pass,
    holes: Pass,
    means: [Pass; 4],
    shade: Pass,
    smaller: Pass,
    overlay: Pass,
    tilt: Pass,
    clamp: wgpu::Sampler,
    repeat: wgpu::Sampler,
    block: Block,
}

/// The bytes of a texture.
fn texture_bytes(t: &wgpu::Texture) -> u64 {
    let pixel = u64::from(t.format().block_copy_size(None).unwrap_or(4));
    (0..t.mip_level_count())
        .map(|k| u64::from((t.width() >> k).max(1)) * u64::from((t.height() >> k).max(1)) * pixel)
        .sum()
}

fn texture(device: &wgpu::Device, w: u32, h: u32, format: F, mips: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("card view"),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// A texture that a pass draws and a later pass reads.
fn target(device: &wgpu::Device, w: u32, h: u32, format: F) -> wgpu::Texture {
    use wgpu::TextureUsages as U;
    let mut usage = U::RENDER_ATTACHMENT | U::TEXTURE_BINDING;
    if format == PICTURE {
        usage |= U::COPY_SRC;
    }
    texture(device, w, h, format, 1, usage)
}

fn view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&Default::default())
}

/// A texture with the rows `data` of `w` × `h` pixels.
fn filled(device: &wgpu::Device, queue: &wgpu::Queue, w: u32, h: u32, format: F, levels: &[Vec<u8>]) -> wgpu::Texture {
    use wgpu::TextureUsages as U;
    let t = texture(
        device,
        w,
        h,
        format,
        levels.len() as u32,
        U::TEXTURE_BINDING | U::COPY_DST,
    );
    let pixel = format.block_copy_size(None).unwrap_or(4);
    for (k, data) in levels.iter().enumerate() {
        let (lw, lh) = ((w >> k).max(1), (h >> k).max(1));
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: k as u32,
                ..t.as_image_copy()
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(lw * pixel),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: lw,
                height: lh,
                depth_or_array_layers: 1,
            },
        );
    }
    t
}

/// The bytes of 32-bit numbers.
fn bytes_of(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A number with 16 bits (halves; a number too large is the largest one).
fn half_bits(v: f32) -> u16 {
    let b = v.clamp(-65504.0, 65504.0).to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let e = ((b >> 23) & 0xFF) as i32 - 112;
    if e <= 0 {
        return sign;
    }
    // (A round up goes on into the exponent, as it must.)
    let m = ((b & 0x007F_FFFF) + 0x1000) >> 13;
    sign | (((e as u32) << 10) + m).min(0x7BFF) as u16
}

/// The number of the data `v` in the program, with a point.
fn literal(name: &str, v: f64) -> String {
    match name {
        "STONE" | "THREAD" | "METALLIC" | "GLOW" => format!("const {name}: i32 = {v:.0};\n"),
        _ => format!("const {name}: f32 = {v:?};\n"),
    }
}

/// The program of the card with the numbers of the engine.
fn program() -> String {
    let mut text: String = card::card_constants().iter().map(|(n, v)| literal(n, *v)).collect();
    text.push_str(include_str!("card.wgsl"));
    text
}

fn uniform_layout(device: &wgpu::Device, binding: u32) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("card view numbers"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// What a pass draws.
#[derive(Clone, Copy, PartialEq)]
enum Mesh {
    /// The full block.
    Full,
    /// A rectangle for each thread.
    Threads,
    /// Two squares for each thread (its needle holes).
    Holes,
}

fn multiply(op: wgpu::BlendOperation) -> wgpu::BlendState {
    let c = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::Src,
        operation: op,
    };
    wgpu::BlendState { color: c, alpha: c }
}

/// The smallest value stays (the needle holes).
fn smallest() -> wgpu::BlendState {
    let c = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Min,
    };
    wgpu::BlendState { color: c, alpha: c }
}

struct Builder<'a> {
    device: &'a wgpu::Device,
    module: wgpu::ShaderModule,
}

impl Builder<'_> {
    fn pass(
        &self,
        numbers: &wgpu::BindGroupLayout,
        entry: &str,
        mesh: Mesh,
        targets: &[(F, Option<wgpu::BlendState>)],
        depth: Option<wgpu::CompareFunction>,
    ) -> Pass {
        let slots = slots(entry);
        let entries: Vec<wgpu::BindGroupLayoutEntry> = slots
            .iter()
            .map(|&(binding, slot)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: match slot {
                    Slot::Sampler => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    _ => wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float {
                            filterable: slot == Slot::Smooth,
                        },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                },
                count: None,
            })
            .collect();
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(entry),
            entries: &entries,
        });
        let pipeline_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry),
            bind_group_layouts: &[Some(numbers), Some(&layout)],
            immediate_size: 0,
        });
        let targets: Vec<Option<wgpu::ColorTargetState>> = targets
            .iter()
            .map(|&(format, blend)| {
                Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })
            })
            .collect();
        let records = [Some(wgpu::VertexBufferLayout {
            array_stride: RECORD as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Uint32x4],
        })];
        let (vertex, buffers, topology) = match mesh {
            Mesh::Full => ("full_vs", &records[..0], wgpu::PrimitiveTopology::TriangleList),
            Mesh::Threads => ("thread_vs", &records[..], wgpu::PrimitiveTopology::TriangleStrip),
            Mesh::Holes => ("hole_vs", &records[..], wgpu::PrimitiveTopology::TriangleList),
        };
        let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &self.module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology,
                ..Default::default()
            },
            depth_stencil: depth.map(|compare| wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        Pass {
            pipeline,
            slots,
            layout,
        }
    }
}

/// The threads of a lay on the card.
pub struct Stitches {
    records: wgpu::Buffer,
    count: u32,
    /// The area of each group of [`GROUP`] threads.
    groups: Vec<BBox>,
    lines: wgpu::TextureView,
    /// The corner of the design: the records are from here (small numbers).
    corner: Point,
    /// The size of the design, mm.
    size: (f64, f64),
    top: f64,
    base: [wgpu::TextureView; 3],
    base_ppm: f64,
    loft: wgpu::TextureView,
    loft_ppm: f64,
    pile: wgpu::TextureView,
    fabric_span: (f64, f64),
    ground: Option<Ground>,
    pub bytes: u64,
}

impl Stitches {
    /// The area of the threads and the pieces.
    pub fn bounds(&self) -> BBox {
        BBox::new(
            self.corner,
            Point::new(self.corner.x + self.size.0, self.corner.y + self.size.1),
        )
    }
}

/// The light of the fabric for the tilt view: pictures of the mean light and
/// of its changes with the direction of the light.
pub struct FabricLight {
    parts: [wgpu::TextureView; 3],
    span: (f64, f64),
    pub bytes: u64,
}

/// The light of a view: for each pixel the light of the threads, of the
/// fabric and the mean height.
pub struct Lit {
    thread: wgpu::TextureView,
    ground: wgpu::TextureView,
    relief: wgpu::TextureView,
    /// The first pixel, mm, and the pixels for each mm.
    pub corner: Point,
    pub ppm: f64,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

/// A picture on the card.
pub struct Shot {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl Card {
    /// The pipelines on `device`. An error if the device cannot do it.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Card, String> {
        if device.limits().max_texture_dimension_2d < BLOCK {
            return Err(format!("the largest texture has less than {BLOCK} pixels"));
        }
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("card view"),
            source: wgpu::ShaderSource::Wgsl(program().into()),
        });
        let b = Builder { device, module };
        let numbers = uniform_layout(device, 0);
        let tilt_numbers = uniform_layout(device, 2);
        let one = |f: F| [(f, None)];
        let solid = [(F::Rgba8Unorm, None), (F::Rgba8Unorm, None), (F::R32Float, None)];
        let times = [(F::R8Unorm, Some(multiply(wgpu::BlendOperation::Add)))];
        let mean = one(F::Rgba16Float);
        use wgpu::CompareFunction as C;
        let lit = [(LIT_THREAD, None), (LIT_GROUND, None)];
        let small = [(LIT_THREAD, None), (LIT_GROUND, None), (RELIEF, None)];
        let clamp = |mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        let card = Card {
            base: b.pass(&numbers, "base_fs", Mesh::Full, &solid, Some(C::Always)),
            base_cover: b.pass(&numbers, "base_cover_fs", Mesh::Full, &times, None),
            threads: b.pass(&numbers, "thread_fs", Mesh::Threads, &solid, Some(C::GreaterEqual)),
            cover: b.pass(&numbers, "cover_fs", Mesh::Threads, &times, None),
            resolve: b.pass(&numbers, "resolve_fs", Mesh::Full, &one(F::R32Float), None),
            holes: b.pass(
                &numbers,
                "hole_fs",
                Mesh::Holes,
                &[(F::R8Unorm, Some(smallest()))],
                None,
            ),
            means: ["mean_first_fs", "mean_down_fs", "room_across_fs", "room_down_fs"]
                .map(|e| b.pass(&numbers, e, Mesh::Full, &mean, None)),
            shade: b.pass(&numbers, "shade_fs", Mesh::Full, &lit, None),
            smaller: b.pass(&numbers, "smaller_fs", Mesh::Full, &small, None),
            overlay: b.pass(&numbers, "overlay_fs", Mesh::Full, &one(PICTURE), None),
            tilt: b.pass(&tilt_numbers, "tilt_fs", Mesh::Full, &one(PICTURE), None),
            clamp: clamp(wgpu::AddressMode::ClampToEdge),
            repeat: clamp(wgpu::AddressMode::Repeat),
            block: Block::new(device),
            numbers,
            tilt_numbers,
            device: device.clone(),
            queue: queue.clone(),
        };
        match pollster::block_on(scope.pop()) {
            Some(e) => Err(e.to_string()),
            None => Ok(card),
        }
    }

    /// The memory of the textures of a block, bytes.
    pub fn block_bytes(&self) -> u64 {
        self.block.bytes
    }

    /// Waits until the card has done all its work (the measures).
    pub fn wait(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    fn uniform(&self, layout: &wgpu::BindGroupLayout, binding: u32, v: &[f32]) -> wgpu::BindGroup {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("card view numbers"),
            size: (v.len() * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, &bytes_of(v));
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("card view numbers"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    /// The textures of `pass`: those of `views` by the number of their
    /// binding.
    fn textures(&self, pass: &Pass, views: &[(u32, &wgpu::TextureView)]) -> wgpu::BindGroup {
        let entries: Vec<wgpu::BindGroupEntry> = pass
            .slots
            .iter()
            .map(|&(binding, _)| wgpu::BindGroupEntry {
                binding,
                resource: match binding {
                    12 => wgpu::BindingResource::Sampler(&self.clamp),
                    14 => wgpu::BindingResource::Sampler(&self.repeat),
                    _ => wgpu::BindingResource::TextureView(
                        views
                            .iter()
                            .find(|v| v.0 == binding)
                            .expect("each pass gets the textures of its slots")
                            .1,
                    ),
                },
            })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("card view textures"),
            layout: &pass.layout,
            entries: &entries,
        })
    }

    /// The stitches of `laid` on the fabric `ground` on the card. An error
    /// if they are too many for the textures of this card.
    pub fn stitches(&self, laid: &Laid, ground: Option<&Ground>) -> Result<Stitches, String> {
        let (device, queue) = (&self.device, &self.queue);
        let limits = device.limits();
        let bounds = laid.bounds();
        let corner = bounds.min;
        let threads = laid.card_threads();
        let count = threads.len();
        let mut records = Vec::with_capacity(count * RECORD);
        let mut heights: Vec<f32> = Vec::new();
        let mut groups: Vec<BBox> = Vec::with_capacity(count.div_ceil(GROUP));
        for (i, t) in threads.enumerate() {
            let floats = [
                t.a.x - corner.x,
                t.a.y - corner.y,
                t.dir.0,
                t.dir.1,
                t.len,
                t.half,
                t.cord_at.unwrap_or(0.0),
                t.pitch,
            ];
            for f in floats {
                records.extend_from_slice(&(f as f32).to_le_bytes());
            }
            // The direction from -1 to 1 as 0 to 1, in two bytes.
            let axis = t.axis.map(|v| ((f64::from(v) / 127.0 + 1.0) * 127.5).round() as u8);
            let data = [
                heights.len() as u32,
                t.z.len() as u32,
                u32::from_le_bytes([t.color[0], t.color[1], t.color[2], t.material]),
                u32::from_le_bytes([axis[0], axis[1], u8::from(t.cord_at.is_some()), 0]),
            ];
            for d in data {
                records.extend_from_slice(&d.to_le_bytes());
            }
            heights.extend_from_slice(t.z);
            match groups.get_mut(i / GROUP) {
                Some(b) => *b = b.union(t.bbox),
                None => groups.push(t.bbox),
            }
        }
        if records.len() as u64 > limits.max_buffer_size {
            return Err("too many stitches for a buffer of this graphics card".into());
        }
        let w = limits.max_texture_dimension_2d.min(8192);
        let h = (heights.len() as u32).div_ceil(w).max(1);
        if h > limits.max_texture_dimension_2d {
            return Err("too many stitches for a texture of this graphics card".into());
        }
        heights.resize((w * h) as usize, 0.0);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("card view threads"),
            size: records.len().max(RECORD) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &records);
        let lines = filled(device, queue, w, h, F::R32Float, &[bytes_of(&heights)]);
        let mut bytes = records.len() as u64 + texture_bytes(&lines);
        // What is not thread.
        let mut base_ppm = 0.0;
        let mut base = [F::R32Float, F::Rgba8Unorm, F::Rg8Unorm].map(|f| {
            filled(
                device,
                queue,
                1,
                1,
                f,
                &[vec![0; f.block_copy_size(None).unwrap_or(4) as usize]],
            )
        });
        if laid.has_pieces() {
            let area = bounds.width() * bounds.height();
            let side = f64::from(limits.max_texture_dimension_2d) / bounds.width().max(bounds.height());
            base_ppm = 32.0f64
                .min((MAX_PIECE_PIXELS / area.max(1e-9)).sqrt())
                .min(side * 0.999);
            let s = laid.pieces_surface(bounds, base_ppm);
            let n = (s.width * s.height) as usize;
            let (mut z, mut color, mut part) = (
                Vec::with_capacity(n),
                Vec::with_capacity(4 * n),
                Vec::with_capacity(2 * n),
            );
            for y in 0..s.height {
                for x in 0..s.width {
                    let (t, i) = s.at(x, y);
                    z.push(t.height[i]);
                    let c = t.color[i];
                    color.extend_from_slice(&[c[0], c[1], c[2], t.material[i]]);
                    part.extend_from_slice(&[t.cover[i], t.behind[i]]);
                }
            }
            base = [
                filled(device, queue, s.width, s.height, F::R32Float, &[bytes_of(&z)]),
                filled(device, queue, s.width, s.height, F::Rgba8Unorm, &[color]),
                filled(device, queue, s.width, s.height, F::Rg8Unorm, &[part]),
            ];
        }
        bytes += base.iter().map(texture_bytes).sum::<u64>();
        // The batting of a quilt.
        let mut loft_ppm = 0.0;
        let mut top = laid.top();
        let mut loft = filled(device, queue, 1, 1, F::R32Float, &[vec![0; 4]]);
        if let Some(g) = ground.filter(|g| g.loft_mm > 0.0) {
            loft_ppm =
                LOFT_PPM.min(f64::from(limits.max_texture_dimension_2d) / bounds.width().max(bounds.height()) * 0.99);
            let (lw, lh) = (
                (bounds.width() * loft_ppm).ceil().max(1.0) as u32,
                (bounds.height() * loft_ppm).ceil().max(1.0) as u32,
            );
            let v = laid.loft_in(bounds, loft_ppm, lw as usize, lh as usize, g.loft_mm);
            loft = filled(device, queue, lw, lh, F::R32Float, &[bytes_of(&v)]);
            top += g.loft_mm;
        }
        bytes += texture_bytes(&loft);
        // The pile.
        let mut span = (1.0, 1.0);
        let mut pile = filled(device, queue, 1, 1, F::R8Unorm, &[vec![0]]);
        if let Some(g) = ground.filter(|g| g.sinks()) {
            span = fabric_span(g.fabric.repeat);
            let n = FABRIC_SIDE;
            let rows = rows(n, |y, x| {
                (g.fabric.height_at(
                    (x as f64 + 0.5) / n as f64 * span.0,
                    (y as f64 + 0.5) / n as f64 * span.1,
                ) * 255.0)
                    .round() as u8
            });
            pile = filled(device, queue, n as u32, n as u32, F::R8Unorm, &[rows]);
        }
        bytes += texture_bytes(&pile);
        Ok(Stitches {
            records: buffer,
            count: count as u32,
            groups,
            lines: view(&lines),
            corner,
            size: (bounds.width(), bounds.height()),
            top,
            base: base.each_ref().map(view),
            base_ppm,
            loft: view(&loft),
            loft_ppm,
            pile: view(&pile),
            fabric_span: span,
            ground: ground.cloned(),
            bytes,
        })
    }

    /// The light of the fabric `look` of the color `color` for the tilt view,
    /// for the height and the strength of the light `lighting`.
    pub fn fabric_light(&self, look: &FabricLook, color: Rgb, lighting: &Lighting) -> FabricLight {
        let fabric = look.fabric();
        let span = fabric_span(fabric.repeat);
        let lin = |c: Rgb| [c.0, c.1, c.2].map(to_linear);
        let (c1, c2) = (lin(color), look.mix.map(lin));
        let shades = [0.0, 90.0, 180.0, 270.0].map(|azimuth_deg| {
            fabric.shade(&Lighting {
                azimuth_deg,
                ..*lighting
            })
        });
        let n = FABRIC_SIDE;
        let texel = span.0.max(span.1) / n as f64;
        let four = rows(n, |y, x| {
            let (x, y) = (
                (x as f64 + 0.5) / n as f64 * span.0,
                (y as f64 + 0.5) / n as f64 * span.1,
            );
            shades.each_ref().map(|s| s.color(c1, c2, x, y, texel))
        });
        // The light in the direction `a`: mean + cosine × cos a + sine × sin a.
        // The parts of the four pictures in each of them.
        let parts = [[0.25; 4], [0.5, 0.0, -0.5, 0.0], [0.0, 0.5, 0.0, -0.5]];
        let mut bytes = 0;
        let parts = parts.map(|part: [f64; 4]| {
            let mut level: Vec<[f32; 3]> = four
                .iter()
                .map(|s| [0, 1, 2].map(|k| (0..4).map(|j| part[j] * s[j][k]).sum::<f64>() as f32))
                .collect();
            let mut levels = Vec::new();
            let mut side = n;
            loop {
                levels.push(
                    level
                        .iter()
                        .flat_map(|c| [c[0], c[1], c[2], 1.0])
                        .flat_map(|v| half_bits(v).to_le_bytes())
                        .collect::<Vec<u8>>(),
                );
                if side == 1 {
                    break;
                }
                let half = side / 2;
                level = (0..half * half)
                    .map(|i| {
                        let (x, y) = (2 * (i % half), 2 * (i / half));
                        let at = |dx: usize, dy: usize| level[(y + dy) * side + x + dx];
                        [0, 1, 2].map(|k| (at(0, 0)[k] + at(1, 0)[k] + at(0, 1)[k] + at(1, 1)[k]) / 4.0)
                    })
                    .collect();
                side = half;
            }
            let t = filled(&self.device, &self.queue, n as u32, n as u32, F::Rgba16Float, &levels);
            bytes += texture_bytes(&t);
            view(&t)
        });
        FabricLight { parts, span, bytes }
    }

    /// The light of the picture of `width` × `height` pixels at `ppm` whose
    /// first pixel begins at `corner`, made with at least `detail` pixels for
    /// each mm.
    #[allow(clippy::too_many_arguments)]
    pub fn light(
        &self,
        s: &Stitches,
        lighting: &Lighting,
        corner: Point,
        ppm: f64,
        width: u32,
        height: u32,
        detail: f64,
    ) -> Lit {
        let device = &self.device;
        let textures = [LIT_THREAD, LIT_GROUND, RELIEF].map(|f| target(device, width, height, f));
        let lit = Lit {
            thread: view(&textures[0]),
            ground: view(&textures[1]),
            relief: view(&textures[2]),
            corner,
            ppm,
            width,
            height,
            bytes: textures.iter().map(texture_bytes).sum(),
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            // The parts with no block have no threads and all the light.
            let clear = wgpu::Color {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            };
            let _ = begin(
                &mut encoder,
                &[
                    (&lit.thread, Some(wgpu::Color::TRANSPARENT)),
                    (&lit.ground, Some(clear)),
                    (&lit.relief, Some(wgpu::Color::TRANSPARENT)),
                ],
                None,
            );
        }
        let ss = (detail / ppm - 1e-9).ceil().clamp(1.0, MAX_SMALLER);
        let fine = ppm * ss;
        let apron_mm = emb_render::surface::apron_for(lighting, s.top, s.ground.as_ref());
        let most = f64::from(BLOCK) / 2.0 - 32.0;
        let apron = (apron_mm * fine).ceil().min(most);
        // The pixels of the picture that the design and its shadows reach.
        let b = s.bounds().expand(apron_mm);
        let px = |v: f64, o: f64, n: u32| ((v - o) * ppm).clamp(0.0, f64::from(n));
        let (x0, x1) = (
            px(b.min.x, corner.x, width).floor(),
            px(b.max.x, corner.x, width).ceil(),
        );
        let (y0, y1) = (
            px(b.min.y, corner.y, height).floor(),
            px(b.max.y, corner.y, height).ceil(),
        );
        let side = ((f64::from(BLOCK) - 2.0 * apron) / ss).floor().max(1.0);
        let groups = self.groups(s);
        let mut y = y0;
        while y < y1 {
            let bh = side.min(y1 - y);
            let mut x = x0;
            while x < x1 {
                let bw = side.min(x1 - x);
                self.block(&mut encoder, s, lighting, &lit, &groups, (x, y, bw, bh), ss, apron);
                x += side;
            }
            y += side;
        }
        self.queue.submit([encoder.finish()]);
        lit
    }

    /// The textures of the passes of a block.
    fn groups(&self, s: &Stitches) -> Groups {
        let b = &self.block;
        let [z, color, part] = &s.base;
        Groups {
            base: self.textures(&self.base, &[(0, z), (1, color)]),
            base_cover: self.textures(&self.base_cover, &[(0, z), (2, part)]),
            threads: self.textures(&self.threads, &[(0, z), (4, &s.lines)]),
            cover: self.textures(&self.cover, &[]),
            resolve: self.textures(
                &self.resolve,
                &[(0, z), (2, part), (5, &b.tops), (6, &b.color), (8, &s.loft)],
            ),
            holes: self.textures(&self.holes, &[(3, &b.heights)]),
            means: [
                self.textures(&self.means[0], &[(3, &b.heights), (7, &b.open)]),
                self.textures(&self.means[1], &[(9, &b.means[0])]),
                self.textures(&self.means[2], &[(9, &b.means[1])]),
                self.textures(&self.means[3], &[(9, &b.means[0])]),
            ],
            shade: self.textures(
                &self.shade,
                &[
                    (0, z),
                    (2, part),
                    (3, &b.heights),
                    (6, &b.color),
                    (7, &b.open),
                    (9, &b.means[1]),
                    (10, &b.aux),
                    (11, &b.holes),
                    (13, &s.pile),
                ],
            ),
            smaller: self.textures(&self.smaller, &[(3, &b.heights), (15, &b.thread), (16, &b.ground)]),
        }
    }

    /// The passes of one block: the pixels `x`, `y`, `w`, `h` of `lit`.
    #[allow(clippy::too_many_arguments)]
    fn block(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        s: &Stitches,
        lighting: &Lighting,
        lit: &Lit,
        groups: &Groups,
        (x, y, w, h): (f64, f64, f64, f64),
        ss: f64,
        apron: f64,
    ) {
        let ppm = lit.ppm * ss;
        let (dw, dh) = (w * ss + 2.0 * apron, h * ss + 2.0 * apron);
        let origin = (
            lit.corner.x + x / lit.ppm - apron / ppm - s.corner.x,
            lit.corner.y + y / lit.ppm - apron / ppm - s.corner.y,
        );
        // The means are made with about the detail of the engine, or less.
        let m = (ppm / DETAIL_PX_PER_MM).round().max(1.0);
        let z_range = s.top.max(1.0) + 3.0;
        let numbers = numbers(s, lighting, origin, ppm, ss, (dw, dh), m, apron, (x, y), z_range);
        let numbers = self.uniform(&self.numbers, 0, &numbers);
        // The threads near the block.
        let area = BBox::new(
            Point::new(s.corner.x + origin.0, s.corner.y + origin.1),
            Point::new(s.corner.x + origin.0 + dw / ppm, s.corner.y + origin.1 + dh / ppm),
        )
        .expand(1.0 / ppm);
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        for (k, _) in s.groups.iter().enumerate().filter(|(_, b)| b.intersects(&area)) {
            let (from, to) = ((k * GROUP) as u32, (((k + 1) * GROUP) as u32).min(s.count));
            match ranges.last_mut() {
                Some(r) if r.1 == from => r.1 = to,
                _ => ranges.push((from, to)),
            }
        }
        let (dw, dh) = (dw as f32, dh as f32);
        let stitches = |pass: &mut wgpu::RenderPass<'_>, vertices: u32| {
            for &(from, to) in &ranges {
                // (Not a first instance: WebGL2 does not have it.)
                pass.set_vertex_buffer(0, s.records.slice(u64::from(from) * RECORD as u64..));
                pass.draw(0..vertices, 0..to - from);
            }
        };
        let b = &self.block;
        let none = Some(wgpu::Color::TRANSPARENT);
        {
            let zero = (1.5 / z_range) as f32;
            let mut pass = begin(
                encoder,
                &[(&b.color, none), (&b.aux, none), (&b.tops, none)],
                Some((&b.depth, zero)),
            );
            pass.set_viewport(0.0, 0.0, dw, dh, 0.0, 1.0);
            if s.base_ppm > 0.0 {
                self.base.on(&mut pass, &numbers, &groups.base);
                pass.draw(0..3, 0..1);
            }
            self.threads.on(&mut pass, &numbers, &groups.threads);
            stitches(&mut pass, 4);
        }
        {
            let mut pass = begin(encoder, &[(&b.open, Some(wgpu::Color::WHITE))], None);
            pass.set_viewport(0.0, 0.0, dw, dh, 0.0, 1.0);
            if s.base_ppm > 0.0 {
                self.base_cover.on(&mut pass, &numbers, &groups.base_cover);
                pass.draw(0..3, 0..1);
            }
            self.cover.on(&mut pass, &numbers, &groups.cover);
            stitches(&mut pass, 4);
        }
        let mut full = |pass: &Pass, group: &wgpu::BindGroup, targets: &[&wgpu::TextureView], w: f32, h: f32| {
            let targets: Vec<_> = targets.iter().map(|t| (*t, none)).collect();
            let mut p = begin(encoder, &targets, None);
            p.set_viewport(0.0, 0.0, w, h, 0.0, 1.0);
            pass.on(&mut p, &numbers, group);
            p.draw(0..3, 0..1);
        };
        full(&self.resolve, &groups.resolve, &[&b.heights], dw, dh);
        let (mw, mh) = ((dw / m as f32).ceil(), (dh / m as f32).ceil());
        for (k, pass) in self.means.iter().enumerate() {
            full(pass, &groups.means[k], &[&b.means[k % 2]], mw, mh);
        }
        {
            let mut pass = begin(encoder, &[(&b.holes, Some(wgpu::Color::WHITE))], None);
            pass.set_viewport(0.0, 0.0, dw, dh, 0.0, 1.0);
            if Ground::hole(s.ground.as_ref()).1 > 0.0 {
                self.holes.on(&mut pass, &numbers, &groups.holes);
                stitches(&mut pass, 12);
            }
        }
        let mut p = begin(encoder, &[(&b.thread, none), (&b.ground, none)], None);
        p.set_viewport(0.0, 0.0, dw, dh, 0.0, 1.0);
        self.shade.on(&mut p, &numbers, &groups.shade);
        p.draw(0..3, 0..1);
        drop(p);
        // The pixels of the picture.
        let mut p = begin(
            encoder,
            &[(&lit.thread, None), (&lit.ground, None), (&lit.relief, None)],
            None,
        );
        p.set_viewport(0.0, 0.0, lit.width as f32, lit.height as f32, 0.0, 1.0);
        p.set_scissor_rect(x as u32, y as u32, w as u32, h as u32);
        self.smaller.on(&mut p, &numbers, &groups.smaller);
        p.draw(0..3, 0..1);
    }

    /// A picture of `w` × `h` pixels to draw on.
    pub fn shot(&self, w: u32, h: u32) -> Shot {
        let texture = target(&self.device, w, h, PICTURE);
        let view = view(&texture);
        Shot { texture, view }
    }

    /// The picture of `lit` to put over the fabric, in `shot` (the size of
    /// `lit`).
    pub fn overlay(&self, s: &Stitches, lighting: &Lighting, lit: &Lit, shot: &Shot) {
        let v = numbers(
            s,
            lighting,
            (0.0, 0.0),
            lit.ppm,
            1.0,
            (1.0, 1.0),
            1.0,
            0.0,
            (0.0, 0.0),
            1.0,
        );
        let numbers = self.uniform(&self.numbers, 0, &v);
        let group = self.textures(&self.overlay, &[(15, &lit.thread), (16, &lit.ground)]);
        self.picture(&self.overlay, &numbers, &group, shot);
    }

    fn picture(&self, pass: &Pass, numbers: &wgpu::BindGroup, group: &wgpu::BindGroup, shot: &Shot) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut p = begin(&mut encoder, &[(&shot.view, Some(wgpu::Color::TRANSPARENT))], None);
            pass.on(&mut p, numbers, group);
            p.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }

    /// The picture of `lit` from `camera` in `shot`, with `back` where the
    /// design is not, as `tilt::project`. `lighting`: the light on the design
    /// (`Lighting::turned`). `rays` for each pixel: 1 or 4.
    #[allow(clippy::too_many_arguments)]
    pub fn tilt(
        &self,
        s: &Stitches,
        lit: &Lit,
        fabric: Option<&FabricLight>,
        lighting: &Lighting,
        camera: &Camera,
        back: [u8; 3],
        rays: u32,
        shot: &Shot,
    ) {
        let (st, ct) = math::sin_cos_deg(camera.turn_deg);
        let (sv, cv) = math::sin_cos_deg(camera.tilt_deg.clamp(0.0, MAX_TILT_DEG));
        let (sa, ca) = math::sin_cos_deg(lighting.azimuth_deg);
        let span = fabric.map_or((1.0, 1.0), |f| f.span);
        let texels = FABRIC_SIDE as f64 / span.0.max(span.1) / camera.px_per_mm.max(1e-6);
        let v = [
            camera.center.x - lit.corner.x,
            camera.center.y - lit.corner.y,
            f64::from(shot.texture.width()),
            f64::from(shot.texture.height()),
            ct,
            st,
            sv,
            cv,
            camera.px_per_mm,
            camera.lift.max(0.0),
            s.top,
            if s.base_ppm > 0.0 { -1.0 } else { 0.0 },
            lit.ppm,
            f64::from(rays),
            lit.corner.x.rem_euclid(span.0),
            lit.corner.y.rem_euclid(span.1),
            span.0,
            span.1,
            f64::from(u8::from(fabric.is_some())),
            f64::from(u8::from(lighting.lights_off)),
            // The light turns clockwise on the design as its angle grows (y
            // goes down), so the pictures of the fabric have the same angle.
            ca,
            sa,
            texels.max(1.0).log2(),
            0.0,
            f64::from(back[0]) / 255.0,
            f64::from(back[1]) / 255.0,
            f64::from(back[2]) / 255.0,
            1.0,
        ];
        let numbers = self.uniform(&self.tilt_numbers, 2, &v.map(|v| v as f32));
        let dummy = &s.base[1];
        let parts = fabric.map_or([dummy; 3], |f| f.parts.each_ref());
        let group = self.textures(
            &self.tilt,
            &[
                (15, &lit.thread),
                (16, &lit.ground),
                (17, &lit.relief),
                (18, parts[0]),
                (19, parts[1]),
                (20, parts[2]),
            ],
        );
        self.picture(&self.tilt, &numbers, &group, shot);
    }

    /// Reads a picture back from the card.
    #[cfg(test)]
    pub fn read(&self, shot: &Shot) -> Result<Picture, String> {
        let (w, h) = (shot.texture.width(), shot.texture.height());
        let row = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("card view picture"),
            size: u64::from(row) * u64::from(h),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            shot.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            shot.texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.wait();
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        let data = buffer.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let at = (y * row) as usize;
            rgba.extend_from_slice(&data[at..at + (w * 4) as usize]);
        }
        Ok(Picture {
            width: w,
            height: h,
            rgba,
        })
    }
}

/// The bind groups of the textures of the passes of a block.
struct Groups {
    base: wgpu::BindGroup,
    base_cover: wgpu::BindGroup,
    threads: wgpu::BindGroup,
    cover: wgpu::BindGroup,
    resolve: wgpu::BindGroup,
    holes: wgpu::BindGroup,
    means: [wgpu::BindGroup; 4],
    shade: wgpu::BindGroup,
    smaller: wgpu::BindGroup,
}

impl Pass {
    fn on(&self, pass: &mut wgpu::RenderPass<'_>, numbers: &wgpu::BindGroup, textures: &wgpu::BindGroup) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, numbers, &[]);
        pass.set_bind_group(1, textures, &[]);
    }
}

impl Block {
    fn new(device: &wgpu::Device) -> Block {
        let mut bytes = 0;
        let mut make = |f: F| {
            let t = target(device, BLOCK, BLOCK, f);
            bytes += texture_bytes(&t);
            view(&t)
        };
        let mut b = Block {
            depth: make(DEPTH),
            tops: make(F::R32Float),
            color: make(F::Rgba8Unorm),
            aux: make(F::Rgba8Unorm),
            open: make(F::R8Unorm),
            holes: make(F::R8Unorm),
            heights: make(F::R32Float),
            means: [make(F::Rgba16Float), make(F::Rgba16Float)],
            thread: make(LIT_THREAD),
            ground: make(LIT_GROUND),
            bytes: 0,
        };
        b.bytes = bytes;
        b
    }
}

/// Starts a pass that draws on `targets` (with a color: cleared first) and on
/// the depths.
fn begin<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    targets: &[(&wgpu::TextureView, Option<wgpu::Color>)],
    depth: Option<(&wgpu::TextureView, f32)>,
) -> wgpu::RenderPass<'e> {
    let targets: Vec<Option<wgpu::RenderPassColorAttachment>> = targets
        .iter()
        .map(|(view, clear)| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear),
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("card view"),
        color_attachments: &targets,
        depth_stencil_attachment: depth.map(|(view, clear)| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}

/// The numbers of a block (the struct `U` of the program).
#[allow(clippy::too_many_arguments)]
fn numbers(
    s: &Stitches,
    lighting: &Lighting,
    origin: (f64, f64),
    ppm: f64,
    ss: f64,
    size: (f64, f64),
    m: f64,
    apron: f64,
    place: (f64, f64),
    z_range: f64,
) -> Vec<f32> {
    let [(l0, w0), (l1, w1)] = lighting.lights();
    let hole = Ground::hole(s.ground.as_ref());
    let pile = s
        .ground
        .as_ref()
        .filter(|g| g.sinks())
        .map_or(0.0, |g| g.fabric.pile_mm());
    let lace = s.ground.as_ref().is_some_and(|g| g.lace);
    let yes = |b: bool| f64::from(u8::from(b));
    let mut v = vec![
        origin.0,
        origin.1,
        ppm,
        ss,
        size.0,
        size.1,
        m,
        s.top,
        l0[0],
        l0[1],
        l0[2],
        w0,
        l1[0],
        l1[1],
        l1[2],
        w1,
        lighting.strength.clamp(0.0, 1.0),
        yes(lighting.shadows),
        yes(lighting.lights_off),
        yes(lace),
        hole.0,
        hole.1,
        pile,
        s.loft_ppm,
        s.base_ppm,
        z_range,
        s.corner.x.rem_euclid(s.fabric_span.0),
        s.corner.y.rem_euclid(s.fabric_span.1),
        s.fabric_span.0,
        s.fabric_span.1,
        apron,
        apron,
        place.0,
        place.1,
        0.0,
        0.0,
    ];
    v.extend(sheen::card_kinds(lighting).into_iter().flatten());
    v.into_iter().map(|v| v as f32).collect()
}

/// The size of the picture of a fabric that repeats with no seam, mm.
fn fabric_span(repeat: (f64, f64)) -> (f64, f64) {
    let n = emb_render::fabric::SPAN as f64;
    (repeat.0 * n, repeat.1 * n)
}

/// `n` × `n` values, row by row, on all processors: `f(y, x)`.
fn rows<T: Send>(n: usize, f: impl Fn(usize, usize) -> T + Sync) -> Vec<T> {
    let workers = std::thread::available_parallelism().map_or(1, usize::from).min(n);
    let per = n.div_ceil(workers);
    let f = &f;
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..workers)
            .map(|k| {
                scope.spawn(move || {
                    let mut out = Vec::with_capacity(per * n);
                    for y in k * per..((k + 1) * per).min(n) {
                        out.extend((0..n).map(|x| f(y, x)));
                    }
                    out
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().expect("a row of a picture is made with no error"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_are_the_numbers() {
        for (v, bits) in [
            (0.0, 0),
            (1.0, 0x3C00),
            (-2.0, 0xC000),
            (0.5, 0x3800),
            (65504.0, 0x7BFF),
            (1e9, 0x7BFF),
            (0.333_25, 0x3555),
        ] {
            assert_eq!(half_bits(v), bits, "{v}");
        }
    }

    #[test]
    fn the_program_has_each_number_of_the_engine() {
        let text = program();
        for (name, _) in card::card_constants() {
            assert!(text.matches(name).count() >= 2, "{name} is not used");
        }
        // Whole numbers get a point (a number of the card is not a count).
        assert!(literal("AMBIENT", 1.0).contains("1.0"));
    }
}
