//! The window's buttons (close, minimise, zoom) at the same place in every window: centred in
//! the 52-point top bar, as in a unified toolbar of macOS. The window drawn by the web page
//! puts everything else of the bar on the same line (`--titlebar-…` in ui/src/lib/base.css).
//! The main window gets the same position from tauri.conf.json (`trafficLightPosition`).
//!
//! Measured on the Mac (macOS 27.3, Tao 0.38): with `y` = 26 the buttons' frame was 16 points
//! high at 16 from the top, so their centre was at `y` − 2. `y` = 28 puts it at 26, the centre
//! of the bar; `x` = 20 puts the close button at 19.

use tauri::LogicalPosition;

pub const TRAFFIC_LIGHTS: LogicalPosition<f64> = LogicalPosition { x: 20.0, y: 28.0 };
