//! The moving tilt view on the graphics card is not in the web version
//! (ADR 0371 says what it needs there): the processor makes each picture.

use std::sync::Arc;

use eframe::egui::{self, Rect, TextureId};
use emb_render::surface::Surface;
use emb_render::thread3d::Lighting;
use emb_render::tilt::Camera;

/// The fabric under the stitches.
pub type Under = Option<(emb_model::Rgb, emb_render::fabric::FabricLook)>;

#[derive(Clone, Default)]
pub struct Shared;

impl Shared {
    pub fn of(_: Option<&eframe::egui_wgpu::RenderState>) -> Shared {
        Shared
    }

    pub fn is_there(&self) -> bool {
        false
    }

    pub fn usable(&self) -> bool {
        false
    }

    pub fn try_again(&self) {}
}

#[derive(Default)]
pub struct Mover;

impl Mover {
    pub fn load(&mut self, _: &Shared, _: &egui::Context, _: &Arc<Surface>, _: &Under, _: &Lighting, _: bool) {}

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        _: &Shared,
        _: &egui::Painter,
        _: Rect,
        _: (u32, u32),
        _: &Camera,
        _: &Lighting,
        _: &Under,
        _: [u8; 3],
        _: f64,
    ) -> bool {
        false
    }

    pub fn on_screen(&self) -> Option<TextureId> {
        None
    }

    pub fn leave_screen(&mut self) {}

    pub fn clear(&mut self) {}

    pub fn tidy(&mut self, _: &egui::Context) {}
}
