//! The size control shares the tutorial's lettering and the stage's GPU.
use crate::{
    Pane,
    guide::Guide,
    render::Renderer,
    settings::{DEFAULT_SIZE, MAX_SIZE, MIN_SIZE},
    strings::Language,
};
use anyhow::Result;
use glam::Vec2;
use std::sync::Arc;
use winit::{
    dpi::LogicalSize,
    event::{ElementState, MouseButton, TouchPhase, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{Key, NamedKey},
    window::{CursorIcon, Window, WindowButtons, WindowLevel},
};

pub const SIZE: [u32; 2] = [340, 136];

#[derive(Clone, Copy)]
pub struct Layout {
    pub size: [u32; 2],
    pub dpi: f32,
}

impl Layout {
    pub fn track(self) -> (f32, f32, f32) {
        let left = 26. * self.dpi;
        (left, self.size[0] as f32 - left, 80. * self.dpi)
    }

    pub fn reset(self) -> [f32; 4] {
        let right = self.size[0] as f32 - 20. * self.dpi;
        [
            right - 102. * self.dpi,
            16. * self.dpi,
            right,
            48. * self.dpi,
        ]
    }

    fn over_reset(self, p: Vec2) -> bool {
        let [x, y, right, bottom] = self.reset();
        (x..=right).contains(&p.x) && (y..=bottom).contains(&p.y)
    }

    fn over_track(self, p: Vec2) -> bool {
        let (left, right, y) = self.track();
        (p.y - y).abs() <= 18. * self.dpi
            && (left - 12. * self.dpi..=right + 12. * self.dpi).contains(&p.x)
    }

    pub fn thumb(self, percent: u16) -> f32 {
        let (left, right, _) = self.track();
        let fraction = f32::from(percent - MIN_SIZE) / f32::from(MAX_SIZE - MIN_SIZE);
        left + (right - left) * fraction
    }

    fn value(self, x: f32) -> u16 {
        let (left, right, _) = self.track();
        let fraction = ((x - left) / (right - left)).clamp(0., 1.);
        MIN_SIZE + (f32::from(MAX_SIZE - MIN_SIZE) * fraction).round() as u16
    }
}

pub enum Response {
    None,
    Change(u16),
    Close,
}

pub struct SizePanel {
    pane: Pane,
    guide: Guide,
    cursor: Vec2,
    dragging: bool,
}

impl SizePanel {
    pub fn new(
        el: &ActiveEventLoop,
        instance: &wgpu::Instance,
        adapter: &wgpu::Adapter,
        renderer: &Renderer,
        language: Language,
    ) -> Result<Self> {
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title(format!(
                        "{} — {}",
                        language.strings().size,
                        crate::strings::PRODUCT
                    ))
                    .with_inner_size(LogicalSize::new(SIZE[0], SIZE[1]))
                    .with_resizable(false)
                    .with_enabled_buttons(WindowButtons::CLOSE)
                    .with_window_level(WindowLevel::AlwaysOnTop),
            )?,
        );
        let surface = instance.create_surface(window.clone())?;
        let pane = Pane::new(
            crate::PaneTarget::Window(window),
            surface,
            adapter,
            &renderer.d,
            false,
        )?;
        let guide = Guide::new(&renderer.d, pane.config.format, language);
        Ok(Self {
            pane,
            guide,
            cursor: Vec2::ZERO,
            dragging: false,
        })
    }

    pub fn window(&self) -> &Window {
        self.pane
            .winit_window()
            .expect("the size control is a native window")
    }

    pub fn show(&self) {
        self.window().set_visible(true);
        self.window().focus_window();
        self.window().request_redraw();
    }

    fn draw(&mut self, renderer: &Renderer, layout: Layout, percent: u16) -> Result<()> {
        let frame = match self.pane.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                self.pane.resize(&renderer.d);
                self.window().request_redraw();
                return Ok(());
            }
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        let output = frame.texture.create_view(&Default::default());
        let mut encoder = renderer.d.create_command_encoder(&Default::default());
        self.guide.paint_size_panel(
            renderer,
            &mut encoder,
            &output,
            layout,
            percent,
            layout.over_reset(self.cursor),
        );
        renderer.q.submit([encoder.finish()]);
        frame.present();
        Ok(())
    }

    pub fn handle(
        &mut self,
        event: WindowEvent,
        renderer: &Renderer,
        percent: u16,
    ) -> Result<Response> {
        let layout = Layout {
            size: self.pane.size(),
            dpi: self.pane.dpi(),
        };
        let mut value = percent;
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => return Ok(Response::Close),
            WindowEvent::Focused(false) => self.dragging = false,
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.pane.resize(&renderer.d);
                self.window().request_redraw();
            }
            WindowEvent::CursorLeft { .. } if !self.dragging => {
                self.cursor = Vec2::ZERO;
                self.window().request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = Vec2::new(position.x as f32, position.y as f32);
                if layout.over_reset(self.cursor) != layout.over_reset(p) {
                    self.window().request_redraw();
                }
                self.cursor = p;
                if self.dragging {
                    value = layout.value(p.x);
                } else {
                    self.window()
                        .set_cursor(if layout.over_reset(p) || layout.over_track(p) {
                            CursorIcon::Pointer
                        } else {
                            CursorIcon::Default
                        });
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.dragging = state.is_pressed() && layout.over_track(self.cursor);
                if self.dragging {
                    value = layout.value(self.cursor.x);
                } else if state == ElementState::Pressed && layout.over_reset(self.cursor) {
                    value = DEFAULT_SIZE;
                }
            }
            WindowEvent::Touch(finger) => {
                let p = Vec2::new(finger.location.x as f32, finger.location.y as f32);
                if finger.phase == TouchPhase::Started {
                    self.dragging = layout.over_track(p);
                    if layout.over_reset(p) {
                        value = DEFAULT_SIZE;
                    }
                }
                if self.dragging && finger.phase != TouchPhase::Cancelled {
                    value = layout.value(p.x);
                }
                self.dragging &= matches!(finger.phase, TouchPhase::Started | TouchPhase::Moved);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
                value = match event.logical_key {
                    Key::Named(NamedKey::Escape) => return Ok(Response::Close),
                    Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => {
                        (percent - 5).max(MIN_SIZE)
                    }
                    Key::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => {
                        (percent + 5).min(MAX_SIZE)
                    }
                    Key::Named(NamedKey::Home) => MIN_SIZE,
                    Key::Named(NamedKey::End) => MAX_SIZE,
                    Key::Character(ref key) if key.eq_ignore_ascii_case("r") => DEFAULT_SIZE,
                    _ => percent,
                };
            }
            WindowEvent::RedrawRequested => self.draw(renderer, layout, percent)?,
            _ => {}
        }
        Ok(if value == percent {
            Response::None
        } else {
            Response::Change(value)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_hit_testing_matches_the_displayed_values_at_every_dpi() {
        for dpi in [1., 1.25, 2., 3.] {
            let layout = Layout {
                size: SIZE.map(|v| (v as f32 * dpi) as u32),
                dpi,
            };
            let (_, _, y) = layout.track();
            for percent in MIN_SIZE..=MAX_SIZE {
                let x = layout.thumb(percent);
                assert_eq!(layout.value(x), percent);
                assert!(layout.over_track(Vec2::new(x, y)));
            }
            assert_eq!(layout.value(-1.), MIN_SIZE);
            assert_eq!(layout.value(layout.size[0] as f32), MAX_SIZE);
            let reset = Vec2::new(268., 32.) * dpi;
            assert!(layout.over_reset(reset) && !layout.over_track(reset));
        }
    }
}
