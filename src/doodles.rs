//! Action lines are posed from current landmarks, in the same space as the
//! doll. Their age advances with the animation clock, independently of the camera.
use crate::{
    brain::{Action, BUMP_HEIGHT, BUMP_REACH, Brain, ease},
    render::{Drawing, TailTip, View},
    rig::{BOOTS, CAP, Rig, SLEEVES, TAILS, VEST, bounds},
};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Love,
    Glints,
    Stars,
    Sweat,
    Surprise,
    Rays,
    Cross,
    Grumble,
    Steam,
    Note,
    Sleep,
    Fall,
    Wiggle,
    WiggleHead,
    TailFlick(usize),
    Trail,
    Launch,
    Dust,
    Stamp,
    Bump,
}
use Mark::*;

// Matches the distance fields in doodles.wgsl.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Glyph {
    Heart,
    Shine,
    Drop,
    Music,
    Alert,
    Anger,
    Cloud,
    Arc,
    Star,
    Snarl,
    Z,
    Dash,
    Sun,
    Orbit,
    Impact,
    Kickup,
}
use Glyph::*;

pub const CAPACITY: usize = 32;
pub type InstanceData = [f32; 10];
#[derive(Clone)]
pub struct Sprite {
    glyph: Glyph,
    params: Vec2,
    pos: Vec2,
    size: f32,
    rotation: f32,
    opacity: f32,
}
impl Sprite {
    pub fn relocate(&mut self, by: Vec2) {
        self.pos += by;
    }
    pub fn instance(&self, view: &View, drawing: &Drawing) -> InstanceData {
        let [w, h] = view.size;
        let clip = Vec2::new(2. / w as f32, -2. / h as f32);
        let c = view.screen(drawing.screen_point(self.pos)) * clip + Vec2::new(-1., 1.);
        let half = clip * view.scale * Vec2::new(self.size, -self.size.abs());
        let angle = self.rotation + drawing.rotation.to_angle();
        let (s, cosa) = angle.sin_cos();
        [
            c.x,
            c.y,
            half.x,
            half.y,
            cosa,
            s,
            self.glyph as u8 as f32,
            self.opacity,
            self.params.x,
            self.params.y,
        ]
    }
}
struct Burst {
    mark: Mark,
    side: f32,
    age: u8,
    frames: u8,
}
#[derive(Default)]
pub struct Art {
    bursts: Vec<Burst>,
    dust_phase: f32,
}
impl Art {
    pub fn change_action(&mut self) {
        self.bursts.clear();
    }
    pub fn advance(&mut self) {
        self.bursts.retain_mut(|b| {
            b.age += 1;
            b.age < b.frames
        });
    }
    pub fn pop(&mut self, mark: Mark, side: f32, frames: u8) {
        // A contact renews the same little accent, even on a fast stride.
        if matches!(mark, Trail | Launch | Dust | Stamp | TailFlick(_)) {
            self.bursts.retain(|b| b.mark != mark);
        }
        if mark == Trail {
            // Advance only on foot contact. Repainting a cel cannot change
            // its silhouette or consume randomness from the behaviour layer.
            self.dust_phase = (self.dust_phase + 2.3999631) % (2. * PI);
        }
        self.bursts.push(Burst {
            mark,
            side,
            age: 0,
            frames,
        });
    }
    pub fn paint(&self, r: &Rig, d: &mut Drawing, b: &Brain) {
        d.sprites.clear();
        let dizzy = b.dizzy();
        let whirl =
            matches!(b.act, Action::Hold | Action::Hang) && b.spin.circling() && b.spin.orbiting();
        if self.bursts.is_empty() && !dizzy && !whirl {
            return;
        }
        let part = |id: usize| &d.points[r.parts[id].vertices.clone()];
        let center = |id| {
            let (lo, hi) = bounds(part(id));
            (lo + hi) * 0.5
        };
        let head = center(CAP);
        let chest = center(VEST);
        let up = (head - chest).try_normalize().unwrap_or(Vec2::Y);
        let right = Vec2::new(up.y, -up.x);
        let soles = BOOTS.map(|id| bounds(part(id)));
        let boots = soles.map(|(min, max)| (min + max) * 0.5);
        let head_top = [CAP, 7, 8]
            .map(|id| bounds(part(id)).1.y)
            .into_iter()
            .fold(head.y, f32::max);
        let (lo, hi) = d.pose_bounds();
        let mut pen = Pen {
            sprites: &mut d.sprites,
            limits: b.limits,
            opacity: 1.,
        };
        if whirl {
            for tip in d.tips {
                pen.tail_lines(&d.points, tip, 0.155, b.spin.direction());
            }
        } else if dizzy {
            let phase = crate::acting::dizzy_phase(b) * 2. - 0.62;
            pen.opacity = ease(b.spin.dizzy, 0., 0.27);
            let vertical = if matches!(
                b.act,
                Action::Hold | Action::Hang | Action::Drop | Action::Land
            ) {
                up
            } else {
                Vec2::Y
            };
            let crown = [CAP, 7, 8]
                .into_iter()
                .flat_map(part)
                .map(|q| vertical.dot(q.truncate() - head))
                .fold(0., f32::max);
            pen.stars(
                head + vertical * (crown + 0.18),
                0.243,
                0.10 + vertical.to_angle() - PI * 0.5,
                phase,
            );
        }
        for event in &self.bursts {
            let t = event.age as f32 / event.frames as f32;
            let s = event.side;
            let k = ease(t, 0., 0.65);
            let scale = 0.78 + 0.30 * ease(t, 0., 0.22) - 0.11 * ease(t, 0.22, 0.48);
            pen.opacity = 1. - ease(t, 0.70, 1.);
            if matches!(event.mark, Trail | Dust | Launch | Stamp) {
                // Locate the outside edge of each shoe after staging. An
                // airborne heel must not leave a second puff on the floor.
                let heel = |side: f32| {
                    let edge = |i: usize| {
                        if side < 0. {
                            soles[i].0.x
                        } else {
                            soles[i].1.x
                        }
                    };
                    let i = usize::from(side * edge(1) > side * edge(0));
                    Vec2::new(edge(i), soles[i].0.y)
                };
                match event.mark {
                    Trail => {
                        let dir = if b.speed.abs() > 0.04 {
                            -b.speed.signum()
                        } else {
                            s
                        };
                        let shoe = heel(dir);
                        // One white puff at toe-off. Billow backwards, lift
                        // and break up before the opposite foot plants.
                        let swell = ease(t, 0., 0.36);
                        let fade = ease(t, 0.48, 1.);
                        let radius = (0.085 + 0.060 * swell) * (1. - 0.32 * fade);
                        let pos = shoe
                            + Vec2::new(
                                dir * (radius * 0.96 + 0.028 + 0.086 * t),
                                radius * 0.39 + 0.014 + 0.056 * t * t,
                            );
                        pen.opacity = 1. - 0.91 * fade;
                        pen.draw_with(
                            Kickup,
                            pos,
                            dir * radius,
                            dir * (0.08 + 0.15 * t + 0.077 * self.dust_phase.cos()),
                            Vec2::new(t, self.dust_phase),
                        );
                    }
                    Dust => {
                        for side in [s, -s] {
                            let radius = if side == s { 0.119 } else { 0.094 };
                            let origin = if b.act == Action::Trip {
                                let edge = d
                                    .points
                                    .iter()
                                    .filter(|p| p.y < lo.y + 0.075)
                                    .map(|p| p.x * side)
                                    .fold(f32::MIN, f32::max);
                                Vec2::new(edge * side, lo.y)
                            } else {
                                heel(side)
                            };
                            let pos = origin
                                + Vec2::new(
                                    side * (radius + 0.035 + 0.08 * k),
                                    0.062 + 0.041 * t * t,
                                );
                            if b.act == Action::Trip
                                && d.points
                                    .iter()
                                    .any(|q| q.truncate().distance_squared(pos) < radius * radius)
                            {
                                continue;
                            }
                            pen.draw(Cloud, pos, side * radius * scale, 0.11 * side);
                            if side == s && t < 0.51 && b.act != Action::Trip {
                                pen.draw(
                                    Sun,
                                    pos + Vec2::new(side * 0.082, 0.131),
                                    0.067 * scale,
                                    Vec2::new(side, 1.35).to_angle(),
                                );
                            }
                        }
                    }
                    Launch => {
                        for i in 0..2 {
                            let side = if boots[i].x > boots[1 - i].x { 1. } else { -1. };
                            let height = soles[i].0.y;
                            let h = ((height - b.floor() - 0.06) * 0.48).min(if side == s {
                                0.130
                            } else {
                                0.083
                            });
                            if h > 0.021 {
                                pen.draw(
                                    Dash,
                                    Vec2::new(boots[i].x + side * 0.043, height - 0.045 - h),
                                    h,
                                    side * 0.16,
                                );
                            }
                        }
                    }
                    Stamp => {
                        let side = if (soles[0].0.y - soles[1].0.y).abs() > 0.005 {
                            let i = usize::from(soles[1].0.y < soles[0].0.y);
                            (boots[i].x - boots[1 - i].x).signum()
                        } else {
                            s
                        };
                        let dir = Vec2::new(side, 0.43).normalize();
                        pen.draw(
                            Sun,
                            heel(side) + Vec2::new(side * (0.096 + 0.032 * k), 0.071),
                            0.076 * scale,
                            dir.to_angle(),
                        );
                    }
                    _ => unreachable!(),
                }
                continue;
            }
            if whirl || dizzy {
                continue;
            }
            let diag = (up * 0.93 + right * s * 0.37).normalize();
            let top = |size: f32| outside(&d.points, head, diag, size + 0.026);
            match event.mark {
                Love => {
                    let pos = top(0.105) + up * t * 0.117;
                    pen.draw(Heart, pos, 0.107 * scale, -s * (0.24 - 0.15 * t));
                    if t > 0.19 && b.act == Action::Delight {
                        pen.draw(
                            Heart,
                            pos - right * s * 0.188 - up * (0.051 - 0.08 * k),
                            0.062 * scale,
                            0.28 * s,
                        );
                    } else if t < 0.57 {
                        pen.draw_with(
                            Sun,
                            pos + right * s * 0.184 + up * 0.041,
                            0.055 * scale,
                            diag.to_angle() - s * 0.88,
                            // Keep the spaces open even on the first small cel.
                            Vec2::new(0.345, 0.24) / scale,
                        );
                    }
                }
                Note => pen.draw(
                    Music,
                    top(0.103) + diag * 0.086 * k,
                    0.101 * scale,
                    -s * 0.21,
                ),
                Sleep => pen.draw(
                    Z,
                    top(0.093) + Vec2::Y * (0.195 * t),
                    0.073 + 0.05 * t,
                    0.22 * s,
                ),
                Glints if b.act == Action::Wave => {
                    let waving = SLEEVES[usize::from(b.side < 0.)];
                    let sleeve = center(waving);
                    let dir = (right * b.side + up * 0.22).normalize();
                    let wrist = outside(part(waving), sleeve, dir, 0.058);
                    let pos = wrist + up * 0.041 + dir * (0.028 * k);
                    pen.draw(Arc, pos, 0.116 * scale, dir.to_angle());
                    if t > 0.09 {
                        pen.draw(
                            Arc,
                            pos + dir * 0.055 - up * 0.014,
                            0.069 * scale,
                            dir.to_angle(),
                        );
                    }
                }
                Glints => {
                    let midpoint = 0.5 * (center(SLEEVES[0]) + center(SLEEVES[1]));
                    let dir =
                        (up + right * ((midpoint - head).dot(right) * 1.7 + s * 0.18)).normalize();
                    let anchor = outside(part(CAP), head, dir, 0.123);
                    pen.draw(Shine, anchor, 0.096 * scale, 0.26 - 0.42 * t);
                    pen.draw(
                        Shine,
                        anchor - right * s * 0.152 + up * 0.037,
                        0.054 * scale,
                        -0.21,
                    );
                }
                Stars => {
                    let mid = Vec2::new(head.x, head_top + 0.16);
                    if t < 0.24 {
                        pen.draw(Impact, mid, 0.143 * scale, -0.22 * s);
                    } else {
                        pen.stars(mid, 0.196, -0.09, (t - 0.24) * PI * 1.9);
                    }
                }
                Bump => {
                    // The contact belongs to the window, not to the doll after
                    // she recoils. Keep the sparkle at the impact root and
                    // point its small companion strokes back toward the scene.
                    let edge = b.limits.x - 0.10;
                    let mut hit = b.rebound.map_or_else(
                        || Vec2::new(b.bump_x + s * BUMP_REACH, b.floor() + BUMP_HEIGHT + 0.07),
                        |hit| hit.point,
                    );
                    hit.x = hit.x.clamp(-edge, edge);
                    let inward = Vec2::new(-s, 0.56).normalize();
                    pen.draw(Impact, hit, 0.086 * scale, inward.to_angle());
                    if t < 0.64 {
                        pen.draw(
                            Dash,
                            hit + inward * (0.126 + 0.032 * k) + up * 0.042,
                            0.048 * scale,
                            inward.to_angle(),
                        );
                        pen.draw(
                            Dash,
                            hit + inward * (0.112 + 0.025 * k) - up * 0.052,
                            0.038 * scale,
                            inward.to_angle() - 0.24 * s,
                        );
                    }
                }
                Sweat => {
                    let dir = (up * 0.58 + right * s).normalize();
                    let mut pos = outside(&d.points, head, dir, 0.091);
                    if pos.distance(head) > 0.81 {
                        continue;
                    }
                    pos += dir * (0.084 * k) - Vec2::Y * 0.085 * t * t;
                    pen.draw(
                        Drop,
                        pos,
                        0.08 * scale,
                        dir.to_angle() + PI * 0.5 - s * t * 0.58,
                    );
                    if b.act == Action::Pant && t > 0.12 {
                        let sigh = -right * s;
                        let at = outside(&d.points, head - up * 0.174, sigh, 0.105);
                        pen.draw(
                            Cloud,
                            at + sigh * 0.104 * k + up * 0.054 * t,
                            -s * (0.087 + 0.028 * k),
                            -s * 0.18,
                        );
                    }
                }
                Surprise => {
                    let pos = top(0.119) + diag * (0.030 * (PI * t).sin());
                    pen.draw(Alert, pos, 0.127 * scale, diag.to_angle() - PI * 0.5);
                    if t < 0.68 {
                        pen.draw(
                            Dash,
                            pos - right * (s * 0.104) + up * 0.003,
                            0.060 * scale,
                            right.to_angle() + s * 0.29,
                        );
                        pen.draw(
                            Dash,
                            pos + right * (s * 0.102) - up * 0.046,
                            0.054 * scale,
                            right.to_angle() - s * 0.85,
                        );
                    }
                }
                Rays if b.dent.is_some_and(|h| TAILS.contains(&h.part)) => {
                    let hit = b.dent.unwrap();
                    let pt = hit.position(r, &d.points).truncate();
                    let i = usize::from(hit.part == TAILS[1]);
                    let tip = d.tips[i];
                    let (pos, dir) = if pt.distance(tip.edge) < 0.24 {
                        (tip.edge + tip.normal * 0.092, tip.normal)
                    } else {
                        let dir = (pt - head).try_normalize().unwrap_or(tip.normal);
                        (outside(part(hit.part), pt, dir, 0.086), dir)
                    };
                    pen.draw(Sun, pos, 0.085 * scale, dir.to_angle());
                }
                Rays => {
                    let hit = b.dent.map(|h| h.position(r, &d.points).truncate());
                    let (origin, dir) = match hit {
                        Some(pt) if b.act == Action::Poke => {
                            let from = if (pt - head).dot(up) < -0.41 {
                                chest
                            } else {
                                head
                            };
                            (pt, (pt - from).try_normalize().unwrap_or(diag))
                        }
                        _ if b.act == Action::Brush => (head, up),
                        _ => (head, diag),
                    };
                    let pos = outside(&d.points, origin, dir, 0.103);
                    pen.draw(Sun, pos, 0.092 * scale, dir.to_angle());
                }
                Cross => pen.draw(
                    Anger,
                    head + up * 0.239 + right * (0.165 * s),
                    0.10 * scale * (1. + 0.077 * (t * PI * 5.).sin()),
                    right.to_angle() - 0.23 * s,
                ),
                Grumble => {
                    pen.draw(
                        Snarl,
                        top(0.145),
                        0.145 * scale,
                        -0.34 * s + 0.115 * (t * 21.).sin(),
                    );
                    if t > 0.16 {
                        let temple = head + up * (0.248 - 0.047 * k) - right * 0.231 * s;
                        for (dx, len) in [(0., 0.072), (0.055, 0.050), (0.110, 0.027)] {
                            pen.draw(
                                Dash,
                                temple + right * (s * dx) + up * (0.064 - len),
                                len,
                                right.to_angle(),
                            );
                        }
                    }
                }
                Steam => pen.draw(
                    Cloud,
                    top(0.104) + diag * (k * 0.088),
                    s * 0.105 * scale,
                    0.55 * s,
                ),
                Wiggle => {
                    let i = usize::from(s < 0.);
                    let toe = boots[i];
                    let dir = (toe - boots[1 - i] - 0.086 * up)
                        .try_normalize()
                        .unwrap_or(right * s);
                    let pos = outside(part(BOOTS[i]), toe, dir, 0.049) + dir * (0.044 * k);
                    pen.draw(Arc, pos, 0.103, dir.to_angle());
                    if event.age > 0 {
                        pen.draw(Arc, pos + dir * 0.048, 0.064, dir.to_angle());
                    }
                }
                TailFlick(i) => {
                    pen.tail_lines(&d.points, d.tips[i], 0.111 * scale, s);
                }
                WiggleHead => {
                    for side in [-1., 1.] {
                        let dir = (right * side + up * 0.13).normalize();
                        let pos = outside(part(CAP), head, dir, 0.099) + dir * 0.026 * k;
                        pen.draw(Arc, pos, 0.11, dir.to_angle());
                    }
                }
                Fall => {
                    for side in [-1., 1.] {
                        let pos =
                            Vec2::new(0.5 * (lo.x + hi.x) + side * 0.194, hi.y + 0.181 + 0.09 * t);
                        pen.draw(Dash, pos, if side == s { 0.133 } else { 0.088 }, 0.);
                    }
                }
                Trail | Launch | Stamp | Dust => {}
            }
        }
    }
}

// Slide a circular pen footprint along the selected ray until it is clear of
// the silhouette. This follows the bent hair and sleeves through a turn.
fn outside(points: &[Vec3], start: Vec2, dir: Vec2, radius: f32) -> Vec2 {
    let mut distance = 0.;
    for p in points {
        let q = p.truncate() - start;
        let offset = dir.perp_dot(q);
        if offset.abs() < radius {
            distance = f32::max(
                distance,
                dir.dot(q) + (radius * radius - offset * offset).sqrt(),
            );
        }
    }
    start + dir * distance
}

struct Pen<'a> {
    sprites: &'a mut Vec<Sprite>,
    limits: Vec2,
    opacity: f32,
}
impl Pen<'_> {
    fn tail_lines(&mut self, points: &[Vec3], tip: TailTip, length: f32, direction: f32) {
        let n = tip.normal;
        if n == Vec2::ZERO {
            return;
        }
        let pos = tip.edge + n * 0.054;
        let tangent = n.perp() * direction;
        // Suppress a line hidden by another part, never relocate it to a foot.
        if points
            .iter()
            .any(|q| q.truncate().distance_squared(pos) < 0.035 * 0.035)
        {
            return;
        }
        self.draw(Arc, pos, length, n.to_angle());
        self.draw(
            Arc,
            pos + n * 0.052 - tangent * 0.037,
            length * 0.61,
            n.to_angle(),
        );
    }
    // The ellipse, tilt and phase are shared by both stars and the two
    // short trailing strokes. Preserve the entire group at the top edge.
    fn stars(&mut self, center: Vec2, width: f32, tilt: f32, phase: f32) {
        let aspect = 0.34;
        let height = width * 0.79;
        if self.sprites.len() + 3 > CAPACITY
            || center.y + height > self.limits.y
            || center.x.abs() + width * 1.39 > self.limits.x
        {
            return;
        }
        self.sprites.push(Sprite {
            glyph: Orbit,
            pos: center,
            size: width,
            rotation: tilt,
            opacity: self.opacity,
            params: Vec2::new(phase, aspect),
        });
        let q = Vec2::from_angle(tilt)
            .rotate(Vec2::from_angle(phase) * Vec2::new(width, width * aspect));
        for (side, size) in [(1., 0.36), (-1., 0.29)] {
            self.draw(
                Star,
                center + q * side,
                width * size,
                tilt + phase * 0.40 + side * 0.37,
            );
        }
    }
    fn draw(&mut self, glyph: Glyph, pos: Vec2, size: f32, rotation: f32) {
        self.draw_with(glyph, pos, size, rotation, Vec2::ZERO);
    }
    fn draw_with(&mut self, glyph: Glyph, pos: Vec2, size: f32, rotation: f32, params: Vec2) {
        if self.sprites.len() >= CAPACITY
            || pos.x.abs() + size.abs() > self.limits.x
            || pos.y + size.abs() > self.limits.y
            || pos.y < -0.005
        {
            return;
        }
        self.sprites.push(Sprite {
            glyph,
            pos,
            size,
            rotation,
            opacity: self.opacity,
            params,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pet::Pet, tests::capture::Camera};
    use anyhow::Result;

    #[test]
    fn bump_has_a_startled_blink_and_stars_without_anger() -> Result<()> {
        let r = Rig::load()?;
        for side in [-1., 1.] {
            let mut p = Pet::new(&r, 42, Vec2::splat(3.));
            p.brain.manual = true;
            p.brain.side = side;
            p.brain.x = side * (p.brain.limits.x - BUMP_REACH - 0.027);
            p.brain.enter(Action::Bump);
            let mut blinks = 0;
            let mut closed = false;
            for frame in 1..=44 {
                p.step(&r);
                let d = &p.drawing;
                let has = |glyph| d.sprites.iter().any(|s| s.glyph == glyph);
                assert!(!has(Anger));
                assert!(matches!(d.face[0], 7. | 6. | 0.));
                match frame {
                    1 => assert!(has(Impact) && d.face[0] == 7.),
                    10 => assert!(has(Cloud) && p.brain.seated),
                    16 => assert!(has(Star) && has(Orbit) && d.face[0] == 6.),
                    44 => assert!(!has(Star) && d.face[0] == 0.),
                    _ => {}
                }
                let shut = d.blink[0] > 0.8;
                if shut && !closed {
                    blinks += 1;
                }
                closed = shut;
            }
            assert_eq!(blinks, 2);
        }
        Ok(())
    }

    #[test]
    fn anger_takes_priority_over_spirals_and_stars() -> Result<()> {
        use crate::brain::Action::*;
        let r = Rig::load()?;
        let mut p = Pet::new(&r, 42, Vec2::splat(3.));
        p.brain.manual = true;
        p.brain.enter(Stand);
        p.brain.spin.dizzy = 2.35;
        p.step(&r);
        assert_eq!(p.drawing.face[0], 8.);
        assert!(p.drawing.sprites.iter().any(|s| s.glyph == Orbit));
        for (act, face) in [(Hold, 3.), (Drop, 3.), (Stamp, 3.), (Sulk, 2.)] {
            p.brain.enter(act);
            p.brain.mood.irritation = 1.;
            p.brain.spin.dizzy = 2.;
            for _ in 0..9 {
                p.step(&r);
                assert_eq!(p.drawing.face[0], face);
                assert!(
                    !p.drawing
                        .sprites
                        .iter()
                        .any(|s| matches!(s.glyph, Orbit | Star))
                );
            }
            if act == Stamp {
                assert!(p.drawing.sprites.iter().any(|s| s.glyph == Anger));
            }
        }
        p.brain.enter(Stamp);
        assert_eq!(p.brain.spin.dizzy, 0.);
        Ok(())
    }

    #[test]
    fn only_the_supine_pose_sleeps() -> Result<()> {
        let r = Rig::load()?;
        let mut p = Pet::new(&r, 42, Vec2::splat(3.));
        p.brain.manual = true;
        for act in [Action::Lie, Action::Flop] {
            p.brain.enter(act);
            let mut snores = false;
            let mut talks = false;
            for _ in 0..crate::timing::FPS * 4 {
                p.step(&r);
                if p.brain.t > 1.3 {
                    assert_eq!(p.drawing.face[0] == 5., act == Action::Lie);
                }
                snores |= p.drawing.sprites.iter().any(|s| s.glyph == Z);
                talks |= p
                    .voice
                    .playing()
                    .is_some_and(|i| crate::voice::TAKES[i].name.starts_with("sleep_"));
            }
            assert_eq!(snores, act == Action::Lie);
            assert_eq!(talks, act == Action::Lie);
        }
        Ok(())
    }

    #[test]
    fn spin_strokes_follow_each_deformed_tip() -> Result<()> {
        let r = Rig::load()?;
        let mut p = Pet::new(&r, 42, Vec2::splat(3.3));
        let center = Vec2::new(0., 1.89);
        p.moved(&r, center + Vec2::X * 0.38, 0.);
        p.brain.enter(Action::Hang);
        for _ in 0..10 {
            p.step(&r);
        }
        let mut seen = [0; 2];
        for i in 1..=120 {
            let t = i as f32 / 60.;
            p.moved(&r, center + Vec2::from_angle(4. * PI * t) * 0.38, t);
            p.advance(&r, 1. / 60., t);
            if i % 3 != 0 || i < 27 {
                continue;
            }
            let d = &p.drawing;
            for (k, tip) in d.tips.iter().enumerate() {
                let Some(line) = d
                    .sprites
                    .iter()
                    .find(|s| s.glyph == Arc && (s.pos - tip.edge).length() < 0.08)
                else {
                    continue;
                };
                let dist = r.parts[TAILS[k]]
                    .vertices
                    .clone()
                    .map(|i| d.points[i].truncate().distance(line.pos))
                    .fold(f32::MAX, f32::min);
                assert!((0.03..0.105).contains(&dist), "{k} {dist}");
                assert!(Vec2::from_angle(line.rotation).dot(tip.normal) > 0.995);
                seen[k] += 1;
            }
        }
        assert!(seen.iter().all(|&n| n >= 21), "{seen:?}");
        Ok(())
    }

    #[test]
    fn impact_breath_and_steam_puffs_have_white_interiors() -> Result<()> {
        use Action::{Fix, Hop, Land, Leap, Pant, Sulk, Trip};
        let r = Rig::load()?;
        let mut cam = Camera::new(&r, 320, 112, 1.)?;
        cam.view.paper = wgpu::Color::TRANSPARENT;
        cam.view.scale = 300.;
        cam.view.origin.y = 1000.;
        for (action, hard) in [
            (Land, false),
            (Land, true),
            (Hop, false),
            (Leap, false),
            (Fix, false),
            (Trip, false),
            (Pant, false),
            (Sulk, false),
        ] {
            let mut p = Pet::new(&r, 42, Vec2::splat(3.));
            p.brain.manual = true;
            p.brain.hard_landing = hard;
            p.brain.enter(action);
            for _ in 0..2 * crate::timing::FPS {
                p.step(&r);
                if p.drawing.sprites.iter().any(|s| s.glyph == Cloud) {
                    break;
                }
            }
            // Isolate the puffs from the doll and other marks.
            p.drawing.sprites.retain(|s| s.glyph == Cloud);
            let centers: &[usize] = if matches!(action, Pant | Sulk) {
                &[160]
            } else {
                &[80, 240]
            };
            assert_eq!(p.drawing.sprites.len(), centers.len(), "{action:?}");
            for (s, &x) in p.drawing.sprites.iter_mut().zip(centers) {
                s.pos = cam.view.world(Vec2::new(x as f32, 56.));
            }
            let rgba = cam.frame(&p.drawing)?;
            for &x in centers {
                let center = 4 * (56 * 320 + x);
                assert_eq!(
                    &rgba[center..center + 4],
                    &[255; 4],
                    "{action:?} hard={hard}"
                );
                assert_eq!(rgba[4 * (16 * 320 + x) + 3], 0);
            }
        }
        Ok(())
    }

    #[test]
    fn one_dust_puff_tracks_the_trailing_heel_through_a_turn() -> Result<()> {
        let r = Rig::load()?;
        let view = View::new(1024, 704, 1.);
        let mut p = Pet::new(&r, 42, view.limits());
        p.brain.manual = true;
        p.brain.enter(Action::Run);
        let mut art = Art::default();
        art.pop(Trail, 1., 6);
        art.pop(Trail, -1., 6);
        for dir in [-1., -1., 1., 1.] {
            p.brain.x += dir * 0.36;
            p.brain.speed = dir;
            p.brain.view_angle = Some(dir * 1.28);
            p.step(&r);
            let d = &mut p.drawing;
            art.paint(&r, d, &p.brain);
            let mut clouds = d.sprites.iter().filter(|s| s.glyph == Kickup);
            let cloud = clouds.next().unwrap();
            assert!(clouds.next().is_none());
            let heel = BOOTS
                .into_iter()
                .map(|i| {
                    let (lo, hi) = bounds(&d.points[r.parts[i].vertices.clone()]);
                    Vec2::new(if dir > 0. { lo.x } else { hi.x }, lo.y)
                })
                .min_by(|a, b| (dir * a.x).total_cmp(&(dir * b.x)))
                .unwrap();
            let delta = cloud.pos - heel;
            assert!((0.08..0.235).contains(&(-delta.x * dir)) && (0.04..0.106).contains(&delta.y));
            // Even a drag between simulation steps shares the doll's transform.
            d.turn(0.63, heel);
            d.shift = Vec2::new(0.18, 0.26);
            let data = d
                .sprites
                .iter()
                .find(|s| s.glyph == Kickup)
                .unwrap()
                .instance(&view, d);
            let pixel = (Vec2::new(data[0], -data[1]) + Vec2::ONE) * Vec2::new(512., 352.);
            let relative = view.world(pixel) - d.screen_point(heel);
            assert!(relative.distance(d.rotation.rotate(delta)) < 1e-5);
            art.advance();
        }
        Ok(())
    }

    #[test]
    fn each_footfall_has_one_consistent_puff_shape() -> Result<()> {
        let r = Rig::load()?;
        let mut p = Pet::new(&r, 724, View::new(1024, 704, 1.).limits());
        let mut art = Art::default();
        let mut phases = Vec::new();
        for _ in 0..10 {
            art.pop(Trail, -1., 5);
            art.paint(&r, &mut p.drawing, &p.brain);
            let phase = p.drawing.sprites[0].params.y;
            assert!(!phases.contains(&phase));
            phases.push(phase);
            for _ in 0..4 {
                art.advance();
                art.paint(&r, &mut p.drawing, &p.brain);
                assert_eq!(p.drawing.sprites[0].params.y, phase);
            }
        }
        Ok(())
    }
    #[test]
    fn each_star_sits_on_its_own_rotating_stroke() {
        let mut sprites = Vec::new();
        for i in 0..48 {
            let phase = i as f32 * PI / 24.;
            sprites.clear();
            let mut pen = Pen {
                sprites: &mut sprites,
                limits: Vec2::splat(3.),
                opacity: 1.,
            };
            pen.stars(Vec2::Y, 0.21, phase * 0.5, phase);
            assert_eq!(sprites.len(), 3);
            let path = &sprites[0];
            assert!(path.glyph == Orbit);
            for (star, side) in sprites[1..].iter().zip([1., -1.]) {
                assert!(star.glyph == Star);
                let xy = Vec2::from_angle(-path.rotation).rotate(star.pos - path.pos) / path.size;
                let unit = xy / Vec2::new(1., path.params.y);
                assert!(unit.distance(Vec2::from_angle(path.params.x) * side) < 1e-5);
            }
        }
    }

    #[test]
    fn pen_width_in_pixels_survives_scaling_and_rotation() -> Result<()> {
        let r = Rig::load()?;
        let mut cam = Camera::new(&r, 288, 176, 1.)?;
        let mut p = Pet::new(&r, 42, cam.view.limits());
        // Keep the actor out of this crop so the only dark pixels are marks.
        cam.view.origin.y = 790.;
        for scale in [142., 264., 415.] {
            cam.view.scale = scale;
            p.drawing.sprites.clear();
            for (x, size, rotation) in [
                (52.5, 0.048, 0.),
                (140.5, 0.174, 0.),
                (228.5, 0.095, PI / 2.),
            ] {
                let pos = cam.view.world(Vec2::new(x, 80.5));
                p.drawing.sprites.push(Sprite {
                    glyph: Dash,
                    params: Vec2::ZERO,
                    pos,
                    size,
                    rotation,
                    opacity: 1.,
                });
            }
            let pixels = cam.frame(&p.drawing)?;
            let thickness = |x: i32, dx, dy| {
                (-10..=10)
                    .map(|i| {
                        let idx = 4 * ((80 + i * dy) * 288 + x + i * dx) as usize;
                        (255. - pixels[idx] as f32) / 192.
                    })
                    .sum::<f32>()
            };
            let short = thickness(52, 1, 0);
            for width in [thickness(140, 1, 0), thickness(228, 0, 1)] {
                assert!((short - width).abs() < 0.08, "{short} {width}");
            }
            assert!((short - 0.0216 * scale).abs() < 0.5, "{short} at {scale}");
        }
        Ok(())
    }
}
