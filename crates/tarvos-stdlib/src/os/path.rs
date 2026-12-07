//! os.path stdlib lowering.

use std::path::Path;

pub fn join(parts: &[String]) -> String {
    let path = parts.iter().collect::<std::path::PathBuf>();
    path.to_string_lossy().to_string()
}

pub fn basename(p: &str) -> String {
    Path::new(p)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub fn dirname(p: &str) -> String {
    Path::new(p)
        .parent()
        .map(|parent| parent.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub fn exists(p: &str) -> bool {
    Path::new(p).exists()
}

pub fn isfile(p: &str) -> bool {
    Path::new(p).is_file()
}

pub fn isdir(p: &str) -> bool {
    Path::new(p).is_dir()
}
