//! os stdlib lowering.

pub mod path;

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

pub fn listdir(p: &str) -> Vec<String> {
    std::fs::read_dir(p)
        .ok()
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

pub fn mkdir(p: &str) -> bool {
    std::fs::create_dir(p).is_ok()
}

pub fn makedirs(p: &str) -> bool {
    std::fs::create_dir_all(p).is_ok()
}

pub fn chdir(p: &str) -> bool {
    std::env::set_current_dir(p).is_ok()
}
