//! Only the first contact controls the plush. A finger covers a small disc
//! on the displayed pose, while the mouse picks a single point.
use crate::{pet::Pet, render::View, rig::Rig};
use glam::Vec2;
use winit::event::{DeviceId, Touch, TouchPhase};

struct Finger {
    id: (DeviceId, u64),
    origin: Vec2,
    offset: Vec2,
    slop: f32,
    still: bool,
}

#[derive(Default)]
pub struct TouchInput {
    primary: Option<Finger>,
    mouse_after: f32,
}
impl TouchInput {
    pub fn accepts_mouse(&self, now: f32) -> bool {
        // Some touchscreens send a second, emulated click on release.
        self.primary.is_none() && now >= self.mouse_after
    }
    pub fn cancel(&mut self, pet: &mut Pet, now: f32) {
        if self.primary.take().is_some() {
            self.mouse_after = now + 0.20;
        }
        pet.cancel();
    }
    pub fn event(
        &mut self,
        finger: Touch,
        now: f32,
        view: &View,
        scale_factor: f64,
        r: &Rig,
        pet: &mut Pet,
    ) {
        let id = (finger.device_id, finger.id);
        let q = view.world(Vec2::new(
            finger.location.x as f32,
            finger.location.y as f32,
        ));
        if finger.phase == TouchPhase::Started && self.primary.is_none() {
            if pet.brain.pointer.is_some() {
                pet.cancel();
            }
            // Size the contact in logical pixels. Cap it in model space so
            // a small plush still leaves room for empty-stage gestures.
            let px = scale_factor as f32 / view.scale;
            let radius = (11. * px).min(0.10);
            let hit = pet.drawing.pick_near(r, q, radius);
            let anchor = hit.map_or(q, |h| h.pos.truncate());
            self.primary = Some(Finger {
                id,
                origin: q,
                offset: anchor - q,
                slop: (7. * px).min(0.060),
                still: hit.is_some(),
            });
            pet.moved(r, anchor, now);
            pet.pointer.press(now, &mut pet.brain, hit, radius);
        } else if let Some(active) = self.primary.as_mut().filter(|f| f.id == id) {
            if finger.phase == TouchPhase::Cancelled {
                self.cancel(pet, now);
                return;
            }
            // Ignore only the initial wobble. After a drag starts, even
            // returning to the exact starting position must move the grip.
            active.still &= active.origin.distance(q) <= active.slop;
            let target = q + active.offset;
            // A quick flick may deliver the last position only on lift-off.
            if !active.still && pet.brain.pointer != Some(target) {
                pet.moved(r, target, now);
            }
            if finger.phase == TouchPhase::Ended {
                pet.button(r, false, now);
                self.cancel(pet, now);
            }
        }
    }
}
