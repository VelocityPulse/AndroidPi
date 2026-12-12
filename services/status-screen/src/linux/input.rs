//! Buttons and touchscreen, read from evdev.

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;

use status_screen::gesture::{ABS_MT_POSITION_X, ABS_MT_POSITION_Y, Gesture, Touch};
use status_screen::parse;

use super::sys;

const TOUCHSCREEN: &str = "sec_touchscreen";
const NAMES: [&str; 2] = ["gpio_keys", TOUCHSCREEN];
const EVENT_SIZE: usize = size_of::<libc::input_event>();

pub struct Event {
    pub type_: u16,
    pub code: u16,
    pub value: i32,
    /// Gesture completed by this event.
    pub gesture: Option<Gesture>,
}

pub struct Input {
    file: File,
    touch: Option<Touch>,
}

/// Screen pixels per touch unit on one axis.
fn axis_scale(fd: RawFd, code: u16, size: u32) -> f32 {
    // struct input_absinfo: value, minimum, maximum, fuzz, flat, resolution.
    let mut info = [0i32; 6];
    let request = 0x8018_4540u32 + u32::from(code); // EVIOCGABS(code)
    let result = unsafe { libc::ioctl(fd, request as _, info.as_mut_ptr()) };
    if result >= 0 && info[2] > 0 {
        size as f32 / (info[2] + 1) as f32
    } else {
        1.0
    }
}

pub fn open(width: u32, height: u32) -> io::Result<Vec<Input>> {
    let devices = sys::read("/proc/bus/input/devices");
    parse::input_devices(&devices, &NAMES)
        .into_iter()
        .map(|(path, name)| {
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(path)?;
            let touch = (name == TOUCHSCREEN).then(|| {
                let fd = file.as_raw_fd();
                let scale = [
                    axis_scale(fd, ABS_MT_POSITION_X, width),
                    axis_scale(fd, ABS_MT_POSITION_Y, height),
                ];
                Touch::new(scale, width)
            });
            Ok(Input { file, touch })
        })
        .collect()
}

impl Input {
    pub fn raw_fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }

    /// Hand all the pending events to `handle`, so that a sliding page never
    /// lags behind the finger.
    pub fn read(&mut self, mut handle: impl FnMut(Event)) {
        let mut buffer = [0u8; EVENT_SIZE * 64];
        while let Ok(read) = self.file.read(&mut buffer) {
            for chunk in buffer[..read].as_chunks::<EVENT_SIZE>().0 {
                // SAFETY: the chunk has the size of input_event, a plain C struct.
                let raw = unsafe { chunk.as_ptr().cast::<libc::input_event>().read_unaligned() };
                let time = raw.time.tv_sec as f64 + raw.time.tv_usec as f64 * 1e-6;
                let gesture = self
                    .touch
                    .as_mut()
                    .and_then(|t| t.feed(raw.type_, raw.code, raw.value, time));
                handle(Event {
                    type_: raw.type_,
                    code: raw.code,
                    value: raw.value,
                    gesture,
                });
            }
            if read < buffer.len() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::os::fd::FromRawFd;

    use super::*;

    #[test]
    fn decodes_kernel_events() {
        let mut ends = [0; 2];
        sys::check(unsafe { libc::pipe(ends.as_mut_ptr()) }).unwrap();
        // SAFETY: both descriptors were just created and are owned here.
        let (read, mut write) = unsafe { (File::from_raw_fd(ends[0]), File::from_raw_fd(ends[1])) };
        let mut event: libc::input_event = unsafe { std::mem::zeroed() };
        (event.type_, event.code, event.value) = (1, 116, 1);
        // SAFETY: input_event is a plain C struct without uninitialised padding.
        let bytes =
            unsafe { std::slice::from_raw_parts((&raw const event).cast::<u8>(), EVENT_SIZE) };
        write.write_all(bytes).unwrap();
        let mut seen = Vec::new();
        Input {
            file: read,
            touch: None,
        }
        .read(|e| seen.push((e.type_, e.code, e.value)));
        assert_eq!(seen, [(1, 116, 1)]);
    }
}
