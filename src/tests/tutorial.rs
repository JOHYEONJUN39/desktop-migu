//! Play the whole tutorial with a simulated mouse, in its own window.
use super::capture;
use crate::{
    brain::Action,
    desktop,
    guide::{Card, Guide, SIZE},
    lesson::{Lesson, Step},
    pet::Pet,
    rig::{self, Rig},
    strings::Language,
    tutorial::Tutorial,
};
use anyhow::Result;
use glam::Vec2;
use std::{f32::consts::TAU, path::PathBuf, sync::OnceLock};
use wgpu::TextureFormat;

const DT: f32 = 1. / 60.;
const SCREEN: [u32; 2] = [1440, 860];

fn card(dpi: f32) -> Card {
    Card::new((SIZE * dpi).to_array().map(|x| x as u32), dpi)
}

fn rig() -> &'static Rig {
    static R: OnceLock<Rig> = OnceLock::new();
    R.get_or_init(|| Rig::load().unwrap())
}

struct Player {
    pet: Pet,
    lesson: Lesson,
    t: f32,
    finished: bool,
}

impl Player {
    fn new(seed: u64) -> Self {
        let card = card(1.);
        let view = card.view(&desktop::view(SCREEN[0], SCREEN[1], 1., 1.));
        let mut pet = Pet::new(rig(), seed, card.limits(&view));
        let lesson = Lesson::new(&mut pet);
        Self {
            pet,
            lesson,
            t: 0.,
            finished: false,
        }
    }
    fn tick(&mut self, pointer: Option<Vec2>) {
        self.t += DT;
        if let Some(q) = pointer {
            self.pet.moved(rig(), q, self.t);
        }
        self.pet.advance(rig(), DT, self.t);
        self.finished |= self.lesson.advance(&mut self.pet, DT);
        let (lo, hi) = self.pet.drawing.bounds();
        let l = self.pet.brain.limits;
        assert!(
            lo.y > -1e-3 && hi.y < l.y + 1e-3 && lo.x > -l.x - 1e-3 && hi.x < l.x + 1e-3,
            "left the window during {:?}: {lo} {hi}",
            self.pet.brain.act
        );
    }
    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            self.tick(None);
        }
    }
    /// Move as a person would until the step changes.
    fn perform(&mut self, seconds: f32, at: impl Fn(&Pet, f32) -> Vec2) -> bool {
        let step = self.lesson.step;
        for i in 0..(seconds / DT) as usize {
            let q = at(&self.pet, i as f32 * DT);
            self.tick(Some(q));
            if self.finished || self.lesson.step != step {
                return true;
            }
        }
        false
    }
    fn call(&mut self) {
        let side = if self.pet.brain.x > 0. { -1.5 } else { 1.5 };
        assert!(self.perform(6., |_, t| {
            let sway = if t < 1.3 { (t * 2.5 * TAU).sin() } else { 0. };
            Vec2::new(side + 0.3 * sway, 1.45)
        }));
        assert_eq!(self.lesson.step, Step::Hang);
        let home = self.pet.brain.pointer.unwrap();
        assert!(self.perform(12., |_, _| home), "{:?}", self.pet.brain.act);
    }
    fn swing(&mut self) {
        let home = self.pet.brain.pointer.unwrap();
        assert!(
            self.perform(8., |_, t| home + Vec2::X * 0.4 * (t * 0.75 * TAU).sin()),
            "{:?}",
            self.pet.brain.act
        );
    }
    fn pat(&mut self) {
        assert!(
            self.perform(10., |p, t| {
                let top = p.drawing.bounds().1.y;
                Vec2::new(p.brain.x + 0.2 * (t * 1.2 * TAU).sin(), top - 0.3)
            }),
            "{:?}",
            self.pet.brain.act
        );
    }
    /// Take her by the vest and raise the mouse.
    fn lift(&mut self) {
        let q = {
            let d = &self.pet.drawing;
            let points = &d.points[rig().parts[rig::VEST].vertices.clone()];
            let center = points.iter().sum::<glam::Vec3>() / points.len() as f32;
            d.screen_point(center.truncate())
        };
        self.tick(Some(q));
        self.pet.button(rig(), true, self.t);
        assert!(self.perform(3., |_, t| q + Vec2::Y * (t * 0.9).min(1.)));
    }
}

#[test]
fn ordinary_hands_finish_every_step_in_order() {
    for seed in 1..=8 {
        let mut p = Player::new(seed);
        p.wait(2.5);
        assert_eq!(p.lesson.step, Step::Call, "nothing succeeds by itself");
        p.call();
        assert_eq!(p.lesson.step, Step::Swing);
        p.swing();
        assert_eq!(p.lesson.step, Step::Pat, "seed {seed}");
        assert_eq!(p.pet.brain.act, Action::Drop, "lets go to be stroked");
        p.pat();
        assert_eq!(p.lesson.step, Step::Lift);
        assert!(!p.finished);
        p.wait(1.5);
        p.lift();
        assert!(p.finished && p.pet.brain.act == Action::Hold);
        assert!(!p.pet.brain.attentive);
    }
}

#[test]
fn reading_is_never_rushed_and_letting_go_returns_to_the_call() {
    let mut p = Player::new(5);
    p.call();
    // Nobody moves while reading. The usual grip would give out after 6 s.
    p.wait(12.);
    assert_eq!(
        (p.lesson.step, p.pet.brain.act),
        (Step::Swing, Action::Hang)
    );
    p.pet.button(rig(), true, p.t);
    p.pet.button(rig(), false, p.t);
    p.wait(0.1);
    assert_eq!(p.lesson.step, Step::Call);
    p.wait(3.);
    p.call();
    assert_eq!(p.lesson.step, Step::Swing);
}

#[test]
fn she_stays_close_while_waiting_for_the_first_call() {
    for seed in 1..=6 {
        let mut p = Player::new(seed);
        for _ in 0..(40. / DT) as usize {
            p.tick(None);
            let act = p.pet.brain.act;
            assert!(!act.travels() && !act.lying(), "{act:?}");
        }
        assert_eq!(p.lesson.step, Step::Call);
    }
}

#[test]
fn the_demonstration_yields_to_the_real_mouse() {
    let mut p = Player::new(2);
    p.wait(0.5);
    assert!(p.lesson.demo(&p.pet).is_some());
    p.tick(Some(Vec2::new(1., 1.)));
    assert!(p.lesson.demo(&p.pet).is_none());
    p.wait(1.5);
    assert_eq!(p.lesson.demo(&p.pet).unwrap().opacity, 1.);
}

// Afterimages belong to the demonstration. They come and go with it.
#[test]
fn the_demonstration_leaves_a_trail_only_while_it_moves() {
    let mut p = Player::new(4);
    p.wait(1.3);
    let length = |p: &Player| -> f32 {
        let trail = p.lesson.trail(&p.pet);
        assert_eq!(Some(trail[0].at), p.lesson.demo(&p.pet).map(|demo| demo.at));
        assert!(trail.windows(2).all(|w| w[0].opacity > w[1].opacity));
        trail.windows(2).map(|w| w[0].at.distance(w[1].at)).sum()
    };
    assert!(length(&p) > 0.5);
    // The wave rests before it repeats.
    p.wait(1.);
    assert_eq!(length(&p), 0.);
    p.tick(Some(Vec2::new(3., 1.)));
    assert!(p.lesson.trail(&p.pet).is_empty());
}

// Nobody should learn a motion from the demonstration that fails to work.
#[test]
fn copying_the_demonstration_completes_every_step() {
    for seed in 1..=8 {
        let mut p = Player::new(seed);
        p.wait(1.);
        let mut q = Vec2::new(1.5, 1.45);
        let mut pressed = false;
        let mut step = Step::Call;
        let mut offset = Vec2::ZERO;
        let mut since = 0.;
        while !p.finished {
            if p.lesson.step != step {
                let next = p.lesson.step;
                assert!(next as u8 > step as u8, "seed {seed}: {step:?} to {next:?}");
                (step, since, offset) = (next, 0., Vec2::ZERO);
                // She already hangs from the mouse, wherever that is.
                if step == Step::Swing {
                    offset = q - p.lesson.example(&p.pet).unwrap().at;
                }
            }
            since += DT;
            assert!(since < 12., "seed {seed}: stuck on {step:?}");
            if p.lesson.praise.is_none() {
                match p.lesson.example(&p.pet) {
                    Some(demo) => {
                        q = demo.at + offset;
                        p.tick(Some(q));
                        if demo.pressed != pressed {
                            pressed = demo.pressed;
                            p.pet.button(rig(), pressed, p.t);
                        }
                        continue;
                    }
                    None if step == Step::Lift => q.y += 0.6 * DT,
                    None => {}
                }
            }
            p.tick(Some(q));
        }
    }
}

// The same hand in two worlds. Every later frame must also match, so no
// position can have been left behind at the old origin.
#[test]
fn changing_the_world_origin_never_moves_her_on_screen() {
    let by = Vec2::new(0.7, 1.6);
    let held = || {
        let mut p = Player::new(3);
        p.pet.brain.limits = Vec2::splat(40.);
        p.call();
        p.swing();
        p.pat();
        p.wait(1.5);
        p.lift();
        // The lean eases in near the floor, which is a real difference in
        // height. Compare the two worlds from above it.
        let q = p.pet.brain.pointer.unwrap();
        for i in 0..90 {
            p.tick(Some(q + Vec2::Y * (i as f32 * 0.02)));
        }
        p
    };
    let (mut p, mut q) = (held(), held());
    let same = |p: &Player, q: &Player, when: usize| {
        for (a, b) in p.pet.drawing.points.iter().zip(&q.pet.drawing.points) {
            let a = p.pet.drawing.screen_point(a.truncate()) + by;
            let b = q.pet.drawing.screen_point(b.truncate());
            assert!(a.distance(b) < 2e-3, "frame {when}: {a} {b}");
        }
    };
    q.pet.relocate(by);
    same(&p, &q, 0);
    let hand = p.pet.brain.pointer.unwrap();
    for i in 1..150 {
        let t = i as f32 * DT;
        let at = hand + Vec2::new(0.5 * (t * 4.).sin(), 0.2 * (t * 3.).sin());
        for (p, at) in [(&mut p, at), (&mut q, at + by)] {
            p.t += DT;
            p.pet.moved(rig(), at, p.t);
            p.pet.advance(rig(), DT, p.t);
        }
        assert_eq!(p.pet.brain.act, Action::Hold);
        same(&p, &q, i);
    }
}

#[test]
fn the_window_shows_her_desktop_size_with_its_edge_as_the_floor() {
    for (size, dpi) in [
        ([1440, 860], 1.),
        ([2880, 1720], 2.),
        ([3840, 2080], 1.5),
        ([1024, 560], 1.),
    ] {
        let home = desktop::view(size[0], size[1], dpi, 1.);
        let card = card(dpi);
        let view = card.view(&home);
        let [w, h] = view.size.map(|x| x as f32);
        assert_eq!(view.scale, home.scale);
        assert!((h - 2. * dpi..h).contains(&view.origin.y));
        let l = card.limits(&view);
        let (lo, hi) = (view.screen(Vec2::new(-l.x, l.y)), view.screen(l));
        assert!(lo.x > 0. && hi.x < w && lo.y > 100. * dpi);
    }
}

// The new window takes over in the middle of a drag, while both are visible.
#[test]
fn handing_her_to_the_desktop_keeps_her_under_the_same_pixels() {
    let home = desktop::view(SCREEN[0], SCREEN[1], 1., 1.);
    let old = card(1.).view(&home);
    let hand = Vec2::new(0.4, 1.3);
    // Where the tutorial window sits in the desktop's own pixels.
    for corner in [Vec2::new(400., 180.), Vec2::new(-90., 500.)] {
        let at = old.screen(hand) + corner;
        let (by, after) = desktop::hand_over(&old, &home, hand, at);
        for p in [hand, Vec2::ZERO, Vec2::new(-1.2, 0.8)] {
            let was = old.screen(p) + corner;
            assert!(home.screen(p + by).distance(was) < 1e-2);
            assert!((after.screen(p + by) + corner).distance(was) < 1e-2);
        }
    }
}

/// Stills of every step in every language, at Retina scale.
#[test]
#[ignore = "writes tutorial stills to MIGU_OUT"]
fn tutorial_stills() -> Result<()> {
    let root = PathBuf::from(std::env::var("MIGU_OUT")?);
    std::fs::create_dir_all(&root)?;
    let card = card(2.);
    let view = card.view(&desktop::view(SCREEN[0] * 2, SCREEN[1] * 2, 2., 1.));
    let [w, h] = view.size;
    let mut camera = capture::Camera::new(rig(), w, h, 1.)?;
    camera.view = view;
    for language in Language::ALL {
        let mut p = Player::new(4);
        let guide = Guide::new(&camera.renderer.d, TextureFormat::Rgba8Unorm, language);
        let lesson = Lesson::new(&mut p.pet);
        let mut tutorial = Tutorial::new(lesson, guide, card);
        let mut save = |name: &str, p: &mut Player| {
            std::mem::swap(&mut tutorial.lesson, &mut p.lesson);
            let frame = camera.record(|r, enc, target, view| {
                let (guide, scene) = tutorial.scene(&p.pet);
                r.paint_lesson(enc, target, view, &p.pet.drawing, guide, &scene);
            });
            std::mem::swap(&mut tutorial.lesson, &mut p.lesson);
            let path = root.join(format!("{language:?}-{name}.png"));
            capture::save(path, w, h, &frame?)
        };
        p.wait(1.4);
        save("1-call", &mut p)?;
        p.call();
        p.wait(1.8);
        save("3-swing", &mut p)?;
        if language != Language::Korean {
            continue;
        }
        p.swing();
        p.wait(2.9);
        save("4-pat", &mut p)?;
        let was = p.lesson.step;
        let top = p.pet.drawing.bounds().1.y;
        while p.lesson.praise.is_none_or(|t| t < 0.5) {
            assert_eq!(p.lesson.step, was);
            let x = p.pet.brain.x + 0.2 * (p.t * 1.2 * TAU).sin();
            p.tick(Some(Vec2::new(x, top - 0.3)));
        }
        save("4-praise", &mut p)?;
        p.wait(2.);
        while p.lesson.shown % 2.6 < 1.2 {
            p.wait(DT);
        }
        save("5-lift", &mut p)?;
    }
    Ok(())
}
