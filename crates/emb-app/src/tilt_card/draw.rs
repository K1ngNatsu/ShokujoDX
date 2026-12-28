//! The drawing of the moving tilt view with the graphics card (ADR 0371; the
//! program of the card is `card.wgsl`).
//!
//! [`Card`] has the two pipelines of a device. [`Loaded`] is a surface of
//! the engine on the card, pixel by pixel, with the light of its fabric.
//! [`Card::picture`] makes the light of the surface when the light is another
//! one (`sheen::light`) and the picture from the point of view
//! (`tilt::project`). Each error of the card comes back as an `Err`: no error
//! goes to the graphics library, which stops the program.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use eframe::egui_wgpu::wgpu;
use emb_geom::{Point, math};
use emb_model::Rgb;
use emb_render::fabric::FabricLook;
use emb_render::light::{to_linear, to_srgb};
use emb_render::sheen;
use emb_render::surface::{Surface, Tile};
use emb_render::thread3d::Lighting;
use emb_render::tilt::{Camera, MAX_TILT_DEG};

type F = wgpu::TextureFormat;

/// The colors of the screen (egui wants them so).
pub const PICTURE: F = F::Rgba8Unorm;
/// The most places of a surface that one picture may look at (pixels, rays
/// and steps) while the speed of the card is not known. A picture that needs
/// seconds could stop the driver.
const FIRST_LOOKS: f64 = 6.0e8;
/// The most time of a picture with one ray, and of one with four, ms, by the
/// speed of the card.
const ONE_RAY_MS: f64 = 100.0;
const FOUR_RAYS_MS: f64 = 25.0;
/// The longest wait for a picture.
/// (Tests run many at a time, and also with the software adapter.)
pub const LONGEST: Duration = Duration::from_millis(if cfg!(test) { 60_000 } else { 250 });

/// The fabric under the stitches: its color and its look.
pub type Under = Option<(Rgb, FabricLook)>;

/// The pipelines of a device.
pub struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    light: Pass,
    tilt: Pass,
    repeat: wgpu::Sampler,
    /// The most places that it looked at in a millisecond.
    speed: AtomicU64,
}

/// How a picture is drawn (see [`Card::plan`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    /// The size of the picture is this part of the view, on each side.
    pub part: f64,
    /// The rays for each pixel, 1 or 4.
    pub rays: u32,
}

struct Pass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// The light of a fabric in all directions of the light.
#[derive(Clone)]
pub struct FabricLight {
    key: String,
    a: wgpu::TextureView,
    b: wgpu::TextureView,
    span: (f64, f64),
    side: usize,
}

/// A surface on the card.
pub struct Loaded {
    /// The surface that it was made from (its address says which one).
    pub surface: Arc<Surface>,
    /// The fabric under it.
    pub under: Under,
    /// The light that its fabric is for (from any direction).
    pub light: Lighting,
    maps: [wgpu::TextureView; 6],
    pub fabric: Option<FabricLight>,
    cloth: Option<wgpu::TextureView>,
    empty: wgpu::TextureView,
    /// The surface in the light `lit_for`.
    lit: wgpu::TextureView,
    lit_for: Option<Lighting>,
    top: f64,
}

/// A picture on the card.
pub struct Shot {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

/// What a picture cost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    /// The time until the card was ready, ms (`None`: not measured; infinity:
    /// longer than [`LONGEST`]).
    pub ms: Option<f64>,
    /// The light was made again.
    pub lit: bool,
}

/// Runs `f` and gives the first error of the card in it.
fn guarded<T>(device: &wgpu::Device, f: impl FnOnce() -> T) -> Result<T, String> {
    use wgpu::ErrorFilter as E;
    let scopes = [E::Validation, E::OutOfMemory, E::Internal].map(|e| device.push_error_scope(e));
    let out = f();
    // The scopes end in the other order.
    let mut error = None;
    for s in scopes.into_iter().rev() {
        if let Some(e) = pollster::block_on(s.pop()) {
            error = Some(e.to_string());
        }
    }
    error.map_or(Ok(out), Err)
}

/// An error of the graphics library, for a test.
#[cfg(test)]
pub fn error_for_a_test(device: &wgpu::Device) -> Result<(), String> {
    guarded(device, || {
        let _ = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::MAX / 2,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
    })
}

#[cfg(test)]
impl FabricLight {
    /// The memory of its two pictures and their zoom levels.
    pub fn bytes(&self) -> usize {
        self.side * self.side * 16 * 4 / 3
    }
}

/// The light `l` with no direction: the light of a fabric on the card is for
/// all directions.
pub fn any_direction(l: &Lighting) -> Lighting {
    Lighting { azimuth_deg: 0.0, ..*l }
}

/// The number `v` with the name `name` in the program, with a point if it is
/// not a kind of material.
fn literal(name: &str, v: f64) -> String {
    match name {
        "STONE" | "THREAD" | "METALLIC" | "GLOW" => format!("const {name}: i32 = {v:.0};\n"),
        _ => format!("const {name}: f32 = {v:?};\n"),
    }
}

/// The program of the card with the numbers of the engine.
fn program() -> String {
    let mut text: String = emb_render::tilt::card_constants()
        .iter()
        .map(|(n, v)| literal(n, *v))
        .collect();
    text.push_str(include_str!("card.wgsl"));
    text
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

fn bytes_of(v: &[f64]) -> Vec<u8> {
    v.iter().flat_map(|x| (*x as f32).to_le_bytes()).collect()
}

/// `n` × `n` values, row by row, on all processors: `f(x, y)`.
fn square<T: Send>(n: usize, f: impl Fn(usize, usize) -> T + Sync) -> Vec<T> {
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .clamp(1, n.max(1));
    let per = n.div_ceil(workers).max(1);
    let f = &f;
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..workers)
            .map(|k| {
                scope.spawn(move || {
                    let mut out = Vec::with_capacity(per * n);
                    for y in k * per..((k + 1) * per).min(n) {
                        out.extend((0..n).map(|x| f(x, y)));
                    }
                    out
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().expect("a row of the light is made with no error"))
            .collect()
    })
}

impl Card {
    /// The pipelines on `device`.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Card, String> {
        guarded(device, || {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("tilt view"),
                source: wgpu::ShaderSource::Wgsl(program().into()),
            });
            Card {
                light: Pass::new(device, &module, "light_fs", 9, &[7, 8], Some(10)),
                tilt: Pass::new(device, &module, "tilt_fs", 2, &[], None),
                repeat: device.create_sampler(&wgpu::SamplerDescriptor {
                    address_mode_u: wgpu::AddressMode::Repeat,
                    address_mode_v: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    ..Default::default()
                }),
                device: device.clone(),
                queue: queue.clone(),
                speed: AtomicU64::new(0),
            }
        })
    }

    fn texture(&self, w: u32, h: u32, levels: u32, format: F, usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tilt view"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    }

    /// Puts the rows `data` of `w` × `h` pixels at (`x`, `y`) of `t`.
    fn write(&self, t: &wgpu::Texture, level: u32, (x, y): (u32, u32), (w, h): (u32, u32), data: &[u8]) {
        let pixel = t.format().block_copy_size(None).unwrap_or(4);
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: level,
                origin: wgpu::Origin3d { x, y, z: 0 },
                ..t.as_image_copy()
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * pixel),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }

    /// A picture of `w` × `h` pixels to draw on.
    pub fn shot(&self, w: u32, h: u32) -> Result<Shot, String> {
        self.fits(w, h)?;
        guarded(&self.device, || {
            use wgpu::TextureUsages as U;
            let usage = U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC;
            let texture = self.texture(w, h, 1, PICTURE, usage);
            let view = texture.create_view(&Default::default());
            Shot { texture, view }
        })
    }

    /// An error if a texture of this card does not have `w` × `h` pixels.
    fn fits(&self, w: u32, h: u32) -> Result<(), String> {
        let most = self.device.limits().max_texture_dimension_2d;
        if w == 0 || h == 0 || w > most || h > most {
            return Err(format!("{w} × {h} pixels do not fit in a texture ({most})"));
        }
        Ok(())
    }

    /// Puts `surface` and the light of its fabric on the card (a thread does
    /// it: it takes longer than a frame). `lighting`: the light of the room;
    /// its direction does not matter. `before`: its light of the fabric is
    /// used again if it is the same.
    pub fn load(
        &self,
        surface: &Arc<Surface>,
        under: &Under,
        lighting: &Lighting,
        before: Option<&FabricLight>,
    ) -> Result<Loaded, String> {
        let s = surface;
        self.fits(s.width, s.height)?;
        guarded(&self.device, || {
            use wgpu::TextureUsages as U;
            let usage = U::TEXTURE_BINDING | U::COPY_DST;
            let all = [
                F::Rgba8Unorm,
                F::Rgba8Snorm,
                F::Rgba8Unorm,
                F::Rgba8Unorm,
                F::R8Unorm,
                F::R32Float,
            ];
            let maps = all.map(|f| self.texture(s.width, s.height, 1, f, usage));
            for t in &s.tiles {
                for (map, data) in maps.iter().zip(packed(t)) {
                    self.write(map, 0, (t.x0, t.y0), (t.w, t.h), &data);
                }
            }
            let view = |t: &wgpu::Texture| t.create_view(&Default::default());
            let cloth = under.as_ref().and_then(|(_, f)| f.cloth.as_ref()).map(|cloth| {
                let map = self.texture(s.width, s.height, 1, F::Rgba8Unorm, usage);
                for t in &s.tiles {
                    let size = 1.0 / s.px_per_mm;
                    let mut data = Vec::with_capacity((t.w * t.h * 4) as usize);
                    for y in t.y0..t.y0 + t.h {
                        for x in t.x0..t.x0 + t.w {
                            let p = Point::new(
                                s.area.min.x + (f64::from(x) + 0.5) * size,
                                s.area.min.y + (f64::from(y) + 0.5) * size,
                            );
                            let c = cloth.color(p, size).map(to_srgb);
                            data.extend_from_slice(&[c[0], c[1], c[2], 255]);
                        }
                    }
                    self.write(&map, 0, (t.x0, t.y0), (t.w, t.h), &data);
                }
                view(&map)
            });
            let fabric = under
                .as_ref()
                .map(|(_, f)| self.fabric(f, lighting, s.px_per_mm, before));
            let lit = self.texture(
                s.width,
                s.height,
                1,
                F::Rgba8Unorm,
                U::RENDER_ATTACHMENT | U::TEXTURE_BINDING,
            );
            // The data goes to the card now, not with the next picture.
            self.queue.submit([]);
            // (A lost card tells it here.)
            let _ = self.device.poll(wgpu::PollType::Poll);
            Loaded {
                surface: surface.clone(),
                under: under.clone(),
                light: *lighting,
                maps: maps.each_ref().map(view),
                fabric,
                cloth,
                empty: view(&self.texture(1, 1, 1, F::Rgba8Unorm, usage)),
                lit: view(&lit),
                lit_for: None,
                top: f64::from(s.max_height()).max(0.0),
            }
        })
    }

    /// The light of the fabric `look` for a surface of `ppm` pixels for each
    /// mm: `fabric::Shade::at` in four directions of the light, as a mean and
    /// waves of the direction.
    fn fabric(&self, look: &FabricLook, lighting: &Lighting, ppm: f64, before: Option<&FabricLight>) -> FabricLight {
        let fabric = look.fabric();
        let n = emb_render::fabric::SPAN as f64;
        let span = (fabric.repeat.0 * n, fabric.repeat.1 * n);
        // Texels as small as the pixels or smaller, not smaller than those of
        // the fabric.
        let full = emb_render::fabric::TEXELS * emb_render::fabric::SPAN;
        let mut side = full;
        while side > 256 && (side / 2) as f64 >= span.0.max(span.1) * ppm {
            side /= 2;
        }
        let key = format!("{:?} {} {side} {:?}", look.weave, look.size_mm, any_direction(lighting));
        if let Some(b) = before.filter(|b| b.key == key) {
            return b.clone();
        }
        let shades = [0.0, 90.0, 180.0, 270.0].map(|azimuth_deg| {
            fabric.shade(&Lighting {
                azimuth_deg,
                ..*lighting
            })
        });
        use wgpu::TextureUsages as U;
        let levels = side.ilog2() + 1;
        let maps = [0, 1].map(|_| {
            self.texture(
                side as u32,
                side as u32,
                levels,
                F::Rgba16Float,
                U::TEXTURE_BINDING | U::COPY_DST,
            )
        });
        for level in 0..levels {
            let m = side >> level;
            let texel = (span.0 / m as f64, span.1 / m as f64);
            let values = square(m, |x, y| {
                let (px, py) = ((x as f64 + 0.5) * texel.0, (y as f64 + 0.5) * texel.1);
                let f = shades.each_ref().map(|s| <[f64; 2]>::from(s.at(px, py, texel.0)));
                let wave = |k: usize| {
                    let [e, n, w, s] = f.map(|v| v[k]);
                    [
                        (e + n + w + s) / 4.0,
                        (e - w) / 2.0,
                        (n - s) / 2.0,
                        (e - n + w - s) / 4.0,
                    ]
                };
                let (a, b) = (wave(0), wave(1));
                [[a[0], b[0], a[1], b[1]], [a[2], b[2], a[3], b[3]]]
            });
            for (k, map) in maps.iter().enumerate() {
                let data: Vec<u8> = values
                    .iter()
                    .flat_map(|v| v[k])
                    .flat_map(|v| half_bits(v as f32).to_le_bytes())
                    .collect();
                self.write(map, level, (0, 0), (m as u32, m as u32), &data);
            }
        }
        let [a, b] = maps.map(|t| t.create_view(&Default::default()));
        FabricLight { key, a, b, span, side }
    }

    /// The rays and the size for a picture of `w` × `h` pixels: as many as the
    /// card can look at in a short time. `less`: 1 for one ray, 2 for one ray
    /// and half of the size. `None`: too much for this card.
    pub fn plan(&self, l: &Loaded, camera: &Camera, (w, h): (u32, u32), less: u32) -> Option<Plan> {
        let speed = self.speed.load(Ordering::Relaxed) as f64;
        let looks_of = |part: f64| {
            let cam = Camera {
                px_per_mm: camera.px_per_mm * part,
                ..*camera
            };
            looks(l, &cam, f64::from(w) * part, f64::from(h) * part)
        };
        let first = if less < 2 { 1.0 } else { 0.5 };
        if less == 0 && looks_of(1.0) * 4.0 <= (speed * FOUR_RAYS_MS).max(FIRST_LOOKS) {
            return Some(Plan { part: 1.0, rays: 4 });
        }
        [1.0, 0.5, 0.25, 0.125]
            .into_iter()
            .filter(|part| *part <= first)
            .find(|part| looks_of(*part) <= (speed * ONE_RAY_MS).max(FIRST_LOOKS))
            .map(|part| Plan { part, rays: 1 })
    }

    /// Draws `loaded` in the light `lighting` (on the design:
    /// `Lighting::turned`) from `camera` in `shot`, with `back` where the
    /// design is not: `Relief::of` and `tilt::project`, with `rays` (1 or 4)
    /// for each pixel. With `measure` it waits until the card is ready (at
    /// most [`LONGEST`]).
    #[allow(clippy::too_many_arguments)]
    pub fn picture(
        &self,
        loaded: &mut Loaded,
        lighting: &Lighting,
        camera: &Camera,
        back: [u8; 3],
        rays: u32,
        shot: &Shot,
        measure: bool,
    ) -> Result<Cost, String> {
        let (w, h) = (shot.texture.width(), shot.texture.height());
        let looks = looks(loaded, camera, f64::from(w), f64::from(h)) * f64::from(rays);
        let t = Instant::now();
        let lit = loaded.lit_for != Some(*lighting);
        guarded(&self.device, || {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            if lit {
                self.draw_light(&mut encoder, loaded, lighting);
            }
            self.draw_tilt(&mut encoder, loaded, camera, back, rays, shot);
            self.queue.submit([encoder.finish()]);
        })?;
        loaded.lit_for = Some(*lighting);
        let mut ms = None;
        if measure {
            let wait = wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(LONGEST),
            };
            match self.device.poll(wait) {
                Ok(_) => {
                    let time = t.elapsed().as_secs_f64() * 1000.0;
                    self.speed.fetch_max((looks / time.max(1e-3)) as u64, Ordering::Relaxed);
                    ms = Some(time);
                }
                // The card or the computer is busy: a slow picture, no error.
                Err(wgpu::PollError::Timeout) => ms = Some(f64::INFINITY),
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(Cost { ms, lit })
    }

    fn draw_light(&self, encoder: &mut wgpu::CommandEncoder, l: &Loaded, lighting: &Lighting) {
        let s = &l.surface;
        let yes = |b: bool| f64::from(u8::from(b));
        let [(l0, w0), (l1, w1)] = lighting.lights();
        let (sa, ca) = math::sin_cos_deg(lighting.azimuth_deg);
        let lin = |c: Rgb| [c.0, c.1, c.2].map(to_linear);
        let color = l.under.as_ref().map_or([0.0; 3], |(c, _)| lin(*c));
        let mix = l.under.as_ref().and_then(|(_, f)| f.mix).map_or(color, lin);
        let behind = lin(sheen::BEHIND).map(|v| if lighting.lights_off { v * sheen::LIGHTS_OFF } else { v });
        let span = l.fabric.as_ref().map_or((1.0, 1.0), |f| f.span);
        // The zoom level whose texels are as large as a pixel; between two
        // levels a part of each (`Shade::color`).
        let level = l.fabric.as_ref().map_or(0.0, |f| {
            let texels = f.side as f64 / f.span.0 / s.px_per_mm;
            let whole = texels.max(1.0).log2().floor();
            whole + (texels.max(1.0) / whole.exp2() - 1.0)
        });
        let mut v = vec![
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
            yes(sheen::same_shadows(lighting, &s.light)),
            s.px_per_mm,
            l.top,
            yes(l.under.is_some()),
            yes(l.cloth.is_some()),
            span.0,
            span.1,
            s.area.min.x.rem_euclid(span.0),
            s.area.min.y.rem_euclid(span.1),
            ca,
            sa,
            level,
            0.0,
        ];
        for c in [color, mix, behind] {
            v.extend([c[0], c[1], c[2], 1.0]);
        }
        v.extend(sheen::card_kinds(lighting).into_iter().flatten());
        let [a, b] = l.fabric.as_ref().map_or([&l.empty, &l.empty], |f| [&f.a, &f.b]);
        let maps = l.maps.each_ref();
        let views = [
            maps[0],
            maps[1],
            maps[2],
            maps[3],
            maps[4],
            maps[5],
            a,
            b,
            l.cloth.as_ref().unwrap_or(&l.empty),
        ];
        self.draw(encoder, &self.light, &v, &views, &l.lit);
    }

    fn draw_tilt(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        l: &Loaded,
        camera: &Camera,
        back: [u8; 3],
        rays: u32,
        shot: &Shot,
    ) {
        let s = &l.surface;
        let (st, ct) = math::sin_cos_deg(camera.turn_deg);
        let (sv, cv) = math::sin_cos_deg(camera.tilt_deg.clamp(0.0, MAX_TILT_DEG));
        let b = back.map(|v| f64::from(v) / 255.0);
        let v = [
            camera.center.x - s.area.min.x,
            camera.center.y - s.area.min.y,
            f64::from(shot.texture.width()),
            f64::from(shot.texture.height()),
            ct,
            st,
            cv.max(1e-6),
            camera.lift.max(0.0) * sv,
            camera.px_per_mm.max(1e-6),
            s.px_per_mm,
            l.top,
            f64::from(rays),
            s.area.width(),
            s.area.height(),
            0.0,
            0.0,
            b[0],
            b[1],
            b[2],
            1.0,
        ];
        self.draw(encoder, &self.tilt, &v, &[&l.lit, &l.maps[5]], &shot.view);
    }

    /// Draws all of `target` with `pass`: its numbers and its textures.
    fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pass: &Pass,
        numbers: &[f64],
        views: &[&wgpu::TextureView],
        target: &wgpu::TextureView,
    ) {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tilt view"),
            size: (numbers.len() * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, &bytes_of(numbers));
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }];
        entries.extend(views.iter().enumerate().map(|(k, view)| wgpu::BindGroupEntry {
            binding: k as u32 + 1,
            resource: wgpu::BindingResource::TextureView(view),
        }));
        if views.len() == 9 {
            entries.push(wgpu::BindGroupEntry {
                binding: 10,
                resource: wgpu::BindingResource::Sampler(&self.repeat),
            });
        }
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tilt view"),
            layout: &pass.layout,
            entries: &entries,
        });
        let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tilt view"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        p.set_pipeline(&pass.pipeline);
        p.set_bind_group(0, &group, &[]);
        p.draw(0..3, 0..1);
    }

    /// Reads a picture back from the card.
    #[cfg(test)]
    pub fn read(&self, shot: &Shot) -> Result<emb_render::raster::Picture, String> {
        let (w, h) = (shot.texture.width(), shot.texture.height());
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tilt view"),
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
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        let data = buffer.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let at = (y * row) as usize;
            rgba.extend_from_slice(&data[at..at + (w * 4) as usize]);
        }
        Ok(emb_render::raster::Picture {
            width: w,
            height: h,
            rgba,
        })
    }
}

/// The most places of the surface that a picture of `w` × `h` pixels with one
/// ray looks at (the steps of `tilt::column`), and the steps of the shadows.
fn looks(l: &Loaded, camera: &Camera, w: f64, h: f64) -> f64 {
    let s = &l.surface;
    let (sv, cv) = math::sin_cos_deg(camera.tilt_deg.clamp(0.0, MAX_TILT_DEG));
    let scale = camera.px_per_mm.max(1e-6);
    let step = (1.0 / (scale * cv)).min(1.0 / s.px_per_mm);
    let steps = (l.top * camera.lift.max(0.0) * sv / cv + 1.0 / (scale * cv)) / step + 2.0;
    w * h * steps
}

/// The values of a tile as the card reads them (`card.wgsl`).
fn packed(t: &Tile) -> [Vec<u8>; 6] {
    let n = t.height.len();
    let mut out = [4, 4, 4, 4, 1, 4].map(|b| Vec::with_capacity(n * b));
    for i in 0..n {
        let c = t.color[i];
        out[0].extend_from_slice(&[c[0], c[1], c[2], t.material[i]]);
        let v = t.normal[i];
        out[1].extend_from_slice(&[v[0], v[1], v[2], t.ply[i]].map(|v| v.to_le_bytes()[0]));
        let a = t.axis[i].map(|v| (i16::from(v) + 128) as u8);
        out[2].extend_from_slice(&[a[0], a[1], t.diffuse[i], t.gloss[i]]);
        out[3].extend_from_slice(&[t.cover[i], t.open[i], t.behind[i], t.shadow[i]]);
        out[4].push(t.fabric_shade[i]);
        out[5].extend_from_slice(&t.height[i].to_le_bytes());
    }
    out
}

impl Pass {
    /// The pipeline of `entry` with `textures` textures after its numbers
    /// (those of `smooth` go through the sampler `sampler`).
    fn new(
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        entry: &str,
        textures: u32,
        smooth: &[u32],
        sampler: Option<u32>,
    ) -> Pass {
        let slot = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let mut entries = vec![slot(
            0,
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        )];
        entries.extend((1..=textures).map(|k| {
            slot(
                k,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float {
                        filterable: smooth.contains(&k),
                    },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            )
        }));
        entries.extend(sampler.map(|k| slot(k, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering))));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(entry),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("full_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: PICTURE,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Pass { pipeline, layout }
    }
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
        for (name, _) in emb_render::tilt::card_constants() {
            assert!(text.matches(name).count() >= 2, "{name} is not used");
        }
        // Whole numbers get a point (a number of the card is not a count).
        assert!(literal("AMBIENT", 1.0).contains("1.0"));
    }
}
