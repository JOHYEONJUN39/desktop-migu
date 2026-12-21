//! Voice direction on the same animation clock as the pose, independent of the
//! brain's random choices. A changed action discards its old unplayed beats.
use crate::brain::{Action, Action::*, Brain};
use id::*;

use crate::timing::FPS;
pub use crate::timing::SAMPLE_RATE as RATE;

fn beat_at(seconds: f32) -> u32 {
    (seconds * FPS as f32).round() as u32
}
pub struct Take {
    #[cfg(test)]
    pub name: &'static str,
    #[cfg(test)]
    pub text: &'static str,
    pub start: usize,
    pub len: usize,
    mouth: &'static [u8],
}
include!(concat!(env!("OUT_DIR"), "/takes.rs"));

const SWING: &[usize] = &[SWING_01, SWING_02, SWING_03];
const SHAKE: &[usize] = &[SHAKE_01, SHAKE_02, SHAKE_03];
const SLIP: &[usize] = &[SLIP_01];
const SPIN: &[usize] = &[SPIN_01, SPIN_02];
const DIZZY: &[usize] = &[DIZZY_01, DIZZY_02, DIZZY_03];
const WOBBLE: &[usize] = &[WOBBLE_01, WOBBLE_02];
const RECOVER: &[usize] = &[RECOVER_01, RECOVER_02];

// The sequence number lets the audio device distinguish two requests for
// the same take. A zero low word means silence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cue(pub u64);
impl Cue {
    pub fn take(self) -> Option<usize> {
        ((self.0 & 0xffff) as usize).checked_sub(1)
    }
    fn replace(&mut self, take: Option<usize>) {
        self.0 = (self.0 & !0xffff).wrapping_add(1 << 16) | take.map_or(0, |i| i as u64 + 1);
    }
}

#[derive(Default, PartialEq, Eq)]
enum Turn {
    #[default]
    Quiet,
    Spinning,
    Dizzy,
    Settling,
}

#[derive(Default)]
struct Motion {
    turn: Turn,
    next_dizzy: u64,
    shakes: u64,
    next_shake: u64,
    swing: Option<(f32, u64)>,
    next_swing: u64,
}

pub struct Voice {
    pub cue: Cue,
    pub chatter: bool,
    pub requested_hop: bool,
    serial: u64,
    act: Action,
    from: Action,
    beat: u32,
    age: usize,
    frame: u64,
    next_idle: u64,
    last_cursor: u64,
    had_cursor: bool,
    greeted: bool,
    ambient: bool,
    lifted: bool,
    turned_back: bool,
    motion: Motion,
    recent: [usize; 5],
    rng: u64,
}

impl Voice {
    pub fn new(seed: u64) -> Self {
        Self {
            cue: Cue::default(),
            chatter: true,
            requested_hop: false,
            serial: u64::MAX,
            act: Rest,
            from: Rest,
            beat: 0,
            age: 0,
            frame: 0,
            next_idle: 0,
            last_cursor: 0,
            had_cursor: false,
            greeted: false,
            ambient: false,
            lifted: false,
            turned_back: false,
            motion: Motion::default(),
            recent: [usize::MAX; 5],
            rng: (seed ^ 0xb535_1779).max(1),
        }
    }
    fn draw(&mut self, n: usize) -> usize {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng as usize) % n
    }
    pub fn playing(&self) -> Option<usize> {
        self.cue
            .take()
            .filter(|&i| self.age * crate::timing::AUDIO_FRAME < TAKES[i].len)
    }
    pub fn mouth(&self) -> f32 {
        let Some(i) = self.playing() else {
            return 0.;
        };
        let levels = TAKES[i].mouth;
        (0.7 * levels[self.age] as f32 + 0.3 * levels[self.age.saturating_sub(1)] as f32) / 255.
    }
    pub fn set_take(&mut self, take: Option<usize>) {
        self.cue.replace(take);
        self.age = 0;
    }
    fn speak(&mut self, pool: &[usize]) {
        let start = self.draw(pool.len());
        let mut selected = pool[start];
        // Prefer a fresh read. For a small pool, fall back to the least recent.
        let rank = |i| {
            self.recent
                .iter()
                .position(|&k| k == i)
                .unwrap_or(usize::MAX)
        };
        for j in 1..pool.len() {
            let candidate = pool[(start + j) % pool.len()];
            if rank(candidate) > rank(selected) {
                selected = candidate;
            }
        }
        self.recent.rotate_right(1);
        self.recent[0] = selected;
        self.set_take(Some(selected));
        self.next_idle = self.frame + FPS as u64 * (10 + self.draw(10) as u64);
    }
    fn if_free(&mut self, pool: &[usize]) {
        if self.playing().is_none() {
            self.speak(pool);
        }
    }
    // A grip may last minutes. Listen to actual movement, even if the
    // character entered Hold/Hang long ago. A turn can outlast the grip.
    fn motion_cue(&mut self, b: &Brain, shaken: bool) -> bool {
        let carried = matches!(b.act, Hold | Hang);
        let turning = carried && b.spin.circling() && b.spin.angular_velocity().abs() > 4.;
        if shaken && (b.act == Hold || (b.act == Drop && self.from == Hang)) {
            self.motion.swing = None;
            if b.act == Drop {
                self.speak(SLIP);
            } else if self.frame >= self.motion.next_shake {
                self.speak(SHAKE);
                self.motion.next_shake = self.frame + 2 * FPS as u64;
            }
            return true;
        }
        if b.dizzy() {
            self.motion.swing = None;
            let start = match self.motion.turn {
                Turn::Quiet => true,
                Turn::Spinning => self.playing().is_none(),
                Turn::Dizzy | Turn::Settling => turning && self.frame >= self.motion.next_dizzy,
            };
            if start {
                self.speak(DIZZY);
                self.motion.turn = Turn::Dizzy;
                self.motion.next_dizzy = self.frame + 4 * FPS as u64;
            } else if self.motion.turn == Turn::Dizzy
                && !turning
                && (1.0..1.94).contains(&b.spin.dizzy)
                && self.playing().is_none()
            {
                self.speak(WOBBLE);
                self.motion.turn = Turn::Settling;
            }
            return true;
        }
        if matches!(self.motion.turn, Turn::Dizzy | Turn::Settling) {
            self.motion.turn = Turn::Quiet;
            if b.spin.dizzy == 0.
                && !b.dizzy_drop
                && self.playing().is_none()
                && matches!(b.act, Hold | Hang | Stand | Rest | Watch | Land)
            {
                self.speak(RECOVER);
                return true;
            }
        }
        // A sharp bend in a drag can produce a brief spike in angular
        // velocity. Wait for the actual doll to rotate before reacting.
        if turning && b.spin.angle.abs() > 1.0 {
            self.motion.swing = None;
            if self.motion.turn == Turn::Quiet && self.beat >= beat_at(0.2) {
                self.speak(SPIN);
                self.motion.turn = Turn::Spinning;
            }
            return true;
        }
        if !carried || !b.spin.circling() {
            self.motion.turn = Turn::Quiet;
        }
        // Require a pair of opposite arcs. An isolated drag or the residual
        // sway of a still cursor shouldn't prompt a delighted squeak.
        let speed = b.spin.velocity.length();
        if !carried
            || b.spin.circling()
            || speed > crate::gesture::SHAKE_SPEED
            || b.mood.irritation >= 0.45
        {
            self.motion.swing = None;
        } else if b.sway.abs() > 0.14 && speed > 0.12 {
            let side = b.sway.signum();
            if self.motion.swing.is_none_or(|(old, _)| old != side) {
                let last = self.motion.swing.replace((side, self.frame));
                if let Some((_, frame)) = last
                    && (u64::from(beat_at(0.3))..=u64::from(beat_at(1.35)))
                        .contains(&(self.frame - frame))
                    && self.frame >= self.motion.next_swing
                    && self.playing().is_none()
                {
                    self.speak(SWING);
                    self.motion.next_swing = self.frame + 4 * FPS as u64;
                    return true;
                }
            }
        }
        false
    }
    pub fn tick(&mut self, b: &Brain) {
        self.frame += 1;
        self.age += 1;
        if self.cue.take().is_some() && self.playing().is_none() {
            self.set_take(None);
        }
        let new_action = self.serial != b.serial;
        if new_action {
            self.serial = b.serial;
            self.from = self.act;
            self.act = b.act;
            self.beat = 0;
            self.lifted = false;
            self.turned_back = false;
            self.motion.swing = None;
            if b.manual || (self.from == Lie && b.act != Lie) {
                self.set_take(None);
            }
            self.ambient = b.manual || (self.chatter && self.frame >= self.next_idle);
            if b.act != Hop {
                self.requested_hop = false;
            }
        } else {
            self.beat += 1;
        }
        let n = self.beat;
        let cursor = b.pointer.is_some();
        let returned =
            cursor && !self.had_cursor && self.frame - self.last_cursor > FPS as u64 * 45;
        let lost = !cursor && self.had_cursor;
        self.had_cursor = cursor;
        if cursor {
            self.last_cursor = self.frame;
        }
        let shaken = self.motion.shakes != b.shakes;
        self.motion.shakes = b.shakes;
        if self.motion_cue(b, shaken) {
            return;
        }

        // First contact, returning from a long absence, and a drowsy greeting.
        if returned && matches!(b.act, Rest | Stand | Watch) && !b.manual {
            self.if_free(&[WELCOME_02]);
            return;
        }
        if n == 0 && self.from == Lie && !b.act.lying() && self.chatter && !b.manual && b.act.calm()
        {
            self.if_free(if b.act == Wave {
                &[WAVE_04]
            } else {
                &[WAKE_01, WAKE_02]
            });
            return;
        }
        let idle = self.ambient && (b.manual || self.chatter);
        let high = b
            .pointer
            .is_some_and(|p| p.y >= b.limits.y - 0.78 || p.y - b.floor() > 1.99);
        // A relieved sigh after fixing the hair may last into the first stomp.
        let stamp_at = if self.from == Fix && self.recent[0] == FIX_04 {
            beat_at(0.21)
        } else {
            0
        };
        match b.act {
            Rest if self.frame == beat_at(0.33) as u64 && !b.manual && self.chatter => {
                self.if_free(&[WELCOME_03])
            }
            Rest if self.from == Sulk && n == 0 && !b.manual => self.if_free(&[DELIGHT_02]),
            Rest if idle
                && n == beat_at(1.17)
                && (b.manual || self.frame > beat_at(2.08) as u64) =>
            {
                self.if_free(&[REST_01, REST_02, REST_03, CHIRP_05, CHIRP_10])
            }
            Stand if idle && n == beat_at(0.75) => self.if_free(&[
                CHIRP_01, CHIRP_02, CHIRP_03, CHIRP_04, CHIRP_07, CHIRP_09, CHIRP_11,
            ]),
            Watch if lost && n > beat_at(0.33) && idle => self.if_free(&[WATCH_04]),
            Watch if idle && n == beat_at(0.42) => {
                self.if_free(if b.cursor_velocity.length() > 0.9 {
                    &[WATCH_03]
                } else if b.look.x < 0. {
                    &[WATCH_01, WATCH_05]
                } else {
                    &[WATCH_02, WATCH_03]
                })
            }
            Rise if n == beat_at(0.04) && b.chase_active => self.if_free(&[RISE_02]),
            Rise if idle
                && n == beat_at(0.12)
                && (b.manual || self.frame > beat_at(2.5) as u64) =>
            {
                self.if_free(&[RISE_01, CHIRP_08])
            }
            Sit if idle && n == beat_at(0.88) => self.if_free(&[SIT_01]),
            Wave if n == beat_at(0.33) && !self.greeted && self.chatter => {
                self.greeted = true;
                self.if_free(&[WELCOME_01]);
            }
            Wave if n == beat_at(0.33) && (idle || (cursor && self.chatter)) => {
                self.if_free(if b.mood.joy > 0.7 {
                    // The excited double "master" call is still possible,
                    // though the ordinary wave and laugh get more space.
                    &[WAVE_03, LAUGH_02, WAVE_01]
                } else if !cursor {
                    &[WAVE_01, WAVE_02, WAVE_05]
                } else {
                    &[WAVE_01, WAVE_02, CHIRP_06, WAVE_05]
                })
            }
            Walk if idle && n == beat_at(0.17) => self.if_free(&[WALK_01, WALK_02, WALK_03]),
            Skip if idle && n == beat_at(0.12) => {
                self.if_free(&[SKIP_01, SKIP_02, SKIP_03, LAUGH_05])
            }
            Run if idle && n == beat_at(0.08) => self.if_free(&[RUN_01]),
            Run if idle && n == beat_at(0.62) => self.if_free(&[BREATH_01, BREATH_05]),
            Run if idle && n == beat_at(0.92) && self.recent[0] == BREATH_01 => {
                self.if_free(&[BREATH_02])
            }
            Hop if n == beat_at(0.17) && (idle || self.requested_hop) => {
                self.speak(&[HOP_01, HOP_02])
            }
            Hop if n == beat_at(0.92) && idle => self.if_free(&[LAND_01, LAUGH_01]),
            Lie if idle && n == beat_at(0.21) => self.if_free(&[LIE_01, SLEEP_01, SLEEP_02]),
            Flop if idle && n == beat_at(0.21) => self.if_free(&[FLOP_01]),
            Lie if idle && n == beat_at(2.12) => self.if_free(&[SLEEP_03, SLEEP_05, SLEEP_06]),
            Lie if idle && n == beat_at(3.46) && self.recent[0] == SLEEP_03 => {
                self.if_free(&[SLEEP_04])
            }

            Notice if n == 0 => {
                let far = b.pointer.is_some_and(|p| (p.x - b.x).abs() > 1.9);
                self.speak(if far {
                    &[NOTICE_03, NOTICE_06, NOTICE_05]
                } else if b.seated {
                    &[NOTICE_03, NOTICE_04, NOTICE_05]
                } else {
                    &[NOTICE_01, NOTICE_02, NOTICE_05]
                });
            }
            Chase if n == beat_at(0.17) && (b.manual || self.from == Rise) => {
                self.if_free(&[CHASE_01, CHASE_02])
            }
            Chase
                if n > beat_at(0.29)
                    && !self.turned_back
                    && b.pointer.is_some_and(|p| b.speed * (p.x - b.x) < -0.4) =>
            {
                self.turned_back = true;
                self.if_free(&[CHASE_03]);
            }
            Chase if n % beat_at(1.29) == beat_at(0.54) => self.if_free(if b.mood.fatigue > 0.6 {
                &[BREATH_06]
            } else {
                &[BREATH_03, BREATH_05]
            }),
            Chase if n % beat_at(1.29) == beat_at(0.83) && self.recent[0] == BREATH_03 => {
                self.if_free(&[BREATH_04])
            }
            Trip if n == 0 && self.recent[0] != TRIP_01 && self.draw(2) == 0 => {
                self.speak(&[TRIP_01])
            }
            Trip if n == beat_at(0.38) => self.if_free(&[TRIP_02]),
            Trip if n == beat_at(0.71) => self.if_free(&[TRIP_03, TRIP_04]),
            Trip if n == beat_at(1.25) => self.if_free(&[TRIP_05]),
            Bump if n == 0 => self.speak(&[TRIP_02]),
            Bump if n == beat_at(1.18) && (b.manual || self.chatter) => self.if_free(&[TRIP_04]),
            Tiptoe if n == 0 => self.if_free(if high {
                &[TIPTOE_02]
            } else {
                &[TIPTOE_01, TIPTOE_02]
            }),
            Leap if n == 0 && (high || b.manual) => self.speak(if b.efforts > 1 {
                &[LEAP_02]
            } else {
                &[LEAP_01, LEAP_03]
            }),
            Leap if n == beat_at(0.71) && b.efforts == 1 => self.if_free(&[LEAP_04]),
            Hang if n == 0 => self.speak(&[HANG_01, HANG_02]),
            Hang if n == beat_at(0.50) => self.if_free(&[HANG_03, HANG_04, LAUGH_03]),
            Hang if n == beat_at(2.29)
                && b.sway.abs() > 0.22
                && self.frame >= self.motion.next_swing =>
            {
                self.if_free(&[HANG_05])
            }
            Pant if n == 0 => self.speak(&[PANT_01, PANT_02, PANT_04]),
            Pant if n == beat_at(1.08) => self.if_free(&[PANT_03, PANT_04]),
            Pant if n == beat_at(2.38) => self.if_free(&[PANT_05]),
            Pant if n == beat_at(3.08) => self.if_free(&[PANT_06]),
            Hold if n == 0 => self.speak(&[HOLD_01]),
            Hold if n == beat_at(0.75) => self.if_free(
                if b.sway.abs() > 0.13 && b.spin.velocity.length() > crate::gesture::SHAKE_SPEED {
                    &[HOLD_04]
                } else if b.sway.abs() > 0.13 {
                    &[HOLD_03]
                } else {
                    &[HOLD_02]
                },
            ),
            Hold if n == beat_at(2.67) && self.frame >= self.motion.next_swing => {
                self.if_free(&[HOLD_05])
            }
            Drop if n == 0 => self.speak(if self.from == Hang && b.hard_landing {
                &[HANG_06]
            } else if b.y > 1.25 {
                &[DROP_02]
            } else {
                &[DROP_01]
            }),
            Land if n == 0 && self.from == Press => self.speak(&[SIT_01]),
            // A low release can go straight from the grip to the floor
            // between drawings, without a separate Drop voice beat.
            Land if n == 0 => self.speak(&[LAND_02]),
            Land if n == beat_at(0.33) && b.hard_landing => self.if_free(&[LAND_03]),

            Poke if n == 0 => self.speak(if b.mood.irritation > 0.33 {
                &[POKE_03]
            } else {
                &[POKE_01, POKE_02]
            }),
            Press if n == 0 => self.speak(&[PRESS_01]),
            Press if n == beat_at(0.50) && (b.manual || b.pressure > 0.45) => {
                self.if_free(&[PRESS_02])
            }
            Brush if n == 0 => self.speak(&[BRUSH_01]),
            Brush
                if n >= beat_at(0.62)
                    && !self.lifted
                    && (b.manual || b.fringe.abs() > 0.72)
                    && self.playing().is_none() =>
            {
                self.lifted = true;
                self.speak(&[BRUSH_02]);
            }
            Fix if n == beat_at(0.12) => self.if_free(&[FIX_01, FIX_02]),
            Fix if n == beat_at(0.75) && self.recent[0] != FIX_02 => self.if_free(&[FIX_03]),
            Fix if n == beat_at(1.17) && self.recent[0] != FIX_03 => self.if_free(&[FIX_04]),
            Stamp if n == stamp_at => self.speak(match self.from {
                Fix => &[STAMP_02, STAMP_03],
                Poke => &[STAMP_01, STAMP_04],
                _ => &[STAMP_02, STAMP_04, STAMP_05],
            }),
            Sulk if n == beat_at(0.17) => self.if_free(&[SULK_01, SULK_02, SULK_04, CHIRP_12]),
            Sulk if n == beat_at(1.71) && b.fringe_recovery() == 0. => self.if_free(&[SULK_03]),
            // The first blink, a sniffle while the tears pool, then a quiet
            // reply that ends as the eyes open again.
            Cry if n == beat_at(0.45) => self.speak(&[CRY_01]),
            Cry if n == beat_at(1.30) => self.if_free(&[CRY_02]),
            Cry if n == beat_at(1.95) => self.if_free(&[CRY_03]),
            Pat if n == beat_at(0.04) && matches!(self.from, Stamp | Sulk | Cry) => {
                self.speak(&[DELIGHT_02])
            }
            Pat if n == beat_at(0.04) => self.speak(&[PAT_01, PAT_02, PAT_03, PAT_04]),
            Pat if n == beat_at(1.46) => self.if_free(&[LAUGH_04, PAT_04]),
            Delight if n == 0 && self.from == Press => self.speak(&[PRESS_03, PRESS_04]),
            Delight if n == beat_at(0.25) && self.from == Pat && self.recent[0] == DELIGHT_02 => {
                self.if_free(&[DELIGHT_03, LAUGH_02])
            }
            Delight if n == beat_at(0.25) && self.from == Pat => {
                self.if_free(&[PAT_05, PAT_06, DELIGHT_01, LAUGH_06])
            }
            Delight if n == beat_at(0.08) && !matches!(self.from, Press | Pat) => {
                self.if_free(&[DELIGHT_01, LAUGH_05])
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    #[test]
    fn every_action_has_a_voice() {
        for action in Action::ALL {
            let mut voice = Voice::new(11);
            let mut b = Brain::new(91, Vec2::splat(3.));
            b.manual = true;
            b.enter(action);
            let mut spoken = false;
            for _ in 0..50 {
                b.tick();
                voice.tick(&b);
                spoken |= voice.mouth() > 0.08;
            }
            assert!(spoken, "{action:?}");
        }
    }

    #[test]
    fn the_first_greeting_calls_out_but_later_waves_vary() {
        for (joy, call, expected) in [(0.5, WAVE_02, 3), (0.9, WAVE_03, 4)] {
            let mut voice = Voice::new(52);
            let mut b = Brain::new(9, Vec2::splat(3.));
            b.mood.joy = joy;
            b.pointer = Some(Vec2::Y);
            let mut calls = 0;
            for wave in 0..=12 {
                b.enter(Wave);
                for _ in 0..=beat_at(0.33) {
                    voice.tick(&b);
                }
                let line = voice.playing().unwrap();
                if wave == 0 {
                    assert_eq!(line, WELCOME_01);
                } else {
                    calls += usize::from(line == call);
                }
                for _ in 0..5 * FPS {
                    voice.tick(&b);
                }
            }
            assert_eq!(calls, expected);
        }
    }

    #[test]
    fn interaction_cues_are_single_shots_and_do_not_leak() {
        let mut voice = Voice::new(37);
        let mut b = Brain::new(123, Vec2::splat(3.));
        let mut starts = Vec::new();
        let mut action = |a, frames| {
            b.enter(a);
            if a == Brush {
                b.fringe = 1.;
            }
            for _ in 0..frames {
                let old = voice.cue;
                voice.tick(&b);
                if voice.cue != old
                    && let Some(i) = voice.playing()
                {
                    starts.push(i);
                }
            }
        };
        action(Brush, beat_at(5.));
        action(Fix, beat_at(0.2));
        action(Stamp, beat_at(0.92));
        action(Sulk, beat_at(0.92));
        action(Pat, beat_at(1.33));
        assert_eq!(&starts[..2], &[BRUSH_01, BRUSH_02]);
        assert_eq!(starts.len(), 6);
        assert!(matches!(starts[2], FIX_01 | FIX_02));
        assert!(matches!(starts[3], STAMP_02 | STAMP_03));
        assert_eq!(starts[5], DELIGHT_02);
    }
    #[test]
    fn chatter_can_be_quiet_without_silencing_touch() {
        let mut voice = Voice::new(82);
        let mut b = Brain::new(14, Vec2::splat(3.));
        voice.chatter = false;
        for a in [Rest, Stand, Walk, Run, Hop, Lie, Watch] {
            b.enter(a);
            for _ in 0..90 {
                voice.tick(&b);
                assert!(voice.playing().is_none());
            }
        }
        b.enter(Poke);
        voice.tick(&b);
        let first = voice.playing().unwrap();
        b.enter(Poke);
        voice.tick(&b);
        assert_ne!(first, voice.playing().unwrap());
    }

    #[test]
    fn landing_voice_matches_the_way_the_doll_reaches_the_floor() {
        for (from, hard, call) in [
            (Press, false, SIT_01),
            (Hold, false, LAND_02),
            (Drop, false, LAND_02),
            (Drop, true, LAND_02),
        ] {
            let mut voice = Voice::new(18);
            let mut b = Brain::new(18, Vec2::splat(3.));
            b.enter(from);
            voice.tick(&b);
            b.hard_landing = hard;
            b.enter(Land);
            voice.tick(&b);
            assert_eq!(voice.playing(), Some(call));
            for _ in 0..beat_at(0.33) {
                voice.tick(&b);
            }
            assert_eq!(voice.playing() == Some(LAND_03), hard);
        }
    }

    #[test]
    fn crying_finishes_before_recovery_and_stops_when_soothed() {
        for soothe in [false, true] {
            let mut voice = Voice::new(32);
            let mut b = Brain::new(32, Vec2::splat(3.));
            b.enter(Cry);
            let mut calls = vec![];
            for n in 0..beat_at(crate::brain::CRY_TIME) {
                if soothe && n == beat_at(0.85) {
                    b.respond(crate::brain::Intent::Pat);
                }
                let previous = voice.cue;
                voice.tick(&b);
                if voice.cue != previous
                    && let Some(id) = voice.playing()
                {
                    calls.push(id);
                }
                b.tick();
            }
            if soothe {
                assert!(calls.starts_with(&[CRY_01, DELIGHT_02]));
                assert!(!calls.contains(&CRY_02) && !calls.contains(&CRY_03));
            } else {
                assert_eq!(calls, [CRY_01, CRY_02, CRY_03]);
                assert!(voice.playing().is_none());
            }
        }
    }

    #[test]
    fn shaking_after_a_long_grip_and_slipping_use_distinct_calls() {
        use crate::brain::Intent;
        for act in [Hold, Hang] {
            let mut v = Voice::new(36);
            let mut b = Brain::new(44, Vec2::splat(3.));
            b.enter(act);
            b.y = 1.4;
            for _ in 0..4 * FPS {
                v.tick(&b);
            }
            assert_eq!(v.playing(), None);
            b.respond(Intent::Shake(1.));
            v.tick(&b);
            let first = v.playing().unwrap();
            if act == Hang {
                assert_eq!(b.act, Drop);
                assert!(SLIP.contains(&first));
            } else {
                assert!(SHAKE.contains(&first));
                let cue = v.cue;
                b.respond(Intent::Shake(1.));
                v.tick(&b);
                assert_eq!(v.cue, cue);
                for _ in 0..2 * FPS {
                    v.tick(&b);
                }
                assert_eq!(v.playing(), None);
                b.respond(Intent::Shake(1.));
                v.tick(&b);
                let second = v.playing().unwrap();
                assert!(SHAKE.contains(&second));
                assert_ne!(first, second);
            }
        }
    }

    #[test]
    fn spin_voice_runs_once_per_phase_even_across_a_landing() {
        for act in [Hold, Hang] {
            let mut v = Voice::new(133);
            v.chatter = false;
            let mut b = Brain::new(44, Vec2::splat(3.));
            b.enter(act);
            for _ in 0..4 * FPS {
                v.tick(&b);
            }
            let mut starts = vec![];
            for i in 0..5 * FPS {
                let pos = (i < 2 * FPS).then(|| {
                    Vec2::from_angle(i as f32 * crate::brain::DT * std::f32::consts::TAU * 2.)
                        * 0.38
                });
                if i == 2 * FPS {
                    b.enter(Land);
                }
                if i == 3 * FPS {
                    b.enter(Stand);
                }
                b.spin.advance(pos, Vec2::Y * 0.29, crate::brain::DT, false);
                let old = v.cue;
                v.tick(&b);
                if old != v.cue
                    && let Some(id) = v.playing()
                {
                    starts.push(id);
                }
            }
            assert_eq!(starts.len(), 4, "{starts:?}");
            assert!(SPIN.contains(&starts[0]));
            assert!(DIZZY.contains(&starts[1]));
            assert!(WOBBLE.contains(&starts[2]));
            assert!(RECOVER.contains(&starts[3]));
        }
    }
}
