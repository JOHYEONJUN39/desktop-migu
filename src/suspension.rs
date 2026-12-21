//! A point on the cloth is the pivot. The centre of mass follows below
//! it with a damped swing, even if the grip is below the waist.
use crate::physics::GRAVITY;
use crate::{
    brain::{Action::*, Brain, ease, wrap},
    rig::{BOOTS, CAP, LEGS, Rig, SKIRT, TAILS, TIE, VEST, WAIST_RIBBON},
};
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

// The first arc establishes the tangent and confirms a circle. Allow for
// that lead-in so the spirals appear towards the end of the third turn.
const DIZZY_TRAVEL: f32 = 2.65 * TAU;

#[derive(Default)]
pub struct Suspension {
    pub angle: f32,
    speed: f32,
    goal: f32,
    pub lever: Vec2,
}
impl Suspension {
    pub fn moving(&self) -> bool {
        self.speed.abs() > 0.01 || (self.goal - self.angle).abs() > 0.002
    }
    pub fn aim(&mut self, r: &Rig, b: &Brain, points: &[Vec3], actor: Mat4, clasp: Option<Vec3>) {
        self.goal = if let Some(h) = b.hold {
            let center = |part: usize| {
                let (lo, hi) = points[r.parts[part].vertices.clone()].iter().fold(
                    (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                    |(lo, hi), &p| (lo.min(p), hi.max(p)),
                );
                (lo + hi) * 0.5
            };
            let feet = (center(BOOTS[0]) + center(BOOTS[1])) * 0.5;
            // The head is the heaviest part. Fabric near the chest bunches in
            // the fingers, giving a stable short lever near the centre.
            let mass = feet.lerp(center(CAP), 0.56);
            let pivot = clasp.unwrap_or_else(|| h.position(r, points));
            let mut lever = actor.transform_vector3(pivot - mass).truncate();
            self.lever = lever;
            if matches!(h.part, VEST | TIE | SKIRT | WAIST_RIBBON) {
                lever.y = 0.218;
            } else if TAILS.contains(&h.part) {
                lever.x += 0.145 * lever.x.signum();
            }
            let mut target = lever.x.atan2(lever.y);
            let lifted = b.pointer.unwrap_or(h.pos.truncate()).y;
            if BOOTS.contains(&h.part) || LEGS.contains(&h.part) {
                // Keep the side of the flip stable when the legs cross in
                // projection. Ground contact limits rotation early in a lift.
                if self.angle.abs() > 1.7 && target.abs() > 1.7 {
                    target = self.angle + wrap(target - self.angle);
                }
                target *= ease(lifted, 0.13, 1.55);
            } else if TAILS.contains(&h.part) {
                target *= ease(lifted, 0.51, 1.72);
            } else {
                target *= ease(lifted, 0.28, 1.14);
            }
            target.clamp(-1.1 * PI, 1.1 * PI) * b.pickup
        } else {
            self.lever = Vec2::Y * 0.30;
            0.
        };
    }
    pub fn advance(&mut self, b: &Brain, dt: f32) {
        if self.angle == 0. && self.goal == 0. && self.speed == 0. {
            return;
        }
        if b.act == Drop {
            self.speed *= (-1.6 * dt).exp();
            self.angle += self.speed * dt;
            return;
        }
        let (frequency, damping) = match b.act {
            Hold => (11. - 2.25 * self.lever.length().min(1.), 0.74),
            Land => (11., 0.86),
            _ => (15., 0.90),
        };
        let goal = if b.act == Hold { self.goal } else { 0. };
        let force =
            (goal - self.angle) * frequency * frequency - 2. * damping * frequency * self.speed;
        self.speed = (self.speed + force * dt).clamp(-9., 9.);
        self.angle += self.speed * dt;
        if goal == 0. && self.angle.abs() < 0.001 && self.speed.abs() < 0.012 {
            self.angle = 0.;
            self.speed = 0.;
        }
    }
}

// Track the pin independently of the animation clock. The cross product
// around a lagging centre measures the signed orbital speed, while the arm
// from the plush's own centre accounts for the changing moment of inertia.
#[derive(Default)]
pub struct Spin {
    previous: Option<Vec2>,
    since_motion: f32,
    lag: Vec2,
    tangent: Vec2,
    sweep: f32,
    speed: f32,
    coast: f32,
    travel: f32,
    pub velocity: Vec2,
    pub acceleration: Vec2,
    pub angle: f32,
    pub dizzy: f32,
}
impl Spin {
    pub fn relocate(&mut self, by: Vec2) {
        self.previous = self.previous.map(|p| p + by);
    }
    pub fn clear_dizziness(&mut self) {
        self.travel = 0.;
        self.dizzy = 0.;
    }
    pub fn angular_velocity(&self) -> f32 {
        self.speed
    }
    pub fn direction(&self) -> f32 {
        self.speed.signum()
    }
    pub fn circling(&self) -> bool {
        self.coast > 0. || self.sweep.abs() > 0.82
    }
    pub fn orbiting(&self) -> bool {
        self.angle.abs() > 0.0001 || self.speed.abs() > 0.012
    }
    pub fn advance(&mut self, point: Option<Vec2>, lever: Vec2, dt: f32, falling: bool) {
        if dt < 0.00001 {
            return;
        }
        let delta = point.zip(self.previous).map_or(Vec2::ZERO, |(a, b)| a - b);
        let moved = delta.length_squared() > 1e-12;
        // A redraw can fall between pointer reports. Measure torque over
        // the time the mouse actually took to travel this chord.
        let sample_dt = dt + self.since_motion.min(0.04);
        self.since_motion = if moved || self.previous.is_none() || point.is_none() {
            0.
        } else {
            sample_dt
        };
        self.previous = point;
        let raw = (delta / dt).clamp_length_max(17.);
        let filter = |k: f32| 1. - (-k * dt).exp();
        let old_velocity = self.velocity;
        self.velocity = self.velocity.lerp(raw, filter(34.));
        self.acceleration = self
            .acceleration
            .lerp((self.velocity - old_velocity) / dt, filter(17.));
        if point.is_none() {
            self.acceleration = Vec2::ZERO;
        }
        self.dizzy = (self.dizzy - dt).max(0.);
        self.coast = (self.coast - dt).max(0.);
        if point.is_none() {
            self.lag = Vec2::ZERO;
            self.sweep = 0.;
            self.tangent = Vec2::ZERO;
        }
        // A return stroke on the same line is a swing, not half a spin.
        // Use a finite memory so a single kink never sustains rotation.
        let tangent = self.velocity.normalize_or_zero();
        let turn = self
            .tangent
            .perp_dot(tangent)
            .atan2(self.tangent.dot(tangent));
        self.sweep *= (-dt * 3.0).exp();
        if self.velocity.length() > 0.78 && point.is_some() {
            if turn.abs() > 1.67 {
                self.sweep = 0.;
            } else {
                self.sweep = (self.sweep + turn).clamp(-4., 4.);
            }
            self.tangent = tangent;
        } else {
            self.sweep *= (-dt * 12.).exp();
            self.tangent = Vec2::ZERO;
        }
        self.lag = (self.lag * (-dt * 5.5).exp() + delta).clamp_length_max(1.25);
        let drive_velocity = self
            .velocity
            .lerp((delta / sample_dt).clamp_length_max(17.), 0.74);
        let pin = |r: Vec2| r.perp_dot(drive_velocity) / (r.length_squared() + 0.011);
        let orbit = pin(self.lag);
        let conviction = ease(self.sweep.abs(), 0.48, 1.32) * ease(orbit.abs(), 1.4, 5.0);
        let driving = moved && conviction > 0.01 && orbit * self.sweep > 0.;
        let distance = lever.length().min(1.);
        if driving {
            // Count only driven arcs. A reversal or the free swing after
            // release must not turn a short drag into another revolution.
            self.travel = (self.travel + turn.abs()).min(DIZZY_TRAVEL);
            if self.travel >= DIZZY_TRAVEL {
                self.dizzy = 2.35;
            }
            let grip = pin(lever + self.lag).clamp(-18., 18.);
            let drive = (orbit * 1.186 + (grip - orbit).clamp(-6., 6.) * 0.07).clamp(-18., 18.);
            let response = 1. - (-(23. - 6. * distance) * sample_dt).exp();
            self.speed += (drive - self.speed) * response * conviction;
            self.coast = 0.115;
        } else if !falling
            && self.coast > 0.
            && (moved || point.is_none() || self.since_motion > 0.021)
        {
            self.speed *= (-3.7 * dt).exp();
        }
        if falling {
            // Gravity goes through the free centre of mass. Keep the
            // angular momentum until contact, with only light air drag.
            self.coast = 0.;
            // A partial circle cannot be carried into a later pickup.
            self.travel = 0.;
            self.speed *= (-1.35 * dt).exp();
            self.angle = wrap(self.angle + self.speed * dt);
        } else if self.coast > 0. {
            // The centre trails a moving pin. Gravity slows the ascent
            // and accelerates the downward half of every revolution.
            let torque = lever.x * GRAVITY / (lever.length_squared() + 0.092);
            self.speed = (self.speed + torque * dt).clamp(-19., 19.);
            self.angle = wrap(self.angle + self.speed * dt);
        } else {
            self.travel = (self.travel - 4.2 * dt).max(0.);
            // Settle on the nearest turn. Damping is continuous across ±π.
            let steps = (dt * 144.).ceil().max(1.) as usize;
            let h = dt / steps as f32;
            for _ in 0..steps {
                let stiffness = if point.is_some() {
                    GRAVITY / (0.22 + 0.36 * distance)
                } else {
                    87.
                };
                let restore = 0.74 * self.angle.sin() + 0.26 * self.angle;
                self.speed += (-stiffness * restore - 1.44 * stiffness.sqrt() * self.speed) * h;
                self.angle = wrap(self.angle + self.speed * h);
            }
            if self.speed.abs() < 0.015 && self.angle.abs() < 0.002 {
                self.angle = 0.;
                self.speed = 0.;
            }
        }
    }
}

#[cfg(test)]
mod spin_tests {
    use super::*;

    #[test]
    fn three_turns_trigger_dizziness_in_both_directions() {
        for (rate, hz) in [(20., 2.), (60., 1.), (120., 1.5), (120., 2.)] {
            for direction in [-1., 1.] {
                let mut spin = Spin::default();
                for frame in 0..=(rate * 3. / hz) as usize {
                    let angle = direction * frame as f32 * TAU * hz / rate;
                    spin.advance(
                        Some(Vec2::from_angle(angle) * 0.4),
                        Vec2::Y * 0.42,
                        1. / rate,
                        false,
                    );
                    if angle.abs() <= 2. * TAU {
                        assert_eq!(spin.dizzy, 0.);
                    }
                }
                assert!(
                    spin.travel >= DIZZY_TRAVEL,
                    "{rate} Hz, {direction}: {}",
                    spin.travel
                );
                assert!(spin.dizzy > 0., "{rate} Hz, {direction}");
            }
        }
    }

    #[test]
    fn short_or_straight_motion_does_not_make_her_dizzy() {
        let rate = 120.;
        let mut spin = Spin::default();
        for frame in 0..(rate * 2.) as usize {
            let angle = frame as f32 * TAU / rate;
            spin.advance(
                Some(Vec2::from_angle(angle) * 0.58),
                Vec2::Y * 0.42,
                1. / rate,
                false,
            );
        }
        assert!(spin.travel < DIZZY_TRAVEL);
        assert_eq!(spin.dizzy, 0.);

        let mut spin = Spin::default();
        for frame in 0..rate as usize {
            let x = if frame % 2 == 0 { -0.72 } else { 0.72 };
            spin.advance(Some(Vec2::new(x, 1.2)), Vec2::Y * 0.42, 1. / rate, false);
        }
        assert_eq!(spin.dizzy, 0.);
    }

    #[test]
    fn release_discards_an_incomplete_circle() {
        let mut spin = Spin::default();
        let rate = 120.;
        for frame in 0..(rate * 2.) as usize {
            spin.advance(
                Some(Vec2::from_angle(frame as f32 * TAU / rate) * 0.58),
                Vec2::Y * 0.42,
                1. / rate,
                false,
            );
        }
        assert!(spin.travel > 0. && spin.travel < DIZZY_TRAVEL);
        spin.advance(None, Vec2::ZERO, 1. / rate, true);
        assert_eq!(spin.travel, 0.);
        assert_eq!(spin.dizzy, 0.);
    }
}
