//! Keep the Samsung decon framebuffer on screen.
//!
//! The downstream decon driver only pushes the framebuffer to the panel when a
//! client calls FBIOPAN_DISPLAY. Generic fbdev clients (Xorg fbdev, pbsplash...)
//! never pan, so their drawing stays invisible. This daemon pans periodically so
//! whatever is in /dev/fb0 gets displayed.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    use std::time::Duration;

    const FBIOGET_VSCREENINFO: u32 = 0x4600;
    const FBIOPAN_DISPLAY: u32 = 0x4606;
    const BLANK: &str = "/sys/class/graphics/fb0/blank";

    let interval = std::env::var("FB_REFRESH_INTERVAL")
        .ok()
        .and_then(|v| v.parse().ok())
        .and_then(|v| Duration::try_from_secs_f64(v).ok())
        .unwrap_or(Duration::from_millis(50));

    let fb = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/fb0")?;
    // struct fb_var_screeninfo, 160 bytes.
    let mut vinfo = [0u32; 40];
    if unsafe { libc::ioctl(fb.as_raw_fd(), FBIOGET_VSCREENINFO as _, vinfo.as_mut_ptr()) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    loop {
        // Panning a blanked decon blocks or fails, so skip it while blanked.
        let on = std::fs::read_to_string(BLANK).map_or(true, |s| matches!(s.trim(), "" | "0"));
        if on && unsafe { libc::ioctl(fb.as_raw_fd(), FBIOPAN_DISPLAY as _, vinfo.as_ptr()) } < 0 {
            std::thread::sleep(Duration::from_secs(1));
        }
        std::thread::sleep(interval);
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("fb-refresh only runs on Linux");
}
