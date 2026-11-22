//! sys stdlib lowering.

pub fn argv() -> Vec<String> {
    std::env::args().collect()
}

pub fn exit(code: i32) {
    std::process::exit(code);
}

pub fn platform() -> String {
    std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_else(|_| "unknown".to_string())
}
