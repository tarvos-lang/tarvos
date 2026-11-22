//! Tarvos simd: register-blocked SIMD micro-kernel + persistent thread pool.
//! Zero external crates (uses std::arch only for explicit SIMD).

pub mod simd;

/// Re-export SIMD types and functions.
pub use self::simd::*;
