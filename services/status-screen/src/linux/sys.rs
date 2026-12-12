//! Small wrappers around libc and the filesystem.

use std::ffi::{CStr, CString};
use std::io;
use std::mem::MaybeUninit;

pub fn check(result: libc::c_int) -> io::Result<libc::c_int> {
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(result)
    }
}

/// Trimmed content of a small file, empty if it can't be read.
pub fn read(path: &str) -> String {
    std::fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

pub fn read_int(path: &str) -> i64 {
    read(path).parse().unwrap_or(0)
}

/// Best effort write to a sysfs attribute.
pub fn write(path: &str, value: &str) {
    let _ = std::fs::write(path, value);
}

pub fn sysconf(name: libc::c_int) -> u64 {
    let value = unsafe { libc::sysconf(name) };
    u64::try_from(value).unwrap_or(1).max(1)
}

pub fn hostname() -> String {
    let mut buffer = [0u8; 256];
    if unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len() - 1) } != 0 {
        return String::new();
    }
    CStr::from_bytes_until_nul(&buffer)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn local_time() -> libc::tm {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        tm
    }
}

pub fn user_name(uid: u32) -> String {
    let mut record = MaybeUninit::<libc::passwd>::uninit();
    let mut buffer = [0 as libc::c_char; 1024];
    let mut found = std::ptr::null_mut();
    let status = unsafe {
        libc::getpwuid_r(
            uid,
            record.as_mut_ptr(),
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut found,
        )
    };
    if status != 0 || found.is_null() {
        return uid.to_string();
    }
    unsafe { CStr::from_ptr((*found).pw_name) }
        .to_string_lossy()
        .into_owned()
}

/// (used, total, free for unprivileged users) in bytes.
pub fn disk_usage(mount: &str) -> Option<(u64, u64, u64)> {
    let path = CString::new(mount).ok()?;
    let mut stats = MaybeUninit::<libc::statvfs>::uninit();
    check(unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) }).ok()?;
    let s = unsafe { stats.assume_init() };
    #[allow(clippy::unnecessary_cast)] // the field widths differ between targets
    let (unit, blocks, free, available) = (
        s.f_frsize as u64,
        s.f_blocks as u64,
        s.f_bfree as u64,
        s.f_bavail as u64,
    );
    Some(((blocks - free) * unit, blocks * unit, available * unit))
}

/// Last IPv4 address of `interface`, empty without one.
pub fn ipv4_address(interface: &str) -> String {
    let mut list = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut list) } != 0 {
        return String::new();
    }
    let mut address = String::new();
    let mut next = list;
    while !next.is_null() {
        let entry = unsafe { &*next };
        next = entry.ifa_next;
        if entry.ifa_addr.is_null()
            || unsafe { CStr::from_ptr(entry.ifa_name) }.to_bytes() != interface.as_bytes()
        {
            continue;
        }
        if i32::from(unsafe { (*entry.ifa_addr).sa_family }) == libc::AF_INET {
            let socket = unsafe { entry.ifa_addr.cast::<libc::sockaddr_in>().read_unaligned() };
            let octets = socket.sin_addr.s_addr.to_ne_bytes();
            address = std::net::Ipv4Addr::from(octets).to_string();
        }
    }
    unsafe { libc::freeifaddrs(list) };
    address
}
