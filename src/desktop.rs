//! A transparent work-area surface. The desktop keeps native mouse input
//! except on the current silhouette and during a held drag.
use crate::{
    ledges::{self, WindowRect},
    render::{Drawing, View},
    rig::Rig,
};
use glam::Vec2;
use std::time::{Duration, Instant};
use winit::{
    dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize},
    event_loop::ActiveEventLoop,
    window::{Window, WindowAttributes, WindowButtons, WindowLevel},
};

#[cfg(target_os = "linux")]
use std::{cell::RefCell, rc::Rc};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as platform;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) mod wayland;
#[cfg(target_os = "linux")]
use linux as platform;

/// Surface and input changes reported by a platform overlay.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug)]
pub enum Event {
    Resized,
    PointerMoved(Vec2),
    PointerLeft,
    Button(bool),
    Closed,
}

/// The system took her surface away, usually with the monitor it was on.
#[derive(Debug)]
pub struct Lost;

impl std::fmt::Display for Lost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("The desktop surface was closed")
    }
}

impl std::error::Error for Lost {}

#[derive(Clone, Copy, PartialEq)]
struct WorkArea {
    origin: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    #[cfg(target_os = "macos")]
    screen_size: PhysicalSize<u32>,
    #[cfg(target_os = "macos")]
    top: f64,
    #[cfg(target_os = "macos")]
    scale: f64,
}

pub struct Desktop {
    area: WorkArea,
    state: platform::State,
    dpi: f64,
    next_layout: Instant,
    next_windows: Instant,
    windows: Vec<WindowRect>,
    pub fullscreen: bool,
    interactive: bool,
    pub pressed: bool,
    // The button went down in the tutorial window. Its release may never
    // reach this one, so ask the system about it instead.
    pub carried: bool,
}

pub fn requested() -> bool {
    if std::env::args_os().any(|s| s == "--windowed") {
        return false;
    }
    #[cfg(target_os = "linux")]
    return linux::available();
    #[cfg(not(target_os = "linux"))]
    cfg!(any(target_os = "macos", windows))
}

#[cfg(target_os = "linux")]
pub use linux::{start_over, x11_adapter, x11_gl_alpha};
#[cfg(windows)]
pub use windows::{brand, give_way, identify};

pub fn instance(_desktop: bool) -> wgpu::Instance {
    #[cfg(windows)]
    if _desktop {
        return windows::instance();
    }
    wgpu::Instance::default()
}

/// Positions in `window` between two sightings of the mouse, oldest first, with
/// their age in seconds. A slow frame would otherwise swallow a quick wave.
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn between(window: &Window, to: Vec2, gap: f32) -> Vec<(Vec2, f32)> {
    #[cfg(windows)]
    if let Ok(corner) = window.inner_position() {
        let to = PhysicalPosition::new(corner.x + to.x as i32, corner.y + to.y as i32);
        let mut next = gap;
        return windows::path(to)
            .into_iter()
            .filter(|&(_, age)| {
                let fresh = age > 0. && age < next;
                if fresh {
                    next = age - 0.007;
                }
                fresh
            })
            .map(|(p, age)| {
                (
                    Vec2::new((p.x - corner.x) as f32, (p.y - corner.y) as f32),
                    age,
                )
            })
            .collect();
    }
    vec![]
}

impl Desktop {
    pub fn new(el: &ActiveEventLoop) -> Option<Self> {
        if !requested() {
            return None;
        }
        let (state, area, dpi) = platform::start(el)?;
        Some(Self {
            area,
            state,
            dpi,
            next_layout: Instant::now() + Duration::from_secs(1),
            next_windows: Instant::now(),
            windows: Vec::new(),
            fullscreen: false,
            interactive: false,
            pressed: false,
            carried: false,
        })
    }

    /// Whether the shared window loop owns a native window for this desktop.
    /// Wayland desktop mode uses a layer-shell surface instead.
    pub fn uses_window(&self) -> bool {
        platform::uses_window(&self.state)
    }

    #[cfg(target_os = "linux")]
    pub fn layer(&self) -> Option<Rc<RefCell<wayland::Layer>>> {
        platform::layer(&self.state)
    }

    pub fn dpi(&self) -> f64 {
        self.dpi
    }

    pub fn attributes(&self, attrs: WindowAttributes) -> WindowAttributes {
        platform::attributes(attrs)
            .with_position(self.area.origin)
            .with_inner_size(self.area.size)
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_active(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
    }

    /// The tutorial opens in an ordinary window, with the system's own frame.
    pub fn lesson(&self, attrs: WindowAttributes, size: Vec2, dpi: f64) -> WindowAttributes {
        let area: LogicalSize<f64> = self.area.size.to_logical(dpi);
        let corner: LogicalPosition<f64> = self.area.origin.to_logical(dpi);
        // Leave room for the title bar on a small screen.
        let w = f64::from(size.x).min(area.width - 16.);
        let h = f64::from(size.y).min(area.height - 48.);
        let attrs = attrs
            .with_inner_size(LogicalSize::new(w, h))
            .with_position(LogicalPosition::new(
                corner.x + ((area.width - w) * 0.5).floor(),
                corner.y + ((area.height - h) * 0.4).floor(),
            ))
            .with_resizable(false)
            // Windows can otherwise still blow it up to the whole screen.
            .with_enabled_buttons(WindowButtons::CLOSE | WindowButtons::MINIMIZE);
        #[cfg(target_os = "macos")]
        let attrs = {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attrs.with_accepts_first_mouse(true)
        };
        attrs
    }

    /// A point of another window, in the pixels of this one.
    pub fn locate(&mut self, window: &Window, p: Vec2, dpi: f64) -> Option<Vec2> {
        platform::locate(&mut self.state, &self.area, window, p, dpi)
    }

    /// The cursor in the pixels of another window on this display.
    pub fn cursor_in(&self, window: &Window) -> Option<Vec2> {
        platform::cursor_in(&self.state, &self.area, window)
    }

    /// Whether the platform can report the pointer outside our own windows.
    pub fn watches_lesson(&self) -> bool {
        platform::watches_lesson(&self.state)
    }

    /// Whether the platform knows the pointer position everywhere on screen.
    pub fn has_global_cursor(&self) -> bool {
        platform::has_global_cursor(&self.state)
    }

    /// Where the hand carrying her is, and whether it still holds on.
    pub fn hand(&self) -> (Option<Vec2>, bool) {
        (
            platform::cursor(&self.state, &self.area),
            platform::button(&self.state),
        )
    }

    /// Leave the Dock once the menu bar icon is the only way back.
    pub fn become_pet(&self) {
        #[cfg(target_os = "macos")]
        macos::leave_dock();
    }

    /// Follow changes to the menu bar, Dock, taskbar or primary display.
    pub fn refresh(&mut self, window: Option<&Window>, now: Instant) {
        if now < self.next_layout || self.pressed {
            return;
        }
        self.next_layout = now + Duration::from_secs(1);
        let Some(window) = window else {
            return;
        };
        if let Some(area) = window
            .primary_monitor()
            .as_ref()
            .and_then(platform::work_area)
            && area != self.area
        {
            let (origin, size) = (area.origin, area.size);
            self.area = area;
            self.next_windows = now;
            window.set_outer_position(origin);
            let _ = window.request_inner_size(size);
        }
    }

    /// Drain platform events and keep the work area in step with the surface.
    pub fn poll(&mut self) -> Vec<Event> {
        let events = platform::poll(&mut self.state);
        if let Some((size, dpi)) = platform::current(&self.state) {
            if size != self.area.size {
                self.area.size = size;
            }
            self.dpi = dpi;
        }
        events
    }

    // Track a supporting window at the drawing rate, or as often as we are
    // called if the system reports changes by itself. Poll less often while
    // playing on the desktop floor, and keep polling while fullscreen.
    pub fn scan(&mut self, now: Instant, tracking: bool) -> bool {
        let interval = Duration::from_millis(if self.fullscreen {
            300
        } else if tracking && platform::reports_windows(&self.state) {
            0
        } else if tracking {
            50
        } else {
            200
        });
        if self.next_windows > now + interval {
            self.next_windows = now;
        }
        if now < self.next_windows {
            return false;
        }
        self.next_windows = now + interval;
        let Some(windows) = platform::windows(&self.state, &self.area) else {
            return false;
        };
        let fullscreen =
            ledges::fullscreen(&windows, [self.area.size.width, self.area.size.height]);
        let changed = self.windows != windows || fullscreen != self.fullscreen;
        self.windows = windows;
        self.fullscreen = fullscreen;
        changed
    }

    pub fn update_surfaces(&self, brain: &mut crate::brain::Brain, view: &View, ratio: f32) {
        brain.walls = ledges::walls(&self.windows, view);
        brain.set_ledges(ledges::visible(&self.windows, view), ratio);
    }

    pub fn cursor(&self) -> Option<Vec2> {
        let p = platform::cursor(&self.state, &self.area)?;
        let size = self.area.size;
        (p.x >= 0. && p.y >= 0. && p.x < size.width as f32 && p.y < size.height as f32).then_some(p)
    }

    pub fn route(&mut self, window: Option<&Window>, hit: bool) -> anyhow::Result<()> {
        if let Some(window) = window
            && hit != self.interactive
        {
            window.set_cursor_hittest(hit)?;
            self.interactive = hit;
        }
        Ok(())
    }

    /// An approximate chase target and an independent, unclipped device delta.
    /// Keep both out of picking, handover, and native pointer routing.
    pub fn remote_motion(&self) -> Option<(Vec2, Vec2)> {
        #[cfg(target_os = "linux")]
        if let linux::State::Wayland(layer) = &self.state {
            return layer.borrow().remote_motion();
        }
        None
    }

    /// Restrict pointer input to the pet's current bounding box. Platforms
    /// with native per-window hit testing ignore this.
    pub fn set_pointer_region(&mut self, rects: Option<&[(f32, f32, f32, f32)]>) {
        platform::set_pointer_region(&mut self.state, rects);
    }

    /// Remember that the current press began in the tutorial window and will
    /// end there rather than in the desktop window.
    pub fn begin_handover(&mut self) {
        platform::begin_handover(&self.state);
    }

    pub fn end_handover(&mut self) {
        platform::end_handover(&self.state);
    }

    pub fn set_cursor_override(&mut self, pos: Vec2) {
        platform::set_cursor_override(&self.state, pos);
    }
}

pub fn view(w: u32, h: u32, dpi: f32, zoom: f32) -> View {
    // Keep her size in logical pixels as the available desktop grows.
    let scale = (104. * dpi * zoom)
        .min(w as f32 / 2.75)
        .min(h as f32 * 0.38);
    View {
        size: [w, h],
        scale,
        origin: Vec2::new(w as f32 * 0.5, h as f32 - 3. * dpi),
        paper: wgpu::Color::TRANSPARENT,
    }
}

/// Carry her from one window to another without moving her on screen. `at` is
/// the hand in pixels of the new one. Returns the shift of her world, and the
/// view that still shows her at the same place in the old window.
pub fn hand_over(old: &View, new: &View, hand: Vec2, at: Vec2) -> (Vec2, View) {
    let by = new.world(at) - hand;
    let old = View {
        origin: old.origin - by * Vec2::new(1., -1.) * old.scale,
        ..*old
    };
    (by, old)
}

pub fn on_pet(drawing: &Drawing, rig: &Rig, q: Vec2) -> bool {
    let (lo, hi) = drawing.bounds();
    q.cmpge(lo).all() && q.cmple(hi).all() && drawing.pick(rig, q).is_some()
}

// Other targets continue to use the original windowed stage.
#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
mod platform {
    use super::*;
    pub(super) struct State;
    pub(super) fn start(_: &ActiveEventLoop) -> Option<(State, WorkArea, f64)> {
        None
    }
    pub(super) fn work_area(_: &winit::monitor::MonitorHandle) -> Option<WorkArea> {
        None
    }
    pub(super) fn cursor(_: &State, _: &WorkArea) -> Option<Vec2> {
        None
    }
    pub(super) fn windows(_: &State, _: &WorkArea) -> Option<Vec<WindowRect>> {
        None
    }
    pub(super) fn button(_: &State) -> bool {
        false
    }
    pub(super) fn attributes(attrs: WindowAttributes) -> WindowAttributes {
        attrs
    }
    pub(super) fn poll(_: &mut State) -> Vec<Event> {
        Vec::new()
    }
    pub(super) fn current(_: &State) -> Option<(PhysicalSize<u32>, f64)> {
        None
    }
    pub(super) fn set_pointer_region(_: &mut State, _: Option<&[(f32, f32, f32, f32)]>) {}
    pub(super) fn locate(_: &mut State, _: &WorkArea, _: &Window, _: Vec2, _: f64) -> Option<Vec2> {
        None
    }
    pub(super) fn cursor_in(_: &State, _: &WorkArea, _: &Window) -> Option<Vec2> {
        None
    }
    pub(super) fn watches_lesson(_: &State) -> bool {
        false
    }
    pub(super) fn has_global_cursor(_: &State) -> bool {
        false
    }
    pub(super) fn reports_windows(_: &State) -> bool {
        false
    }
    pub(super) fn uses_window(_: &State) -> bool {
        true
    }
    pub(super) fn begin_handover(_: &State) {}
    pub(super) fn end_handover(_: &State) {}
    pub(super) fn set_cursor_override(_: &State, _: Vec2) {}
}
