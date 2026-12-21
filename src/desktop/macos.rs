//! AppKit uses screen points measured up from the bottom of the main display.
//!
//! Core Graphics reports window bounds in main-screen coordinates with a
//! top-left origin.  We only ask for the public window list and its geometry:
//! no window titles, images, Accessibility access, or Screen Recording access
//! are involved.
use super::{WindowRect, WorkArea};
use glam::Vec2;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEvent, NSScreen};
use objc2_foundation::MainThreadMarker;
use std::ffi::c_void;
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    monitor::MonitorHandle,
    platform::macos::WindowAttributesExtMacOS,
    window::WindowAttributes,
};

type CFIndex = isize;
type CFTypeRef = *const c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

const ON_SCREEN: u32 = 1;
const EXCLUDE_DESKTOP: u32 = 1 << 4;
const SINT64: i32 = 4;
const FLOAT64: i32 = 6;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGWindowNumber: CFTypeRef;
    static kCGWindowLayer: CFTypeRef;
    static kCGWindowBounds: CFTypeRef;
    static kCGWindowAlpha: CFTypeRef;
    static kCGWindowOwnerPID: CFTypeRef;

    fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> CFTypeRef;
    fn CGRectMakeWithDictionaryRepresentation(dictionary: CFTypeRef, rect: *mut CGRect) -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFArrayGetCount(array: CFTypeRef) -> CFIndex;
    fn CFArrayGetValueAtIndex(array: CFTypeRef, index: CFIndex) -> CFTypeRef;
    fn CFDictionaryGetValue(dictionary: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
    fn CFNumberGetValue(number: CFTypeRef, number_type: i32, value: *mut c_void) -> bool;
    fn CFRelease(object: CFTypeRef);
}

unsafe fn integer(dict: CFTypeRef, key: CFTypeRef) -> Option<i64> {
    let value = unsafe { CFDictionaryGetValue(dict, key) };
    if value.is_null() {
        return None;
    }
    let mut out = 0_i64;
    (unsafe { CFNumberGetValue(value, SINT64, &mut out as *mut _ as *mut c_void) }).then_some(out)
}

unsafe fn number(dict: CFTypeRef, key: CFTypeRef) -> Option<f64> {
    let value = unsafe { CFDictionaryGetValue(dict, key) };
    if value.is_null() {
        return None;
    }
    let mut out = 0_f64;
    (unsafe { CFNumberGetValue(value, FLOAT64, &mut out as *mut _ as *mut c_void) }).then_some(out)
}

unsafe fn window_from_dictionary(
    dict: CFTypeRef,
    area: &WorkArea,
    frame: (f32, f32, f32, f32),
    self_pid: i64,
) -> Option<WindowRect> {
    let id = unsafe { integer(dict, kCGWindowNumber) }? as u64;
    let owner = unsafe { integer(dict, kCGWindowOwnerPID) }?;
    let layer = unsafe { integer(dict, kCGWindowLayer) }?;
    let alpha = unsafe { number(dict, kCGWindowAlpha) }?;
    let bounds = unsafe { CFDictionaryGetValue(dict, kCGWindowBounds) };
    let mut rect = CGRect {
        origin: CGPoint { x: 0., y: 0. },
        size: CGSize {
            width: 0.,
            height: 0.,
        },
    };
    if owner == self_pid
        || layer != 0
        || alpha <= 0.01
        || bounds.is_null()
        || !unsafe { CGRectMakeWithDictionaryRepresentation(bounds, &mut rect) }
        || rect.size.width <= 1.
        || rect.size.height <= 1.
    {
        return None;
    }
    let left = (rect.origin.x * area.scale) as f32 - area.origin.x as f32;
    let top = (rect.origin.y * area.scale) as f32 - area.origin.y as f32;
    let right = left + (rect.size.width * area.scale) as f32;
    let bottom = top + (rect.size.height * area.scale) as f32;
    let tolerance = 3.;
    let fullscreen = left <= frame.0 + tolerance
        && top <= frame.1 + tolerance
        && right >= frame.2 - tolerance
        && bottom >= frame.3 - tolerance;
    Some(WindowRect {
        id,
        left,
        top,
        right,
        bottom,
        fullscreen,
        platform: true,
    })
}

/// Returns normal application windows from front to back.  A list rather than
/// a snapshot is deliberate: the desktop layer polls this while windows move.
pub(super) fn windows(area: &WorkArea) -> Option<Vec<WindowRect>> {
    let frame = (
        -area.origin.x as f32,
        -area.origin.y as f32,
        area.screen_size.width as f32 - area.origin.x as f32,
        area.screen_size.height as f32 - area.origin.y as f32,
    );
    // SAFETY: Core Graphics returns a retained CFArray. All values borrowed
    // from it remain valid until the final CFRelease below.
    let list = unsafe { CGWindowListCopyWindowInfo(ON_SCREEN | EXCLUDE_DESKTOP, 0) };
    if list.is_null() {
        return None;
    }
    let self_pid = i64::from(std::process::id());
    let mut out = Vec::new();
    let count = unsafe { CFArrayGetCount(list) };
    for index in 0..count {
        // SAFETY: the window-list dictionaries contain the documented numeric
        // fields and a bounds dictionary. Missing or malformed entries are
        // simply skipped.
        let dict = unsafe { CFArrayGetValueAtIndex(list, index) };
        let Some(window) = (unsafe { window_from_dictionary(dict, area, frame, self_pid) }) else {
            continue;
        };
        out.push(window);
    }
    unsafe { CFRelease(list) };
    Some(out)
}

fn primary_work_area() -> Option<WorkArea> {
    let screens = NSScreen::screens(MainThreadMarker::new()?);
    let screen = screens.first()?;
    let frame = screen.frame();
    let work = screen.visibleFrame();
    let scale = screen.backingScaleFactor();
    let top = work.origin.y + work.size.height;
    let origin = LogicalPosition::new(work.origin.x, frame.size.height - top);
    let size = LogicalSize::new(work.size.width, work.size.height);
    Some(WorkArea {
        origin: origin.to_physical(scale),
        size: size.to_physical(scale),
        screen_size: LogicalSize::new(frame.size.width, frame.size.height).to_physical(scale),
        top,
        scale,
    })
}

pub(super) fn work_area(_: &MonitorHandle) -> Option<WorkArea> {
    primary_work_area()
}

pub(super) fn cursor(area: &WorkArea) -> Option<Vec2> {
    // SAFETY: called by the AppKit event loop on the main thread. Only the
    // current location is read, including while the window ignores clicks.
    let p = unsafe { NSEvent::mouseLocation() };
    Some(Vec2::new(
        (p.x * area.scale) as f32 - area.origin.x as f32,
        ((area.top - p.y) * area.scale) as f32,
    ))
}

/// Whether the primary button is down, whichever window it went down in.
pub(super) fn button() -> bool {
    // SAFETY: a class property that reads the current hardware state.
    unsafe { NSEvent::pressedMouseButtons() & 1 != 0 }
}

pub(super) fn attributes(attrs: WindowAttributes) -> WindowAttributes {
    attrs.with_has_shadow(false).with_accepts_first_mouse(true)
}

pub(super) fn leave_dock() {
    if let Some(mtm) = MainThreadMarker::new() {
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a logged-in macOS desktop"]
    fn native_window_geometry_is_finite() {
        // Rust tests run on a worker thread. Core Graphics permits this,
        // while NSScreen belongs to the main AppKit event loop.
        let size = winit::dpi::PhysicalSize::new(1920, 1080);
        let area = WorkArea {
            origin: winit::dpi::PhysicalPosition::new(0, 0),
            size,
            screen_size: size,
            top: 1080.,
            scale: 1.,
        };
        let windows = windows(&area).expect("Core Graphics window query");
        assert!(!windows.is_empty(), "logged-in desktop has an app window");
        for window in windows {
            assert!(window.left.is_finite() && window.top.is_finite());
            assert!(window.right > window.left && window.bottom > window.top);
        }
    }
}
