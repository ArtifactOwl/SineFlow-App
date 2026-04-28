//! API version constants for compatibility checking.
//!
//! The host checks `API_VERSION_MAJOR` — if the plugin's major version
//! doesn't match, it is rejected.  Minor/patch differences are allowed
//! (the host is backwards-compatible within the same major version).

pub const API_VERSION_MAJOR: u32 = 1;
pub const API_VERSION_MINOR: u32 = 2;
pub const API_VERSION_PATCH: u32 = 0;

/// Packed version: `major * 10000 + minor * 100 + patch`.
/// v1.0.0 = 10000.
pub const API_VERSION: u32 =
    API_VERSION_MAJOR * 10000 + API_VERSION_MINOR * 100 + API_VERSION_PATCH;
