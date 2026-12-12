//! The framebuffer and the backlight. The decon driver only shows the
//! framebuffer after FBIOPAN_DISPLAY, so every frame is followed by a pan.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;

use status_screen::canvas::{Canvas, Rect, compose_slide, copy_rects};
use status_screen::config::Config;

use super::sys;

const FBIOGET_VSCREENINFO: u32 = 0x4600;
const FBIOPAN_DISPLAY: u32 = 0x4606;
const BLANK: &str = "/sys/class/graphics/fb0/blank";
const BACKLIGHT: &str = "/sys/class/backlight/panel/brightness";

pub struct Screen {
    fb: File,
    /// struct fb_var_screeninfo, 160 bytes.
    vinfo: [u32; 40],
    memory: *mut u8,
    length: usize,
    brightness: String,
    dim_brightness: String,
    on: bool,
    dimmed: bool,
}

impl Screen {
    pub fn open(config: &Config) -> io::Result<Self> {
        let fb = OpenOptions::new().read(true).write(true).open("/dev/fb0")?;
        let mut vinfo = [0u32; 40];
        sys::check(unsafe {
            libc::ioctl(fb.as_raw_fd(), FBIOGET_VSCREENINFO as _, vinfo.as_mut_ptr())
        })?;
        // RGBA, without padding between the lines.
        let length = vinfo[0] as usize * vinfo[1] as usize * 4;
        let memory = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                length,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fb.as_raw_fd(),
                0,
            )
        };
        if memory == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            fb,
            vinfo,
            memory: memory.cast(),
            length,
            brightness: config.brightness.clone(),
            dim_brightness: config.dim_brightness.clone(),
            on: true, // unknown at start: force the first power(false)
            dimmed: false,
        })
    }

    pub fn width(&self) -> u32 {
        self.vinfo[0]
    }

    pub fn height(&self) -> u32 {
        self.vinfo[1]
    }

    pub fn power(&mut self, on: bool) {
        if on == self.on {
            return;
        }
        if on {
            sys::write(BLANK, "0");
            sys::write(BACKLIGHT, &self.brightness);
        } else {
            sys::write(BACKLIGHT, "0");
            sys::write(BLANK, "1");
        }
        self.on = on;
        self.dimmed = false;
    }

    pub fn dim(&mut self, dimmed: bool) {
        if self.on && dimmed != self.dimmed {
            sys::write(
                BACKLIGHT,
                if dimmed {
                    &self.dim_brightness
                } else {
                    &self.brightness
                },
            );
            self.dimmed = dimmed;
        }
    }

    /// The canvas has the pixel order of the framebuffer (R, G, B, A).
    pub fn show(&mut self, canvas: &Canvas) {
        let pixels = canvas.pixels();
        let length = pixels.len().min(self.length);
        self.memory()[..length].copy_from_slice(&pixels[..length]);
        self.pan();
    }

    /// Refresh only some boxes, for an animation.
    pub fn show_rects(&mut self, canvas: &Canvas, rects: &[Rect]) {
        copy_rects(self.memory(), canvas, rects);
        self.pan();
    }

    /// Two pages side by side, written straight to the framebuffer.
    pub fn slide(&mut self, old: &Canvas, new: &Canvas, offset: u32, direction: i8) {
        compose_slide(self.memory(), old, new, offset, direction);
        self.pan();
    }

    fn memory(&mut self) -> &mut [u8] {
        // SAFETY: `memory` maps `self.length` writable bytes of the framebuffer
        // for as long as `self` lives.
        unsafe { std::slice::from_raw_parts_mut(self.memory, self.length) }
    }

    fn pan(&self) {
        // Fails while the panel is blanked, which is harmless.
        unsafe {
            libc::ioctl(
                self.fb.as_raw_fd(),
                FBIOPAN_DISPLAY as _,
                self.vinfo.as_ptr(),
            )
        };
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.memory.cast(), self.length) };
    }
}
