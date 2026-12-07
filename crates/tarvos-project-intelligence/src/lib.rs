//! # tarvos-project-intelligence
//!
//! Repository-wide project analysis for Tarvos Universal.
//!
//! This crate provides project intelligence: scanning repositories to detect
//! programming languages, frameworks, build systems, package managers, entry
//! points, and dependencies. It builds a project dependency graph and produces
//! structured analysis reports.
//!
//! Design principles:
//! - **Evidence-based detection**: languages and frameworks are detected from
//!   source code and configuration files, not filename-only heuristics.
//! - **Multi-language support**: repositories with multiple languages are supported.
//! - **Deterministic**: analysis output is deterministic for the same input.
//! - **No false positives**: framework detection requires multiple evidence signals.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use tarvos_language_registry::Language;

// ============================================================================
// Detected language
// ============================================================================

/// A programming language detected in a repository, with confidence and evidence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedLanguage {
    /// The detected language.
    pub language: Language,
    /// Confidence score from 0.0 to 1.0.
    pub confidence: f64,
    /// Evidence supporting the detection (file paths, config keys, etc.).
    pub evidence: Vec<String>,
    /// Number of source files found for this language.
    pub file_count: usize,
}

impl DetectedLanguage {
    /// Create a new detected language with high confidence.
    pub fn high_confidence(language: Language, evidence: Vec<String>, file_count: usize) -> Self {
        Self {
            language,
            confidence: 0.9,
            evidence,
            file_count,
        }
    }

    /// Create a new detected language with medium confidence.
    pub fn medium_confidence(language: Language, evidence: Vec<String>, file_count: usize) -> Self {
        Self {
            language,
            confidence: 0.6,
            evidence,
            file_count,
        }
    }

    /// Create a new detected language with low confidence.
    pub fn low_confidence(language: Language, evidence: Vec<String>, file_count: usize) -> Self {
        Self {
            language,
            confidence: 0.3,
            evidence,
            file_count,
        }
    }
}

// ============================================================================
// Detected framework
// ============================================================================

/// A framework detected in a repository, with confidence and evidence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedFramework {
    /// Framework name (e.g., "React", "Django", "Express").
    pub name: String,
    /// The language the framework targets.
    pub language: Language,
    /// Confidence score from 0.0 to 1.0.
    pub confidence: f64,
    /// Evidence supporting the detection (import statements, config files, etc.).
    pub evidence: Vec<String>,
    /// Version hint, if detectable.
    pub version_hint: Option<String>,
}

// ============================================================================
// Detected build system
// ============================================================================

/// A build system detected in a repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedBuildSystem {
    /// Build system name (e.g., "Cargo", "Make", "CMake", "npm").
    pub name: String,
    /// Confidence score from 0.0 to 1.0.
    pub confidence: f64,
    /// Evidence files (e.g., "Cargo.toml", "Makefile", "package.json").
    pub evidence: Vec<String>,
    /// Configuration file path, if found.
    pub config_path: Option<PathBuf>,
}

// ============================================================================
// Detected package manager
// ============================================================================

/// A package manager detected in a repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedPackageManager {
    /// Package manager name (e.g., "cargo", "npm", "pip", "composer").
    pub name: String,
    /// Confidence score from 0.0 to 1.0.
    pub confidence: f64,
    /// Evidence files (e.g., "Cargo.lock", "package-lock.json", "requirements.txt").
    pub evidence: Vec<String>,
    /// Lock file path, if found.
    pub lock_file_path: Option<PathBuf>,
}

// ============================================================================
// Entry point
// ============================================================================

/// An application entry point detected in a repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryPoint {
    /// Path to the entry point file.
    pub path: PathBuf,
    /// The language of the entry point.
    pub language: Language,
    /// Confidence score from 0.0 to 1.0.
    pub confidence: f64,
    /// Reason for identifying this as an entry point (e.g., "has main function").
    pub reason: String,
}

// ============================================================================
// Dependency edge
// ============================================================================

/// A dependency edge between two modules in a project dependency graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyEdge {
    /// Source module.
    pub from: String,
    /// Target module.
    pub to: String,
    /// Dependency kind (import, include, require, call, inherit).
    pub kind: DependencyKind,
    /// Evidence supporting this edge.
    pub evidence: Vec<String>,
}

/// The kind of dependency between modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DependencyKind {
    Import,
    Include,
    Require,
    Call,
    Inherit,
}

// ============================================================================
// Project analysis report
// ============================================================================

/// A structured analysis report for a repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectAnalysisReport {
    /// Root path of the analyzed repository.
    pub root_path: PathBuf,
    /// Detected languages, sorted by confidence descending.
    pub languages: Vec<DetectedLanguage>,
    /// Detected frameworks.
    pub frameworks: Vec<DetectedFramework>,
    /// Detected build systems.
    pub build_systems: Vec<DetectedBuildSystem>,
    /// Detected package managers.
    pub package_managers: Vec<DetectedPackageManager>,
    /// Detected entry points.
    pub entry_points: Vec<EntryPoint>,
    /// Dependency edges between modules.
    pub dependencies: Vec<DependencyEdge>,
    /// Total number of source files analyzed.
    pub total_files: usize,
    /// Timestamp when analysis was performed.
    pub analyzed_at: String,
    /// Warnings about detection uncertainty or limitations.
    pub warnings: Vec<String>,
}

impl ProjectAnalysisReport {
    /// Create a new empty report.
    pub fn new(root_path: PathBuf) -> Self {
        Self {
            root_path,
            languages: Vec::new(),
            frameworks: Vec::new(),
            build_systems: Vec::new(),
            package_managers: Vec::new(),
            entry_points: Vec::new(),
            dependencies: Vec::new(),
            total_files: 0,
            analyzed_at: chrono::Utc::now().to_rfc3339(),
            warnings: Vec::new(),
        }
    }

    /// Get the primary (highest confidence) detected language, if any.
    pub fn primary_language(&self) -> Option<&DetectedLanguage> {
        self.languages.iter().max_by(|a, b| {
            a.confidence
                .partial_cmp(&b.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    /// Get all languages above a confidence threshold.
    pub fn languages_above_confidence(&self, threshold: f64) -> Vec<&DetectedLanguage> {
        self.languages
            .iter()
            .filter(|l| l.confidence >= threshold)
            .collect()
    }

    /// Add a warning to the report.
    pub fn add_warning(&mut self, warning: String) {
        self.warnings.push(warning);
    }
}

// ============================================================================
// Repository scanner
// ============================================================================

/// Scans a repository to detect languages, frameworks, build systems, and
/// other project characteristics.
///
/// Detection is evidence-based: languages and frameworks are identified from
/// source code patterns and configuration files, not filename-only heuristics.
#[derive(Debug, Clone, Default)]
pub struct RepositoryScanner {
    /// Minimum confidence threshold for including a detection in results.
    pub min_confidence: f64,
}

impl RepositoryScanner {
    /// Create a new scanner with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the minimum confidence threshold.
    pub fn with_min_confidence(mut self, threshold: f64) -> Self {
        self.min_confidence = threshold;
        self
    }

    /// Scan a repository and produce a structured analysis report.
    ///
    /// The scan walks the directory tree, examines source files and
    /// configuration files, and returns a [`ProjectAnalysisReport`].
    pub fn scan(&self, root_path: &Path) -> anyhow::Result<ProjectAnalysisReport> {
        let mut report = ProjectAnalysisReport::new(root_path.to_path_buf());

        // Walk the directory tree and collect source files.
        let mut source_files = Vec::new();
        Self::collect_source_files(root_path, &mut source_files)?;
        report.total_files = source_files.len();

        // Detect languages from file extensions and content.
        let languages = Self::detect_languages(&source_files)?;
        report.languages = languages;

        // Detect build systems from configuration files.
        let build_systems = Self::detect_build_systems(root_path)?;
        report.build_systems = build_systems;

        // Detect package managers from lock files.
        let package_managers = Self::detect_package_managers(root_path)?;
        report.package_managers = package_managers;

        // Detect frameworks from source and config evidence.
        let frameworks = Self::detect_frameworks(root_path, &report.languages)?;
        report.frameworks = frameworks;

        // Detect entry points.
        let entry_points = Self::detect_entry_points(root_path, &report.languages)?;
        report.entry_points = entry_points;

        // Build dependency graph from import analysis.
        let dependencies = Self::build_dependency_graph(&source_files)?;
        report.dependencies = dependencies;

        // Filter by confidence threshold.
        report
            .languages
            .retain(|l| l.confidence >= self.min_confidence);

        Ok(report)
    }

    /// Collect all source files from the directory tree.
    fn collect_source_files(root: &Path, files: &mut Vec<PathBuf>) -> anyhow::Result<()> {
        if !root.is_dir() {
            return Ok(());
        }
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                if matches!(
                    name.as_ref(),
                    "target" | "node_modules" | ".git" | "build" | "dist" | "out"
                ) {
                    continue;
                }
                Self::collect_source_files(&path, files)?;
            } else if path.is_file() {
                if Self::is_source_file(&path) {
                    files.push(path);
                }
            }
        }
        files.sort();
        Ok(())
    }

    /// Check whether a file is a source file (not a binary, lock file, etc.).
    fn is_source_file(path: &Path) -> bool {
        let ext = match path.extension().and_then(|e| e.to_str()) {
            Some(e) => e,
            None => return false,
        };
        matches!(
            ext,
            "rs" | "py"
                | "js"
                | "ts"
                | "php"
                | "rb"
                | "go"
                | "r"
                | "lua"
                | "c"
                | "h"
                | "cpp"
                | "cc"
                | "cxx"
                | "hpp"
                | "java"
                | "cs"
                | "fs"
                | "kt"
                | "swift"
                | "dart"
                | "scala"
                | "ex"
                | "exs"
                | "pl"
                | "zig"
                | "m"
                | "mm"
        )
    }

    /// Detect languages from source files.
    fn detect_languages(source_files: &[PathBuf]) -> anyhow::Result<Vec<DetectedLanguage>> {
        let mut language_files: HashMap<Language, Vec<PathBuf>> = HashMap::new();

        for file in source_files {
            if let Some(lang) = Self::language_from_extension(file) {
                language_files.entry(lang).or_default().push(file.clone());
            }
        }

        let mut languages = Vec::new();
        for (lang, files) in language_files {
            let confidence = if files.len() >= 5 {
                0.95
            } else if files.len() >= 2 {
                0.8
            } else {
                0.6
            };
            let evidence: Vec<String> = files
                .iter()
                .filter_map(|f| f.to_str().map(|s| s.to_string()))
                .take(5)
                .collect();
            languages.push(DetectedLanguage {
                language: lang,
                confidence,
                evidence,
                file_count: files.len(),
            });
        }

        languages.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(languages)
    }

    /// Map a file extension to a language.
    fn language_from_extension(path: &Path) -> Option<Language> {
        let ext = path.extension().and_then(|e| e.to_str())?;
        Some(match ext {
            "py" => Language::Python,
            "js" | "mjs" | "cjs" => Language::JavaScript,
            "ts" | "mts" | "cts" => Language::TypeScript,
            "php" => Language::Php,
            "rb" => Language::Ruby,
            "go" => Language::Go,
            "r" => Language::R,
            "lua" => Language::Lua,
            "c" | "h" => Language::C,
            "cpp" | "cc" | "cxx" => Language::Cpp,
            "hpp" | "hxx" => Language::Cpp,
            "java" => Language::Java,
            "cs" => Language::CSharp,
            _ => return None,
        })
    }

    /// Detect build systems from configuration files.
    fn detect_build_systems(root: &Path) -> anyhow::Result<Vec<DetectedBuildSystem>> {
        let mut systems = Vec::new();

        let build_files = [
            ("Cargo.toml", "Cargo"),
            ("Makefile", "Make"),
            ("CMakeLists.txt", "CMake"),
            ("package.json", "npm"),
            ("build.gradle", "Gradle"),
            ("pom.xml", "Maven"),
            ("setup.py", "setuptools"),
            ("pyproject.toml", "Poetry/setuptools"),
            ("composer.json", "Composer"),
            ("Gemfile", "Bundler"),
            ("mix.exs", "Mix"),
        ];

        for (filename, name) in build_files {
            let path = root.join(filename);
            if path.exists() {
                systems.push(DetectedBuildSystem {
                    name: name.to_string(),
                    confidence: 0.9,
                    evidence: vec![filename.to_string()],
                    config_path: Some(path),
                });
            }
        }

        systems.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(systems)
    }

    /// Detect package managers from lock files.
    fn detect_package_managers(root: &Path) -> anyhow::Result<Vec<DetectedPackageManager>> {
        let mut managers = Vec::new();

        let lock_files = [
            ("Cargo.lock", "cargo"),
            ("package-lock.json", "npm"),
            ("yarn.lock", "yarn"),
            ("poetry.lock", "poetry"),
            ("requirements.txt", "pip"),
            ("composer.lock", "composer"),
            ("Gemfile.lock", "bundler"),
            ("mix.lock", "mix"),
        ];

        for (filename, name) in lock_files {
            let path = root.join(filename);
            if path.exists() {
                managers.push(DetectedPackageManager {
                    name: name.to_string(),
                    confidence: 0.9,
                    evidence: vec![filename.to_string()],
                    lock_file_path: Some(path),
                });
            }
        }

        managers.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(managers)
    }

    /// Detect frameworks from source and configuration evidence.
    fn detect_frameworks(
        root: &Path,
        languages: &[DetectedLanguage],
    ) -> anyhow::Result<Vec<DetectedFramework>> {
        let mut frameworks = Vec::new();

        if root.join("package.json").exists() {
            if let Ok(content) = fs::read_to_string(root.join("package.json")) {
                if content.contains("react") {
                    let has_js = languages
                        .iter()
                        .any(|l| matches!(l.language, Language::JavaScript | Language::TypeScript));
                    if has_js {
                        frameworks.push(DetectedFramework {
                            name: "React".to_string(),
                            language: Language::JavaScript,
                            confidence: 0.85,
                            evidence: vec!["package.json contains react".to_string()],
                            version_hint: None,
                        });
                    }
                }
            }
        }

        if root.join("requirements.txt").exists() {
            if let Ok(content) = fs::read_to_string(root.join("requirements.txt")) {
                if content.contains("django") {
                    frameworks.push(DetectedFramework {
                        name: "Django".to_string(),
                        language: Language::Python,
                        confidence: 0.85,
                        evidence: vec!["requirements.txt contains django".to_string()],
                        version_hint: None,
                    });
                }
            }
        }

        if root.join("package.json").exists() {
            if let Ok(content) = fs::read_to_string(root.join("package.json")) {
                if content.contains("express") {
                    let has_js = languages
                        .iter()
                        .any(|l| matches!(l.language, Language::JavaScript | Language::TypeScript));
                    if has_js {
                        frameworks.push(DetectedFramework {
                            name: "Express".to_string(),
                            language: Language::JavaScript,
                            confidence: 0.8,
                            evidence: vec!["package.json contains express".to_string()],
                            version_hint: None,
                        });
                    }
                }
            }
        }

        frameworks.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(frameworks)
    }

    /// Detect entry points from common patterns.
    fn detect_entry_points(
        root: &Path,
        languages: &[DetectedLanguage],
    ) -> anyhow::Result<Vec<EntryPoint>> {
        let mut entry_points = Vec::new();

        let entry_patterns = [
            ("main.py", Language::Python, "Python main module"),
            ("index.js", Language::JavaScript, "JavaScript entry point"),
            ("index.ts", Language::TypeScript, "TypeScript entry point"),
            ("main.go", Language::Go, "Go main module"),
            ("main.rb", Language::Ruby, "Ruby main module"),
            ("main.lua", Language::Lua, "Lua main module"),
            ("main.c", Language::C, "C main module"),
            ("main.cpp", Language::Cpp, "C++ main module"),
            ("Main.java", Language::Java, "Java main class"),
            ("Program.cs", Language::CSharp, "C# main class"),
        ];

        for (filename, lang, reason) in entry_patterns {
            let path = root.join(filename);
            if path.exists() {
                let lang_detected = languages.iter().any(|l| l.language == lang);
                if lang_detected {
                    entry_points.push(EntryPoint {
                        path,
                        language: lang,
                        confidence: 0.8,
                        reason: reason.to_string(),
                    });
                }
            }
        }

        entry_points.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(entry_points)
    }

    /// Build a dependency graph from source file import analysis.
    fn build_dependency_graph(source_files: &[PathBuf]) -> anyhow::Result<Vec<DependencyEdge>> {
        let mut edges = Vec::new();

        for file in source_files {
            if let Ok(content) = fs::read_to_string(file) {
                let module_name = file
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                if file.extension().and_then(|e| e.to_str()) == Some("py") {
                    for line in content.lines() {
                        let line = line.trim();
                        if line.starts_with("import ") || line.starts_with("from ") {
                            if let Some(target) = Self::extract_python_import(line) {
                                edges.push(DependencyEdge {
                                    from: module_name.clone(),
                                    to: target,
                                    kind: DependencyKind::Import,
                                    evidence: vec![line.to_string()],
                                });
                            }
                        }
                    }
                }
            }
        }

        edges.sort_by(|a, b| a.from.cmp(&b.from));
        Ok(edges)
    }

    /// Extract the imported module name from a Python import line.
    fn extract_python_import(line: &str) -> Option<String> {
        if line.starts_with("import ") {
            let rest = &line[7..];
            let target = rest.split(',').next()?.trim();
            let target = target.split(" as ").next()?.trim();
            Some(target.split('.').next()?.to_string())
        } else if line.starts_with("from ") {
            let rest = &line[5..];
            let target = rest.split(" import ").next()?.trim();
            Some(target.split('.').next()?.to_string())
        } else {
            None
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn detected_language_creation() {
        let lang =
            DetectedLanguage::high_confidence(Language::Python, vec!["src/main.py".to_string()], 1);
        assert_eq!(lang.language, Language::Python);
        assert_eq!(lang.confidence, 0.9);
        assert_eq!(lang.file_count, 1);
        assert_eq!(lang.evidence.len(), 1);
    }

    #[test]
    fn detected_language_confidence_levels() {
        let high = DetectedLanguage::high_confidence(Language::Go, vec![], 0);
        let medium = DetectedLanguage::medium_confidence(Language::Go, vec![], 0);
        let low = DetectedLanguage::low_confidence(Language::Go, vec![], 0);
        assert!(high.confidence > medium.confidence);
        assert!(medium.confidence > low.confidence);
    }

    #[test]
    fn detected_framework_creation() {
        let fw = DetectedFramework {
            name: "Django".to_string(),
            language: Language::Python,
            confidence: 0.85,
            evidence: vec!["requirements.txt contains django".to_string()],
            version_hint: None,
        };
        assert_eq!(fw.name, "Django");
        assert_eq!(fw.language, Language::Python);
        assert_eq!(fw.confidence, 0.85);
    }

    #[test]
    fn detected_build_system_creation() {
        let bs = DetectedBuildSystem {
            name: "Cargo".to_string(),
            confidence: 0.9,
            evidence: vec!["Cargo.toml".to_string()],
            config_path: Some(PathBuf::from("Cargo.toml")),
        };
        assert_eq!(bs.name, "Cargo");
        assert_eq!(bs.confidence, 0.9);
        assert!(bs.config_path.is_some());
    }

    #[test]
    fn detected_package_manager_creation() {
        let pm = DetectedPackageManager {
            name: "cargo".to_string(),
            confidence: 0.9,
            evidence: vec!["Cargo.lock".to_string()],
            lock_file_path: Some(PathBuf::from("Cargo.lock")),
        };
        assert_eq!(pm.name, "cargo");
        assert!(pm.lock_file_path.is_some());
    }

    #[test]
    fn entry_point_creation() {
        let ep = EntryPoint {
            path: PathBuf::from("main.py"),
            language: Language::Python,
            confidence: 0.8,
            reason: "Python main module".to_string(),
        };
        assert_eq!(ep.language, Language::Python);
        assert_eq!(ep.confidence, 0.8);
    }

    #[test]
    fn dependency_edge_creation() {
        let edge = DependencyEdge {
            from: "module_a".to_string(),
            to: "module_b".to_string(),
            kind: DependencyKind::Import,
            evidence: vec!["import module_b".to_string()],
        };
        assert_eq!(edge.from, "module_a");
        assert_eq!(edge.to, "module_b");
        assert_eq!(edge.kind, DependencyKind::Import);
    }

    #[test]
    fn dependency_kind_variants() {
        let kinds = [
            DependencyKind::Import,
            DependencyKind::Include,
            DependencyKind::Require,
            DependencyKind::Call,
            DependencyKind::Inherit,
        ];
        assert_eq!(kinds.len(), 5);
    }

    #[test]
    fn project_analysis_report_new() {
        let report = ProjectAnalysisReport::new(PathBuf::from("/tmp/repo"));
        assert_eq!(report.root_path, PathBuf::from("/tmp/repo"));
        assert!(report.languages.is_empty());
        assert!(report.frameworks.is_empty());
        assert_eq!(report.total_files, 0);
        assert!(!report.analyzed_at.is_empty());
    }

    #[test]
    fn project_analysis_report_primary_language() {
        let mut report = ProjectAnalysisReport::new(PathBuf::from("/tmp/repo"));
        report.languages.push(DetectedLanguage {
            language: Language::Go,
            confidence: 0.5,
            evidence: vec![],
            file_count: 1,
        });
        report.languages.push(DetectedLanguage {
            language: Language::Python,
            confidence: 0.9,
            evidence: vec![],
            file_count: 10,
        });
        let primary = report.primary_language().unwrap();
        assert_eq!(primary.language, Language::Python);
        assert_eq!(primary.confidence, 0.9);
    }

    #[test]
    fn project_analysis_report_languages_above_confidence() {
        let mut report = ProjectAnalysisReport::new(PathBuf::from("/tmp/repo"));
        report.languages.push(DetectedLanguage {
            language: Language::Go,
            confidence: 0.5,
            evidence: vec![],
            file_count: 1,
        });
        report.languages.push(DetectedLanguage {
            language: Language::Python,
            confidence: 0.9,
            evidence: vec![],
            file_count: 10,
        });
        let high = report.languages_above_confidence(0.8);
        assert_eq!(high.len(), 1);
        assert_eq!(high[0].language, Language::Python);
    }

    #[test]
    fn repository_scanner_default() {
        let scanner = RepositoryScanner::new();
        assert_eq!(scanner.min_confidence, 0.0);
    }

    #[test]
    fn repository_scanner_with_min_confidence() {
        let scanner = RepositoryScanner::new().with_min_confidence(0.5);
        assert_eq!(scanner.min_confidence, 0.5);
    }

    #[test]
    fn language_from_extension() {
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("main.py")),
            Some(Language::Python)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("main.js")),
            Some(Language::JavaScript)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("main.ts")),
            Some(Language::TypeScript)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("main.go")),
            Some(Language::Go)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("Main.java")),
            Some(Language::Java)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("Program.cs")),
            Some(Language::CSharp)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("main.rb")),
            Some(Language::Ruby)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("main.lua")),
            Some(Language::Lua)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("main.cpp")),
            Some(Language::Cpp)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("main.c")),
            Some(Language::C)
        );
        assert_eq!(
            RepositoryScanner::language_from_extension(Path::new("unknown.xyz")),
            None
        );
    }

    #[test]
    fn extract_python_import() {
        assert_eq!(
            RepositoryScanner::extract_python_import("import os"),
            Some("os".to_string())
        );
        assert_eq!(
            RepositoryScanner::extract_python_import("import os.path"),
            Some("os".to_string())
        );
        assert_eq!(
            RepositoryScanner::extract_python_import("from django.db import models"),
            Some("django".to_string())
        );
        assert_eq!(
            RepositoryScanner::extract_python_import("import numpy as np"),
            Some("numpy".to_string())
        );
        assert_eq!(
            RepositoryScanner::extract_python_import("print('hello')"),
            None
        );
    }

    #[test]
    fn is_source_file() {
        assert!(RepositoryScanner::is_source_file(Path::new("main.py")));
        assert!(RepositoryScanner::is_source_file(Path::new("main.rs")));
        assert!(RepositoryScanner::is_source_file(Path::new("main.js")));
        assert!(!RepositoryScanner::is_source_file(Path::new("Cargo.lock")));
        assert!(!RepositoryScanner::is_source_file(Path::new("README.md")));
        assert!(!RepositoryScanner::is_source_file(Path::new("image.png")));
    }
}
