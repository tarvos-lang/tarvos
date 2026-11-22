//! os stdlib lowering.

use std::env;
use std::path::Path;

pub fn getcwd() -> String {
    env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| ".".to_string())
}

pub fn environ() -> std::collections::HashMap<String, String> {
    env::vars().collect()
}

pub fn path_exists(p: &str) -> bool {
    Path::new(p).exists()
}

pub fn path_join(parts: &[String]) -> String {
    parts.join("/")
}

pub fn get_argv() -> Vec<String> {
    env::args().collect()
}

pub fn exit(code: i32) {
    std::process::exit(code);
}

pub fn platform() -> String {
    "windows".to_string()
}
