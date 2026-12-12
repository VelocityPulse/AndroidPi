//! Status screen for a headless phone server.
//!
//! Everything in this library is platform independent, so that it can be tested
//! and previewed on a PC. The Linux side (framebuffer, input devices, sysfs)
//! lives in the binary.

pub mod canvas;
pub mod config;
pub mod cores;
pub mod data;
pub mod format;
pub mod gesture;
pub mod history;
pub mod painter;
pub mod parse;
pub mod processes_page;
pub mod pulse;
pub mod pulse_page;
pub mod raster;
pub mod status_page;
pub mod text;
pub mod theme;
pub mod ui;
