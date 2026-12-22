//! Global pointer motion from evdev for compositors that do not report the
//! cursor position over IPC (niri). Reads mice, pointing sticks and
//! touchpads; keyboard event data is never read.
use glam::Vec2;
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read},
    os::fd::AsRawFd,
    os::unix::fs::{FileTypeExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[cfg(test)]
const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_REL: u16 = 0x02;
const EV_ABS: u16 = 0x03;
const REL_X: u16 = 0x00;
const REL_Y: u16 = 0x01;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_MT_SLOT: u16 = 0x2f;
const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;
const ABS_MT_TRACKING_ID: u16 = 0x39;
const BTN_TOOL_FINGER: u16 = 0x145;
const BTN_TOUCH: u16 = 0x14a;
#[cfg(test)]
const SYN_REPORT: u16 = 0x00;
const INPUT_PROP_POINTER: u32 = 0;
const INPUT_PROP_DIRECT: u32 = 1;
const EVENT_SIZE: usize = std::mem::size_of::<libc::timeval>() + 8;
const INPUT_DIR: &str = "/dev/input";
const RULE_PATH: &str = "/etc/udev/rules.d/70-migu-mouse.rules";
const RESCAN: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Relative,
    Touchpad,
}

struct Slot {
    active: bool,
    x: Option<f32>,
    y: Option<f32>,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            active: false,
            x: None,
            y: None,
        }
    }
}

#[derive(Default)]
struct Touchpad {
    slot: u16,
    slots: BTreeMap<u16, Slot>,
    single_x: Option<f32>,
    single_y: Option<f32>,
    single_active: bool,
    last_primary: Option<(u32, f32, f32)>,
}

impl Touchpad {
    fn process(&mut self, kind: u16, code: u16, value: i32) {
        match kind {
            EV_ABS => match code {
                ABS_MT_SLOT => self.slot = value.max(0) as u16,
                ABS_MT_TRACKING_ID => {
                    self.last_primary = None;
                    if value < 0 {
                        self.slots.remove(&self.slot);
                    } else {
                        self.slots.insert(self.slot, Slot::default());
                    }
                }
                ABS_MT_POSITION_X => {
                    let slot = self.slots.entry(self.slot).or_default();
                    slot.active = true;
                    slot.x = Some(value as f32);
                }
                ABS_MT_POSITION_Y => {
                    let slot = self.slots.entry(self.slot).or_default();
                    slot.active = true;
                    slot.y = Some(value as f32);
                }
                ABS_X => {
                    self.single_x = Some(value as f32);
                    self.single_active = true;
                }
                ABS_Y => {
                    self.single_y = Some(value as f32);
                    self.single_active = true;
                }
                _ => {}
            },
            EV_KEY if code == BTN_TOUCH && value == 0 => {
                self.slots.clear();
                self.single_x = None;
                self.single_y = None;
                self.single_active = false;
                self.last_primary = None;
            }
            _ => {}
        }
    }

    fn delta(&mut self) -> Vec2 {
        let primary = self
            .slots
            .iter()
            .filter(|(_, slot)| slot.active)
            .find_map(|(&id, slot)| Some((u32::from(id), slot.x?, slot.y?)));
        let current = primary.or_else(|| {
            if self.single_active {
                Some((u32::MAX, self.single_x?, self.single_y?))
            } else {
                None
            }
        });
        let Some((id, x, y)) = current else {
            self.last_primary = None;
            return Vec2::ZERO;
        };
        let delta = match self.last_primary {
            Some((last_id, last_x, last_y)) if last_id == id => Vec2::new(x - last_x, y - last_y),
            _ => Vec2::ZERO,
        };
        self.last_primary = Some((id, x, y));
        delta
    }
}

struct Device {
    file: File,
    pending: Vec<u8>,
    kind: Kind,
    touchpad: Touchpad,
}

pub struct PointerInput {
    devices: BTreeMap<PathBuf, Device>,
    next_scan: Instant,
    blocked: bool,
}

impl PointerInput {
    pub fn new() -> Self {
        let now = Instant::now();
        let mut input = Self {
            devices: BTreeMap::new(),
            next_scan: now,
            blocked: false,
        };
        input.scan();
        input.next_scan = now + RESCAN;
        input.trace_state();
        input
    }

    pub fn active(&self) -> bool {
        !self.devices.is_empty()
    }

    /// True when at least one input event device exists but none could be read.
    pub fn blocked(&self) -> bool {
        self.blocked
    }

    fn trace_state(&self) {
        if !tracing() {
            return;
        }
        let names = self
            .devices
            .keys()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        eprintln!(
            "[migu] pointer input: {} device(s) [{names}], blocked={}",
            self.devices.len(),
            self.blocked
        );
    }

    fn scan(&mut self) {
        let mut paths = Vec::new();
        if let Ok(entries) = fs::read_dir(INPUT_DIR) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if name.to_string_lossy().starts_with("event") {
                    let path = entry.path();
                    if !self.devices.contains_key(&path) {
                        paths.push(path);
                    }
                }
            }
        }
        paths.sort();
        let mut denied = false;
        for path in paths {
            let opened = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
                .open(&path);
            match opened {
                Ok(file) => {
                    let Some(kind) = classify(&file) else {
                        continue;
                    };
                    self.devices.insert(
                        path,
                        Device {
                            file,
                            pending: Vec::new(),
                            kind,
                            touchpad: Touchpad::default(),
                        },
                    );
                }
                Err(error) if error.kind() == ErrorKind::PermissionDenied => denied = true,
                Err(_) => {}
            }
        }
        self.drop_companion_mouse();
        self.blocked = self.devices.is_empty() && denied;
    }

    /// Some HID touchpads expose both a relative Mouse node and a Touchpad
    /// node for the same panel. Keep the touchpad node so a gesture is not
    /// counted twice.
    fn drop_companion_mouse(&mut self) {
        let mut touch_ids = Vec::new();
        let mut touch_bases = Vec::new();
        let mut metadata = BTreeMap::new();
        for (path, device) in &self.devices {
            let (name, id) = device_meta(path);
            if device.kind == Kind::Touchpad {
                if let Some(id) = &id {
                    touch_ids.push(id.clone());
                }
                if let Some(base) = name.strip_suffix(" Touchpad") {
                    touch_bases.push(base.to_string());
                }
            }
            metadata.insert(path.clone(), (name, id));
        }
        let remove: Vec<PathBuf> = self
            .devices
            .iter()
            .filter(|(_, device)| device.kind == Kind::Relative)
            .filter(|(path, _)| {
                let Some((name, id)) = metadata.get(*path) else {
                    return false;
                };
                let same_device = id
                    .as_ref()
                    .is_some_and(|id| touch_ids.iter().any(|touch| touch == id));
                let same_name = name
                    .strip_suffix(" Mouse")
                    .is_some_and(|base| touch_bases.iter().any(|touch| touch == base));
                same_device || same_name
            })
            .map(|(path, _)| path.clone())
            .collect();
        for path in remove {
            self.devices.remove(&path);
        }
    }

    /// Returns accumulated pointer motion in device units since the last call.
    pub fn poll(&mut self, now: Instant) -> Vec2 {
        if now >= self.next_scan {
            self.scan();
            self.next_scan = now + RESCAN;
        }
        let mut delta = Vec2::ZERO;
        let mut remove = Vec::new();
        for (path, device) in &mut self.devices {
            let mut chunk = [0u8; 256];
            let mut closed = false;
            for _ in 0..32 {
                match device.file.read(&mut chunk) {
                    Ok(0) => {
                        closed = true;
                        break;
                    }
                    Ok(count) => device.pending.extend_from_slice(&chunk[..count]),
                    Err(error)
                        if matches!(
                            error.kind(),
                            ErrorKind::WouldBlock | ErrorKind::Interrupted
                        ) =>
                    {
                        break;
                    }
                    Err(_) => {
                        closed = true;
                        break;
                    }
                }
            }
            let motion = parse_events(&mut device.pending, device.kind, &mut device.touchpad);
            // Some touchpads expose both a Mouse and a Touchpad event node
            // for the same hardware. Take the largest motion in a frame
            // instead of summing them twice.
            if motion.length_squared() > delta.length_squared() {
                delta = motion;
            }
            if closed {
                remove.push(path.clone());
            }
        }
        for path in remove {
            self.devices.remove(&path);
        }
        delta
    }
}

fn device_meta(path: &Path) -> (String, Option<String>) {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return (String::new(), None);
    };
    let dir = Path::new("/sys/class/input").join(name).join("device");
    let read = |file: &str| {
        fs::read_to_string(dir.join(file))
            .map(|value| value.trim().to_string())
            .unwrap_or_default()
    };
    let name = read("name");
    let phys = read("phys");
    let uniq = read("uniq");
    let id = if phys.is_empty() && uniq.is_empty() {
        None
    } else {
        Some(format!("{phys}|{uniq}"))
    };
    (name, id)
}

fn classify(file: &File) -> Option<Kind> {
    // Test fixtures and unusual wrappers are FIFOs or regular files. Real
    // evdev devices are character devices and are classified by capability.
    if let Ok(metadata) = file.metadata()
        && !metadata.file_type().is_char_device()
    {
        return Some(Kind::Relative);
    }
    let mut types = [0u8; 8];
    if !query(file, eviocgbit(0, types.len()), &mut types) {
        return None;
    }
    if bit(&types, EV_REL as u32) {
        let mut rel = [0u8; 8];
        if query(file, eviocgbit(EV_REL, rel.len()), &mut rel)
            && bit(&rel, REL_X as u32)
            && bit(&rel, REL_Y as u32)
        {
            return Some(Kind::Relative);
        }
    }
    if bit(&types, EV_ABS as u32) {
        let mut props = [0u8; 4];
        if !query(file, eviocgprop(props.len()), &mut props) {
            return None;
        }
        if !bit(&props, INPUT_PROP_POINTER) || bit(&props, INPUT_PROP_DIRECT) {
            return None;
        }
        let mut abs = [0u8; 8];
        if !query(file, eviocgbit(EV_ABS, abs.len()), &mut abs) {
            return None;
        }
        let single = bit(&abs, ABS_X as u32) && bit(&abs, ABS_Y as u32);
        let multitouch = bit(&abs, ABS_MT_POSITION_X as u32) && bit(&abs, ABS_MT_POSITION_Y as u32);
        if !(single || multitouch) {
            return None;
        }
        let mut keys = [0u8; 48];
        if !query(file, eviocgbit(EV_KEY, keys.len()), &mut keys) {
            return None;
        }
        if !bit(&keys, BTN_TOOL_FINGER as u32) && !bit(&keys, BTN_TOUCH as u32) {
            return None;
        }
        return Some(Kind::Touchpad);
    }
    None
}

const fn ioc_read(nr: u32, len: usize) -> libc::c_ulong {
    ((2u64 << 30) | ((len as u64) << 16) | ((b'E' as u64) << 8) | nr as u64) as libc::c_ulong
}

const fn eviocgbit(event: u16, len: usize) -> libc::c_ulong {
    ioc_read(0x20 + event as u32, len)
}

const fn eviocgprop(len: usize) -> libc::c_ulong {
    ioc_read(0x09, len)
}

fn query(file: &File, request: libc::c_ulong, buffer: &mut [u8]) -> bool {
    unsafe { libc::ioctl(file.as_raw_fd(), request, buffer.as_mut_ptr()) >= 0 }
}

fn bit(buffer: &[u8], index: u32) -> bool {
    buffer
        .get((index / 8) as usize)
        .is_some_and(|byte| byte & (1 << (index % 8)) != 0)
}

fn parse_events(pending: &mut Vec<u8>, kind: Kind, touchpad: &mut Touchpad) -> Vec2 {
    let mut delta = Vec2::ZERO;
    let mut offset = 0;
    let time = std::mem::size_of::<libc::timeval>();
    while pending.len() - offset >= EVENT_SIZE {
        let event = &pending[offset..offset + EVENT_SIZE];
        let event_type = u16::from_ne_bytes([event[time], event[time + 1]]);
        let code = u16::from_ne_bytes([event[time + 2], event[time + 3]]);
        let value = i32::from_ne_bytes([
            event[time + 4],
            event[time + 5],
            event[time + 6],
            event[time + 7],
        ]);
        match kind {
            Kind::Relative if event_type == EV_REL => match code {
                REL_X => delta.x += value as f32,
                REL_Y => delta.y += value as f32,
                _ => {}
            },
            Kind::Touchpad => touchpad.process(event_type, code, value),
            _ => {}
        }
        offset += EVENT_SIZE;
    }
    pending.drain(..offset);
    if kind == Kind::Touchpad {
        delta += touchpad.delta();
    }
    delta
}

pub fn tracing() -> bool {
    std::env::var_os("MIGU_TRACE").is_some()
}

pub fn trace(message: &str) {
    if tracing() {
        eprintln!("[migu] {message}");
    }
}

/// Human-readable status for `migu --check-input`.
pub fn diagnose() -> String {
    let mut lines = vec!["Desktop Migu input check:".to_string()];
    let mut paths = Vec::new();
    if let Ok(entries) = fs::read_dir(INPUT_DIR) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("event") {
                paths.push(entry.path());
            }
        }
    }
    paths.sort();
    let mut readable_pointer = false;
    for path in &paths {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let label =
            fs::read_to_string(Path::new("/sys/class/input").join(name).join("device/name"))
                .map(|name| name.trim().to_string())
                .unwrap_or_else(|_| "unknown device".to_string());
        let status = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(path)
        {
            Ok(file) => match classify(&file) {
                Some(Kind::Relative) => {
                    readable_pointer = true;
                    "readable mouse or pointing stick"
                }
                Some(Kind::Touchpad) => {
                    readable_pointer = true;
                    "readable touchpad"
                }
                None => continue,
            },
            Err(error) if error.kind() == ErrorKind::PermissionDenied => "no read access",
            Err(_) => continue,
        };
        lines.push(format!("  {}: {label} ({status})", path.display()));
    }
    if !readable_pointer {
        lines.push("  No readable mouse or touchpad found.".to_string());
    }
    lines.push(format!(
        "  udev rule {}: {}",
        RULE_PATH,
        if Path::new(RULE_PATH).exists() {
            "installed"
        } else {
            "missing"
        }
    ));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: u16, code: u16, value: i32) -> Vec<u8> {
        let mut bytes = vec![0u8; std::mem::size_of::<libc::timeval>()];
        bytes.extend_from_slice(&kind.to_ne_bytes());
        bytes.extend_from_slice(&code.to_ne_bytes());
        bytes.extend_from_slice(&value.to_ne_bytes());
        bytes
    }

    #[test]
    fn parses_relative_motion_and_keeps_partial_events() {
        let mut pending = Vec::new();
        let mut touchpad = Touchpad::default();
        pending.extend_from_slice(&event(EV_REL, REL_X, 12));
        pending.extend_from_slice(&event(EV_REL, REL_Y, -4));
        pending.extend_from_slice(&event(EV_REL, 0x08, 1)); // REL_WHEEL
        let motion = parse_events(&mut pending, Kind::Relative, &mut touchpad);
        assert_eq!(motion, Vec2::new(12., -4.));
        assert!(pending.is_empty());

        let whole = event(EV_REL, REL_X, 7);
        pending.extend_from_slice(&whole[..EVENT_SIZE - 3]);
        assert_eq!(
            parse_events(&mut pending, Kind::Relative, &mut touchpad),
            Vec2::ZERO
        );
        assert_eq!(pending.len(), EVENT_SIZE - 3);
        pending.extend_from_slice(&whole[EVENT_SIZE - 3..]);
        assert_eq!(
            parse_events(&mut pending, Kind::Relative, &mut touchpad),
            Vec2::new(7., 0.)
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn ignores_non_relative_events() {
        let mut pending = Vec::new();
        let mut touchpad = Touchpad::default();
        pending.extend_from_slice(&event(EV_KEY, 0x110, 1)); // EV_KEY BTN_LEFT
        pending.extend_from_slice(&event(EV_SYN, SYN_REPORT, 0));
        assert_eq!(
            parse_events(&mut pending, Kind::Relative, &mut touchpad),
            Vec2::ZERO
        );
        assert!(pending.is_empty());
    }

    fn push(pending: &mut Vec<u8>, kind: u16, code: u16, value: i32) {
        pending.extend_from_slice(&event(kind, code, value));
    }

    #[test]
    fn touchpad_tracks_single_finger_and_ignores_new_contact_jumps() {
        let mut pending = Vec::new();
        let mut touchpad = Touchpad::default();
        push(&mut pending, EV_ABS, ABS_MT_SLOT, 0);
        push(&mut pending, EV_ABS, ABS_MT_TRACKING_ID, 1);
        push(&mut pending, EV_ABS, ABS_MT_POSITION_X, 1000);
        push(&mut pending, EV_ABS, ABS_MT_POSITION_Y, 500);
        push(&mut pending, EV_SYN, SYN_REPORT, 0);
        assert_eq!(
            parse_events(&mut pending, Kind::Touchpad, &mut touchpad),
            Vec2::ZERO
        );

        push(&mut pending, EV_ABS, ABS_MT_POSITION_X, 1120);
        push(&mut pending, EV_ABS, ABS_MT_POSITION_Y, 480);
        push(&mut pending, EV_SYN, SYN_REPORT, 0);
        assert_eq!(
            parse_events(&mut pending, Kind::Touchpad, &mut touchpad),
            Vec2::new(120., -20.)
        );

        // Lift and touch down at a different spot: no huge coordinate jump.
        push(&mut pending, EV_KEY, BTN_TOUCH, 0);
        push(&mut pending, EV_KEY, BTN_TOUCH, 1);
        push(&mut pending, EV_ABS, ABS_MT_TRACKING_ID, 2);
        push(&mut pending, EV_ABS, ABS_MT_POSITION_X, 2000);
        push(&mut pending, EV_ABS, ABS_MT_POSITION_Y, 800);
        push(&mut pending, EV_SYN, SYN_REPORT, 0);
        assert_eq!(
            parse_events(&mut pending, Kind::Touchpad, &mut touchpad),
            Vec2::ZERO
        );

        push(&mut pending, EV_ABS, ABS_MT_POSITION_X, 1950);
        push(&mut pending, EV_SYN, SYN_REPORT, 0);
        assert_eq!(
            parse_events(&mut pending, Kind::Touchpad, &mut touchpad),
            Vec2::new(-50., 0.)
        );
    }

    #[test]
    fn touchpad_falls_back_to_single_axis_events() {
        let mut pending = Vec::new();
        let mut touchpad = Touchpad::default();
        push(&mut pending, EV_KEY, BTN_TOUCH, 1);
        push(&mut pending, EV_ABS, ABS_X, 300);
        push(&mut pending, EV_ABS, ABS_Y, 400);
        push(&mut pending, EV_SYN, SYN_REPORT, 0);
        assert_eq!(
            parse_events(&mut pending, Kind::Touchpad, &mut touchpad),
            Vec2::ZERO
        );
        push(&mut pending, EV_ABS, ABS_X, 325);
        push(&mut pending, EV_ABS, ABS_Y, 390);
        push(&mut pending, EV_SYN, SYN_REPORT, 0);
        assert_eq!(
            parse_events(&mut pending, Kind::Touchpad, &mut touchpad),
            Vec2::new(25., -10.)
        );
    }
}
