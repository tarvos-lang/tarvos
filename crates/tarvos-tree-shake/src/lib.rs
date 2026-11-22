//! Tarvos tree-shake: codegen emitter that only emits structs/functions
//! actually referenced by user code. Zero-dependency.

pub mod tree_shake;

pub use self::tree_shake::*;
