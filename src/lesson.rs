//! The tutorial teaches with her ordinary reactions. Each step only watches
//! the same brain that runs on the desktop, so nothing here is staged.
use crate::{
    brain::{Action, Intent, ease},
    pet::Pet,
};
use glam::Vec2;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Call,
    Hang,
    Swing,
    Pat,
    Lift,
}

// Long enough to read a line that succeeds at once, then to see it succeed.
const READ: f32 = 1.5;
const PRAISE: f32 = 0.9;
// Half swings in each direction. A gentle wave of the mouse reaches this
// lean well before it is rough enough to annoy her.
const SWINGS: u8 = 4;
const LEAN: f32 = 0.10;
const PATTED: f32 = 0.45;
const LIFTED: f32 = 0.20;

// How long the demonstration's path is remembered, and how finely.
const MEMORY: f32 = 0.24;
const SAMPLES: usize = 30;

/// The cursor that acts out a step until the real one takes over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Demo {
    pub at: Vec2,
    pub pressed: bool,
    pub opacity: f32,
}

pub struct Lesson {
    pub step: Step,
    pub shown: f32,
    /// Seconds since the current step succeeded.
    pub praise: Option<f32>,
    idle: f32,
    pointer: Option<Vec2>,
    side: f32,
    swings: u8,
}

impl Lesson {
    pub fn new(pet: &mut Pet) -> Self {
        pet.brain.attentive = true;
        Self {
            step: Step::Call,
            shown: 0.,
            praise: None,
            idle: 1.,
            pointer: None,
            side: 0.,
            swings: 0,
        }
    }

    fn start(&mut self, step: Step) {
        self.step = step;
        self.shown = 0.;
        self.praise = None;
        self.side = 0.;
        self.swings = 0;
        self.idle = 0.;
    }

    fn achieved(&mut self, pet: &Pet) -> bool {
        let b = &pet.brain;
        match self.step {
            Step::Call => b.chase_active || b.act == Action::Hang,
            Step::Hang => b.act == Action::Hang,
            Step::Swing => {
                if b.sway.abs() > LEAN && b.sway.signum() != self.side {
                    self.side = b.sway.signum();
                    self.swings += 1;
                }
                self.swings >= SWINGS
            }
            Step::Pat => b.act == Action::Pat && b.t >= PATTED,
            Step::Lift => b.act == Action::Hold && b.y > LIFTED && self.shown >= READ,
        }
    }

    // She can trip, tire or be dropped. Go back to the call that starts over.
    fn lost(&self, pet: &Pet) -> bool {
        let b = &pet.brain;
        match self.step {
            Step::Hang => !b.chase_active && b.act != Action::Hang,
            Step::Swing => b.act != Action::Hang,
            _ => false,
        }
    }

    /// Returns true once, when the last lift turns her into a desktop pet.
    pub fn advance(&mut self, pet: &mut Pet, dt: f32) -> bool {
        self.shown += dt;
        self.idle += dt;
        if pet.brain.pointer != self.pointer {
            self.pointer = pet.brain.pointer;
            if self.pointer.is_some() {
                self.idle = 0.;
            }
        }
        if matches!(self.step, Step::Hang | Step::Swing) {
            pet.brain.keep_grip();
        }
        if self.praise.is_none() {
            if self.achieved(pet) {
                if self.step == Step::Lift {
                    pet.brain.attentive = false;
                    return true;
                }
                self.praise = Some(0.);
            } else if self.lost(pet) {
                self.start(Step::Call);
            }
            return false;
        }
        let praise = self.praise.get_or_insert(0.);
        *praise += dt;
        if *praise < PRAISE || self.shown < READ {
            return false;
        }
        let next = match self.step {
            Step::Call => Step::Hang,
            Step::Hang => Step::Swing,
            Step::Swing => Step::Pat,
            Step::Pat | Step::Lift => Step::Lift,
        };
        // Her head has to come off the cursor before it can be stroked.
        if self.step == Step::Swing && pet.brain.act == Action::Hang {
            pet.brain.respond(Intent::Release(Vec2::ZERO));
        }
        self.start(next);
        false
    }

    pub fn demo(&self, pet: &Pet) -> Option<Demo> {
        let opacity = ease(self.idle, 0.8, 1.1);
        if self.praise.is_some() || opacity == 0. {
            return None;
        }
        self.example(pet).map(|demo| Demo {
            opacity: opacity * demo.opacity,
            ..demo
        })
    }

    /// The way the demonstration came, fading with age from the present back.
    pub fn trail(&self, pet: &Pet) -> Vec<Demo> {
        let Some(now) = self.demo(pet) else {
            return vec![];
        };
        (0..SAMPLES)
            .map(|i| i as f32 / SAMPLES as f32)
            .take_while(|age| age * MEMORY <= self.shown)
            .filter_map(|age| {
                let then = self.example_at(pet, self.shown - age * MEMORY)?;
                Some(Demo {
                    opacity: now.opacity * then.opacity * (1. - age),
                    ..then
                })
            })
            .collect()
    }

    /// The motion to copy. Following it exactly must complete the step.
    pub fn example(&self, pet: &Pet) -> Option<Demo> {
        self.example_at(pet, self.shown)
    }

    fn example_at(&self, pet: &Pet, t: f32) -> Option<Demo> {
        let b = &pet.brain;
        // Act beside her, on the roomier side of the stage.
        let aside = if b.x > 0. { -1.55 } else { 1.55 };
        let wave = |t: f32, rate: f32| (t * rate * TAU).sin();
        let (_, top) = pet.drawing.bounds();
        let still = |at| Demo {
            at,
            pressed: false,
            opacity: 1.,
        };
        Some(match self.step {
            Step::Call => {
                let t = t % 2.6;
                let energy = ease(t, 0.15, 0.3) * (1. - ease(t, 1.5, 1.65));
                still(Vec2::new(aside + 0.42 * energy * wave(t, 3.2), 1.45))
            }
            // Only a cursor held too high needs help at this point.
            Step::Hang if b.act == Action::Pant => {
                still(Vec2::new(b.x + 0.45, 1.2 + 0.25 * wave(t, 0.5).max(0.)))
            }
            Step::Hang => return None,
            Step::Swing => {
                let aside = if b.x > 0. { -1.7 } else { 1.7 };
                still(Vec2::new(aside + 0.45 * wave(t, 0.7), 1.45))
            }
            Step::Pat if matches!(b.act, Action::Drop | Action::Land) => return None,
            Step::Pat => still(Vec2::new(b.x + 0.2 * wave(t, 0.8), top.y - 0.24)),
            Step::Lift if b.act == Action::Hold => return None,
            Step::Lift => {
                let t = t % 2.6;
                let up = 0.75 * ease(t, 0.6, 1.5);
                Demo {
                    at: Vec2::new(b.x, top.y - 0.42 + up),
                    pressed: (0.4..2.1).contains(&t),
                    opacity: ease(t, 0., 0.2) * (1. - ease(t, 2.2, 2.45)),
                }
            }
        })
    }
}
