//! 2D geometry for the embroidery engine.
//!
//! All lengths are in millimeters as `f64`. The Y axis points down.
//! This crate has no dependency on other project crates.
#![forbid(unsafe_code)]

pub mod bbox;
pub mod cleanup;
#[cfg(not(target_arch = "wasm32"))]
pub mod file;
#[cfg(target_arch = "wasm32")]
#[path = "file_page.rs"]
pub mod file;
pub mod fs;
pub mod gaps;
pub mod linework;
pub mod math;
pub mod nodes;
pub mod packed;
pub mod parallel;
pub mod path;
pub mod point;
pub mod progress;
pub mod recognize;
pub mod region;
pub mod simplify;
pub mod spine;
pub mod text;
pub mod threads;
pub mod transform;
pub mod units;

pub use bbox::BBox;
pub use path::{Path, PathCmd, Polyline};
pub use point::Point;
pub use region::{Join, Region};
pub use transform::Transform;

/// Default tolerance in mm to flatten curves to polylines.
pub const DEFAULT_FLATTEN_TOLERANCE_MM: f64 = 0.05;
