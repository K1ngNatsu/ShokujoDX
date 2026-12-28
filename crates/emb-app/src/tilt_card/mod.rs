//! The moving tilt view on the graphics card (P35 Milestone 2, ADR 0371).
//!
//! The graphics card draws the tilt view only while it moves; at rest the
//! picture of the processor shows (`tilt.rs`). The card gets the surface that
//! the processor made for that picture, so the two pictures have the same
//! stitches, light, fabric and edge.
//!
//! [`Shared`] is the card of the program (one). [`Mover`] is what a tilt view
//! keeps on it: the surface, which a thread puts there when the pointer
//! moves over the view, and the last picture. It goes away [`KEEP`] after the
//! last move.
//!
//! No card, a software adapter, a slow card, a surface that does not fit, a
//! lost card and each error have one answer: [`Mover::draw`] gives `false`,
//! and the processor makes the picture as before.

mod draw;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock, Weak, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, Rect, TextureId};
use eframe::egui_wgpu::{RenderState, wgpu};
use emb_render::surface::Surface;
use emb_render::thread3d::Lighting;
use emb_render::tilt::Camera;

pub use draw::Under;
use draw::{Card, FabricLight, Loaded, Shot, any_direction};

/// The memory of the card is free this long after the last move.
const KEEP: Duration = Duration::from_secs(20);
/// A slow card draws less: first one ray for each pixel (four make the edges
/// and the threads smooth), then half of the size too.
const LEAST: u32 = 2;
/// A picture with a new light may take this part of the time of the
/// processor, and always this long, ms.
const PART: f64 = 0.8;
const FAST_MS: f64 = 16.0;
/// A picture in the same light (a tilt or a pan) may take this long, ms.
const SAME_LIGHT_MS: f64 = 33.0;
/// So many slow pictures one after the other make a card slow.
const SLOW: u32 = 3;
/// After the first pictures, the time of one picture in this many is
/// measured (a measure waits for the card).
const MEASURE_EACH: u32 = 16;
/// After so many surfaces with an error, or so many one after the other that
/// were too slow, the card is not used again (until the setting goes on again).
const FAULTS: u32 = 3;
/// A surface that was too slow, or had an error, gets a new try after this time:
/// a computer can be busy for a moment.
const AGAIN: Duration = Duration::from_secs(20);
/// So many measured pictures with time to spare one after the other: the card
/// draws more again, and its slow surfaces of before do not count.
const GOOD: u32 = 3;
/// One step of [`Mover::less`] is four times the work. The card must have more
/// time than this many times that of the picture, so it does not go to and fro.
const SPARE: f64 = 6.0;

/// The graphics card of the program for the tilt view.
#[derive(Clone, Default)]
pub struct Shared(Option<Arc<Device>>);

struct Device {
    state: RenderState,
    /// Made at the first use.
    card: OnceLock<Result<Card, String>>,
    lost: Arc<AtomicBool>,
    /// The surfaces with an error.
    faults: AtomicU32,
    /// The surfaces one after the other that were too slow.
    slow: AtomicU32,
    /// The time that each picture takes, ms, for a test (0: the real one, the
    /// largest number: longer than `draw::LONGEST`).
    #[cfg(test)]
    test_ms: AtomicU32,
}

impl Shared {
    /// The card that draws the program (`None`: no graphics library). A
    /// software adapter is not faster than the processor: no card.
    pub fn of(state: Option<&RenderState>) -> Shared {
        let info = state.map(|s| s.adapter.get_info());
        Shared(
            state
                .filter(|_| !crate::startup::is_software(info.as_ref()))
                .map(|s| Arc::new(Device::new(s))),
        )
    }

    /// There is a card (the setting shows).
    pub fn is_there(&self) -> bool {
        self.0.is_some()
    }

    /// The card can draw the moving tilt view.
    pub fn usable(&self) -> bool {
        self.0.as_ref().is_some_and(|d| d.usable())
    }

    /// The user put the setting on: a card with faults gets a new try.
    pub fn try_again(&self) {
        if let Some(d) = &self.0 {
            d.faults.store(0, Ordering::Relaxed);
            d.slow.store(0, Ordering::Relaxed);
        }
    }
}

impl Device {
    fn new(state: &RenderState) -> Device {
        Device {
            state: state.clone(),
            card: OnceLock::new(),
            lost: Arc::default(),
            faults: AtomicU32::new(0),
            slow: AtomicU32::new(0),
            #[cfg(test)]
            test_ms: AtomicU32::new(0),
        }
    }

    fn usable(&self) -> bool {
        !self.lost.load(Ordering::Relaxed)
            && self.faults.load(Ordering::Relaxed) < FAULTS
            && self.slow.load(Ordering::Relaxed) < FAULTS
            && !matches!(self.card.get(), Some(Err(_)))
    }

    /// The surface fits in a texture of the card.
    fn takes(&self, s: &Surface) -> bool {
        let most = self.state.device.limits().max_texture_dimension_2d;
        s.width.max(s.height) <= most && s.width.min(s.height) > 0
    }

    /// The pipelines (made at the first use, on the thread that loads the
    /// first surface).
    fn card(&self) -> Result<&Card, String> {
        self.card
            .get_or_init(|| {
                let lost = self.lost.clone();
                self.state
                    .device
                    .set_device_lost_callback(move |_, _| lost.store(true, Ordering::Relaxed));
                Card::new(&self.state.device, &self.state.queue)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// A surface stays with the processor (no message: the view goes on).
    fn fault(&self) {
        self.faults.fetch_add(1, Ordering::Relaxed);
        // (A lost card tells it here.)
        let _ = self.state.device.poll(wgpu::PollType::Poll);
    }
}

/// The last picture of the card, as egui draws it.
struct Shown {
    shot: Shot,
    id: TextureId,
    state: RenderState,
}

impl Drop for Shown {
    fn drop(&mut self) {
        self.state.renderer.write().free_texture(&self.id);
    }
}

impl Shown {
    fn new(state: &RenderState, shot: Shot) -> Shown {
        let id = state
            .renderer
            .write()
            .register_native_texture(&state.device, &shot.view, wgpu::FilterMode::Linear);
        Shown {
            shot,
            id,
            state: state.clone(),
        }
    }

    fn size(&self) -> (u32, u32) {
        (self.shot.texture.width(), self.shot.texture.height())
    }
}

/// What a tilt view has on the card (see the module text).
#[derive(Default)]
pub struct Mover {
    loaded: Option<Loaded>,
    job: Option<mpsc::Receiver<Result<Loaded, String>>>,
    /// The surface that the card did not take, or was too slow for, and when.
    refused: Weak<Surface>,
    refused_at: Option<Instant>,
    /// The surface of the job.
    loading: Weak<Surface>,
    used: Option<Instant>,
    shown: Option<Shown>,
    /// The picture before `shown`, of another size.
    before: Option<Shown>,
    on_screen: bool,
    /// The card draws less (see `Card::plan`).
    less: u32,
    /// The pictures of this surface, and the slow ones among the last ones.
    pictures: u32,
    slow: u32,
    /// The measured pictures with time to spare one after the other.
    good: u32,
}

impl Mover {
    /// The view moves or will move soon: puts the surface on the card, if it
    /// is not there. A thread does it (`now`: this thread).
    pub fn load(
        &mut self,
        shared: &Shared,
        ctx: &egui::Context,
        surface: &Arc<Surface>,
        under: &Under,
        light: &Lighting,
        now: bool,
    ) {
        let Some(device) = shared.0.as_ref().filter(|d| d.usable()) else {
            return;
        };
        self.used = Some(Instant::now());
        self.poll(device);
        let there = self
            .loaded
            .as_ref()
            .is_some_and(|l| Arc::ptr_eq(&l.surface, surface) && fits(l, under, light));
        if there || self.job.is_some() || self.is_refused(surface) {
            return;
        }
        if !device.takes(surface) {
            // This design is too large: no fault of the card.
            self.loaded = None;
            return;
        }
        let (tx, rx) = mpsc::channel();
        let before: Option<FabricLight> = self.loaded.as_ref().and_then(|l| l.fabric.clone());
        self.loading = Arc::downgrade(surface);
        let (d, surface, under, light) = (device.clone(), surface.clone(), under.clone(), *light);
        let repaint = ctx.clone();
        let work = move || {
            let made = d.card().and_then(|c| c.load(&surface, &under, &light, before.as_ref()));
            let _ = tx.send(made);
            repaint.request_repaint();
        };
        if now {
            work();
        } else if std::thread::Builder::new()
            .name("tilt-card".into())
            .stack_size(crate::resources::JOB_STACK)
            .spawn(work)
            .is_err()
        {
            return;
        }
        self.job = Some(rx);
        if now {
            self.poll(device);
        }
    }

    fn is_refused(&self, surface: &Arc<Surface>) -> bool {
        self.refused_at.is_some_and(|t| t.elapsed() < AGAIN)
            && self.refused.upgrade().is_some_and(|r| Arc::ptr_eq(&r, surface))
    }

    #[cfg(test)]
    fn refused_long_ago(&mut self) {
        self.refused_at = None;
    }

    fn poll(&mut self, device: &Device) {
        let Some(job) = &self.job else { return };
        match job.try_recv() {
            Ok(Ok(_)) if !device.usable() => self.loaded = None,
            Ok(Ok(l)) => {
                self.loaded = Some(l);
                (self.pictures, self.slow, self.less, self.good) = (0, 0, 0, 0);
            }
            // An error of the card, or the thread stopped.
            Ok(Err(_)) | Err(mpsc::TryRecvError::Disconnected) => {
                device.fault();
                self.loaded = None;
                self.refused = self.loading.clone();
                self.refused_at = Some(Instant::now());
            }
            Err(mpsc::TryRecvError::Empty) => return,
        }
        self.job = None;
    }

    /// Draws the moving view in `rect` (`size` pixels) with the card. `false`:
    /// the processor must draw it. `turned`: the light on the turned design;
    /// `today_ms`: the time of the last full picture of the processor.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        shared: &Shared,
        painter: &egui::Painter,
        rect: Rect,
        size: (u32, u32),
        camera: &Camera,
        turned: &Lighting,
        under: &Under,
        back: [u8; 3],
        today_ms: f64,
    ) -> bool {
        self.on_screen = false;
        let Some(device) = shared.0.as_ref().filter(|d| d.usable()) else {
            return false;
        };
        self.poll(device);
        let Some(l) = self.loaded.as_mut().filter(|l| fits(l, under, turned)) else {
            return false;
        };
        self.used = Some(Instant::now());
        let measure = self.pictures < SLOW || self.pictures.is_multiple_of(MEASURE_EACH) || self.slow > 0;
        self.pictures = self.pictures.wrapping_add(1);
        let less = self.less;
        let state = &device.state;
        let Some(plan) = device.card().map_or(None, |c| c.plan(l, camera, size, less)) else {
            // (Too much for this view, and no fault of the card.)
            return false;
        };
        let made = device.card().and_then(|card| {
            let px = |v: u32| (f64::from(v) * plan.part).round().max(1.0) as u32;
            let size = (px(size.0), px(size.1));
            let camera = Camera {
                px_per_mm: camera.px_per_mm * plan.part,
                ..*camera
            };
            if self.shown.as_ref().is_none_or(|s| s.size() != size) {
                // (The picture before can be on the screen in this frame.)
                self.before = self.shown.replace(Shown::new(state, card.shot(size.0, size.1)?));
            }
            let shown = self.shown.as_ref().ok_or("no picture")?;
            card.picture(l, turned, &camera, back, plan.rays, &shown.shot, measure)
        });
        let Ok(cost) = made else {
            device.fault();
            self.refuse();
            return false;
        };
        #[cfg(test)]
        let cost = match device.test_ms.load(Ordering::Relaxed) {
            0 => cost,
            u32::MAX => draw::Cost {
                ms: Some(f64::INFINITY),
                ..cost
            },
            ms => draw::Cost {
                ms: Some(f64::from(ms)),
                ..cost
            },
        };
        let limit = limit_ms(cost.lit, today_ms);
        if cost.ms.is_some_and(|ms| ms > limit) {
            self.good = 0;
            // (No picture may wait so long many times.)
            self.slow += if cost.ms == Some(f64::INFINITY) { SLOW } else { 1 };
            if self.slow >= SLOW {
                self.slow = 0;
                if self.less == LEAST {
                    device.slow.fetch_add(1, Ordering::Relaxed);
                    self.refuse();
                    return false;
                }
                self.less += 1;
            }
        } else if let Some(ms) = cost.ms {
            self.slow = 0;
            self.good = if ms * SPARE < limit { self.good + 1 } else { 0 };
            if self.good >= GOOD {
                self.good = 0;
                self.less = self.less.saturating_sub(1);
                device.slow.store(0, Ordering::Relaxed);
            }
        }
        self.on_screen = true;
        if let Some(id) = self.on_screen() {
            painter.image(id, rect, FULL, Color32::WHITE);
        }
        true
    }

    /// This surface stays with the processor for a while.
    fn refuse(&mut self) {
        self.refused_at = Some(Instant::now());
        if let Some(l) = self.loaded.take() {
            self.refused = Arc::downgrade(&l.surface);
        }
        self.on_screen = false;
    }

    /// The last picture, if it is the one on the screen.
    pub fn on_screen(&self) -> Option<TextureId> {
        self.shown.as_ref().filter(|_| self.on_screen).map(|s| s.id)
    }

    /// The picture of the processor is on the screen now.
    pub fn leave_screen(&mut self) {
        self.on_screen = false;
    }

    /// Frees all of it. A picture that this frame has drawn already goes at
    /// the next call: with no texture, the frame would show a hole.
    pub fn clear(&mut self) {
        if self.is_empty() {
            return;
        }
        let drawn = self.shown.take().filter(|_| self.on_screen);
        *self = Mover {
            before: drawn,
            ..Mover::default()
        };
    }

    /// Nothing of this view is on the card.
    fn is_empty(&self) -> bool {
        self.loaded.is_none() && self.shown.is_none() && self.before.is_none() && self.job.is_none()
    }

    /// Frees all of it a while after the last move (each frame).
    pub fn tidy(&mut self, ctx: &egui::Context) {
        if self.is_empty() {
            return;
        }
        let age = self.used.map_or(KEEP, |u| u.elapsed());
        if age >= KEEP {
            self.clear();
        } else {
            ctx.request_repaint_after(KEEP.saturating_sub(age).max(Duration::from_millis(100)));
        }
    }
}

/// `loaded` shows the fabric `under` in the light `light`, from any
/// direction.
fn fits(loaded: &Loaded, under: &Under, light: &Lighting) -> bool {
    loaded.under == *under && any_direction(&loaded.light) == any_direction(light)
}

/// The most time of a picture that is not slow, ms (see [`PART`]); `lit`: with
/// a new light.
fn limit_ms(lit: bool, today_ms: f64) -> f64 {
    if lit {
        (today_ms * PART).max(FAST_MS)
    } else {
        SAME_LIGHT_MS
    }
}

/// All of a texture.
const FULL: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2 { x: 1.0, y: 1.0 },
};

#[cfg(test)]
pub(crate) mod tests;
