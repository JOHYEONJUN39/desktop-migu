//! The first launch on screen: what its window shows, and how far the words
//! have faded once it is over. The lesson itself lives in lesson.rs.
use crate::{
    brain::ease,
    guide::{Card, Guide, Scene},
    lesson::Lesson,
    pet::Pet,
};

const FADE: f32 = 0.45;

pub struct Tutorial {
    pub lesson: Lesson,
    pub guide: Guide,
    pub card: Card,
    fade: Option<f32>,
}

impl Tutorial {
    pub fn new(lesson: Lesson, guide: Guide, card: Card) -> Self {
        Self {
            lesson,
            guide,
            card,
            fade: None,
        }
    }

    pub fn open(&self) -> bool {
        self.fade.is_none()
    }

    pub fn dismiss(&mut self) {
        self.fade = Some(0.);
    }

    /// Returns true when the words have vanished.
    pub fn faded(&mut self, dt: f32) -> bool {
        self.fade.as_mut().is_some_and(|t| {
            *t += dt;
            *t >= FADE
        })
    }

    /// The guide draws the scene, so hand both out together.
    pub fn scene(&mut self, pet: &Pet) -> (&mut Guide, Scene<'_>) {
        let teaching = self.fade.is_none();
        let scene = Scene {
            card: self.card,
            lesson: &self.lesson,
            demo: teaching.then(|| self.lesson.demo(pet)).flatten(),
            trail: if teaching {
                self.lesson.trail(pet)
            } else {
                vec![]
            },
            opacity: 1. - ease(self.fade.unwrap_or(0.), 0., FADE),
        };
        (&mut self.guide, scene)
    }
}
