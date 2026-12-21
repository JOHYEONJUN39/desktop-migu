//! The desktop pet on the web page, where she waits in a box and never gets up.
#![allow(dead_code, unused_imports)]

#[path = "../../src/acting.rs"]
mod acting;
#[path = "../../src/brain.rs"]
mod brain;
#[path = "../../src/contact.rs"]
mod contact;
#[path = "../../src/doodles.rs"]
mod doodles;
#[path = "../../src/effects.rs"]
mod effects;
#[path = "../../src/foley.rs"]
mod foley;
#[path = "../../src/gesture.rs"]
mod gesture;
#[path = "../../src/ledges.rs"]
mod ledges;
#[path = "../../src/pet.rs"]
mod pet;
#[path = "../../src/physics.rs"]
mod physics;
#[path = "../../src/render.rs"]
mod render;
#[path = "../../src/rig.rs"]
mod rig;
#[path = "../../src/staging.rs"]
mod staging;
#[path = "../../src/suspension.rs"]
mod suspension;
#[path = "../../src/tails.rs"]
mod tails;
#[path = "../../src/timing.rs"]
mod timing;
#[path = "../../src/voice.rs"]
mod voice;

use brain::Action;
use glam::Vec2;
use pet::Pet;
use render::{Renderer, View};
use rig::Rig;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

fn fail(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
pub struct Stage {
    rig: Rig,
    pet: Pet,
    renderer: Renderer,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    view: View,
    // Where a finger holds her, relative to the finger itself.
    grip: Vec2,
    painted: Option<(u64, Vec2, Vec2)>,
}

fn view(w: u32, h: u32, scale: f32, floor: f32) -> View {
    View {
        size: [w, h],
        scale,
        origin: Vec2::new(w as f32 * 0.5, h as f32 - floor),
        paper: wgpu::Color::TRANSPARENT,
    }
}

fn seated(rig: &Rig, seed: u32, view: &View) -> Pet {
    let mut pet = Pet::new(rig, seed.into(), view.limits());
    pet.brain.settled = true;
    pet
}

#[wasm_bindgen]
impl Stage {
    /// `scale` is how many pixels one unit of her height takes, and `floor`
    /// is how far above the bottom edge she sits.
    pub async fn open(
        canvas: HtmlCanvasElement,
        seed: u32,
        scale: f32,
        floor: f32,
    ) -> Result<Stage, JsError> {
        let (w, h) = (canvas.width().max(1), canvas.height().max(1));
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::GL,
            ..Default::default()
        });
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(fail)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(fail)?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(fail)?;
        let capabilities = surface.get_capabilities(&adapter);
        let mut config = surface
            .get_default_config(&adapter, w, h)
            .ok_or_else(|| fail("No canvas format"))?;
        if let Some(format) = capabilities.formats.iter().find(|f| !f.is_srgb()) {
            config.format = *format;
        }
        if capabilities
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
        {
            config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
        }
        surface.configure(&device, &config);
        let rig = Rig::load().map_err(fail)?;
        let renderer = Renderer::new(device, queue, &rig, config.format);
        let view = view(w, h, scale, floor);
        let pet = seated(&rig, seed, &view);
        Ok(Self {
            rig,
            pet,
            renderer,
            surface,
            config,
            view,
            grip: Vec2::ZERO,
            painted: None,
        })
    }

    pub fn resize(&mut self, w: u32, h: u32, scale: f32, floor: f32) {
        (self.config.width, self.config.height) = (w.max(1), h.max(1));
        self.surface.configure(&self.renderer.d, &self.config);
        self.view = view(w.max(1), h.max(1), scale, floor);
        self.pet.brain.limits = self.view.limits();
        self.painted = None;
    }

    /// Meet her for the first time again. She calls out a third of a second
    /// after time starts to move, the way she does in the app.
    pub fn restart(&mut self, seed: u32) {
        self.pet = seated(&self.rig, seed, &self.view);
        self.grip = Vec2::ZERO;
        self.painted = None;
    }

    pub fn wave(&mut self) {
        self.pet.brain.enter(Action::Wave);
    }

    /// Whether a point in canvas pixels is on her, or within `reach` of her.
    pub fn touches(&self, x: f32, y: f32, reach: f32) -> bool {
        let q = self.view.world(Vec2::new(x, y));
        let reach = reach / self.view.scale;
        let (lo, hi) = self.pet.drawing.bounds();
        q.cmpge(lo - reach).all()
            && q.cmple(hi + reach).all()
            && if reach > 0. {
                self.pet.drawing.pick_near(&self.rig, q, reach).is_some()
            } else {
                self.pet.drawing.pick(&self.rig, q).is_some()
            }
    }

    pub fn hover(&mut self, x: f32, y: f32, now: f32) {
        let q = self.view.world(Vec2::new(x, y)) + self.grip;
        if self.pet.brain.pointer != Some(q) {
            self.pet.moved(&self.rig, q, now);
        }
    }

    /// `reach` is zero for a mouse. A finger covers a small disc around it.
    pub fn press(&mut self, x: f32, y: f32, reach: f32, now: f32) {
        let q = self.view.world(Vec2::new(x, y));
        if reach == 0. {
            self.hover(x, y, now);
            self.pet.button(&self.rig, true, now);
            return;
        }
        let radius = (reach / self.view.scale).min(0.10);
        let hit = self.pet.drawing.pick_near(&self.rig, q, radius);
        self.grip = hit.map_or(Vec2::ZERO, |h| h.pos.truncate() - q);
        self.pet.moved(&self.rig, q + self.grip, now);
        self.pet
            .pointer
            .press(now, &mut self.pet.brain, hit, radius);
    }

    pub fn release(&mut self, now: f32) {
        self.pet.button(&self.rig, false, now);
        self.grip = Vec2::ZERO;
    }

    pub fn leave(&mut self) {
        self.grip = Vec2::ZERO;
        self.pet.cancel();
    }

    /// Move time forward and draw if she changed.
    pub fn frame(&mut self, elapsed: f32, now: f32) -> Result<(), JsError> {
        self.pet.advance(&self.rig, elapsed, now);
        let drawing = &self.pet.drawing;
        let state = Some((self.pet.frame, drawing.shift, drawing.rotation));
        if self.painted == state {
            return Ok(());
        }
        let frame = self.surface.get_current_texture().map_err(fail)?;
        let target = frame.texture.create_view(&Default::default());
        let mut encoder = self.renderer.d.create_command_encoder(&Default::default());
        self.renderer
            .paint(&mut encoder, &target, &self.view, drawing);
        self.renderer.q.submit([encoder.finish()]);
        frame.present();
        self.painted = state;
        Ok(())
    }
}
