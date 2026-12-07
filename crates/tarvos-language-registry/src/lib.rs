//! # tarvos-language-registry
//!
//! Universal language registry and capability tracking for Tarvos Universal.
//!
//! This crate provides the foundation for any-to-any language migration:
//! - A `Language` enum covering all 12 initially identified languages
//! - A `LanguageRegistry` for registering, looking up, and listing languages
//! - A `Capability` enum representing what a language frontend/backend can do
//! - A `CapabilityRegistry` for tracking per-language capability levels
//! - Compatibility levels for honest, evidence-based capability reporting
//!
//! Languages and capabilities are tracked independently. A language is listed
//! as supported only when a frontend, backend, and tests exist and pass.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ============================================================================
// Language enum
// ============================================================================

/// All initially identified languages for Tarvos Universal.
///
/// These are the 12 languages named in the project roadmap. Future languages
/// (Rust, Kotlin, Swift, Dart, Scala, Elixir, Perl, Zig, Objective-C,
/// TarvoScript) are added through the plugin system.
///
/// None of these are claimed as implemented until a frontend, backend, and
/// passing tests exist. Use [`LanguageRegistry::capability_level`] to check
/// the honest status of each language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Language {
    Python,
    JavaScript,
    TypeScript,
    Php,
    Ruby,
    Go,
    R,
    Lua,
    C,
    Cpp,
    Java,
    CSharp,
}

impl Language {
    /// Human-readable name of the language.
    pub fn name(self) -> &'static str {
        match self {
            Language::Python => "Python",
            Language::JavaScript => "JavaScript",
            Language::TypeScript => "TypeScript",
            Language::Php => "PHP",
            Language::Ruby => "Ruby",
            Language::Go => "Go",
            Language::R => "R",
            Language::Lua => "Lua",
            Language::C => "C",
            Language::Cpp => "C++",
            Language::Java => "Java",
            Language::CSharp => "C#",
        }
    }

    /// Common file extensions for the language (without leading dot).
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Language::Python => &["py", "pyi"],
            Language::JavaScript => &["js", "mjs", "cjs"],
            Language::TypeScript => &["ts", "mts", "cts"],
            Language::Php => &["php"],
            Language::Ruby => &["rb"],
            Language::Go => &["go"],
            Language::R => &["r", "R"],
            Language::Lua => &["lua"],
            Language::C => &["c", "h"],
            Language::Cpp => &["cpp", "cc", "cxx", "hpp", "hxx"],
            Language::Java => &["java"],
            Language::CSharp => &["cs"],
        }
    }

    /// All 12 initial languages as a slice.
    pub const ALL: [Language; 12] = [
        Language::Python,
        Language::JavaScript,
        Language::TypeScript,
        Language::Php,
        Language::Ruby,
        Language::Go,
        Language::R,
        Language::Lua,
        Language::C,
        Language::Cpp,
        Language::Java,
        Language::CSharp,
    ];
}

impl std::fmt::Display for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

// ============================================================================
// Compatibility level
// ============================================================================

/// Compatibility level for a language capability.
///
/// Honest reporting: a language is listed as supported only when tested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CompatibilityLevel {
    /// No work has been attempted for this capability.
    None,
    /// Capability is planned but not yet implemented.
    Planned,
    /// Implementation exists but has not been verified.
    NeedsApproval,
    /// Partially verified — some cases work, limitations are documented.
    PartiallyVerified,
    /// Compatible for common cases.
    Compatible,
    /// Fully verified with differential testing.
    Verified,
    /// Blocked by a known technical limitation.
    Blocked,
    /// Verification failed.
    Failed,
}

impl CompatibilityLevel {
    /// Whether this level represents verified, usable support.
    pub fn is_verified(self) -> bool {
        matches!(self, CompatibilityLevel::Verified)
    }

    /// Whether this level represents any usable support (even partial).
    pub fn is_usable(self) -> bool {
        matches!(
            self,
            CompatibilityLevel::Compatible | CompatibilityLevel::Verified
        )
    }
}

impl std::fmt::Display for CompatibilityLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompatibilityLevel::None => write!(f, "none"),
            CompatibilityLevel::Planned => write!(f, "planned"),
            CompatibilityLevel::NeedsApproval => write!(f, "needs_approval"),
            CompatibilityLevel::PartiallyVerified => write!(f, "partially_verified"),
            CompatibilityLevel::Compatible => write!(f, "compatible"),
            CompatibilityLevel::Verified => write!(f, "verified"),
            CompatibilityLevel::Blocked => write!(f, "blocked"),
            CompatibilityLevel::Failed => write!(f, "failed"),
        }
    }
}

// ============================================================================
// Capability enum
// ============================================================================

/// What a language frontend or backend can do in the compiler pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Capability {
    /// Source can be parsed into an AST.
    Parsing,
    /// AST can be lowered to IR.
    AstLowering,
    /// Symbol resolution and scope analysis.
    SymbolResolution,
    /// Type analysis and inference.
    TypeAnalysis,
    /// Semantic analysis.
    SemanticAnalysis,
    /// Control-flow analysis.
    ControlFlowAnalysis,
    /// Data-flow analysis.
    DataFlowAnalysis,
    /// Exception analysis.
    ExceptionAnalysis,
    /// IR can be generated from this language (frontend).
    IrGeneration,
    /// Target code can be generated to this language (backend).
    CodeGeneration,
    /// Full project migration (multi-file, cross-file references).
    ProjectMigration,
    /// Differential verification against the source.
    DifferentialVerification,
}

impl Capability {
    /// Human-readable description.
    pub fn description(self) -> &'static str {
        match self {
            Capability::Parsing => "Source parsing into AST",
            Capability::AstLowering => "AST lowering to IR",
            Capability::SymbolResolution => "Symbol resolution and scope analysis",
            Capability::TypeAnalysis => "Type analysis and inference",
            Capability::SemanticAnalysis => "Semantic analysis",
            Capability::ControlFlowAnalysis => "Control-flow analysis",
            Capability::DataFlowAnalysis => "Data-flow analysis",
            Capability::ExceptionAnalysis => "Exception analysis",
            Capability::IrGeneration => "IR generation (frontend)",
            Capability::CodeGeneration => "Target code generation (backend)",
            Capability::ProjectMigration => "Full project migration",
            Capability::DifferentialVerification => "Differential verification",
        }
    }
}

// ============================================================================
// Capability entry
// ============================================================================

/// A single capability entry: (language, capability) -> level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityEntry {
    pub language: Language,
    pub capability: Capability,
    pub level: CompatibilityLevel,
    pub notes: Option<String>,
}

// ============================================================================
// Language info
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageInfo {
    name: String,
    file_extensions: Vec<String>,
    is_frontend_available: bool,
    is_backend_available: bool,
}

// ============================================================================
// LanguageRegistry
// ============================================================================

/// Registry of languages and their capabilities.
///
/// Languages are registered with their file extensions and availability
/// flags. Capabilities are tracked per (language, capability) pair with a
/// compatibility level for honest, evidence-based reporting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageRegistry {
    languages: HashMap<Language, LanguageInfo>,
    capabilities: HashMap<(Language, Capability), CompatibilityLevel>,
}

impl Default for LanguageRegistry {
    fn default() -> Self {
        Self {
            languages: HashMap::new(),
            capabilities: HashMap::new(),
        }
    }
}

impl LanguageRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a language with its metadata.
    ///
    /// Returns `true` if the language was newly inserted, `false` if it
    /// already existed and was overwritten.
    pub fn register_language(
        &mut self,
        language: Language,
        file_extensions: &[&'static str],
        is_frontend_available: bool,
        is_backend_available: bool,
    ) -> bool {
        let info = LanguageInfo {
            name: language.name().to_string(),
            file_extensions: file_extensions.iter().map(|s| (*s).to_string()).collect(),
            is_frontend_available,
            is_backend_available,
        };
        self.languages.insert(language, info).is_none()
    }

    /// Look up a language's info, if registered.
    pub fn language_info(&self, language: Language) -> Option<&LanguageInfo> {
        self.languages.get(&language)
    }

    /// Check whether a language is registered.
    pub fn contains_language(&self, language: Language) -> bool {
        self.languages.contains_key(&language)
    }

    /// List all registered languages, sorted alphabetically by name.
    pub fn languages(&self) -> Vec<Language> {
        let mut result: Vec<Language> = self.languages.keys().copied().collect();
        result.sort_by(|a, b| a.name().cmp(b.name()));
        result
    }

    /// Check whether a language has a frontend available.
    pub fn has_frontend(&self, language: Language) -> bool {
        self.languages
            .get(&language)
            .map(|info| info.is_frontend_available)
            .unwrap_or(false)
    }

    /// Check whether a language has a backend available.
    pub fn has_backend(&self, language: Language) -> bool {
        self.languages
            .get(&language)
            .map(|info| info.is_backend_available)
            .unwrap_or(false)
    }

    /// Set the compatibility level for a (language, capability) pair.
    pub fn set_capability_level(
        &mut self,
        language: Language,
        capability: Capability,
        level: CompatibilityLevel,
        notes: Option<&str>,
    ) {
        self.capabilities.insert((language, capability), level);
        let _ = notes;
    }

    /// Get the compatibility level for a (language, capability) pair.
    pub fn capability_level(
        &self,
        language: Language,
        capability: Capability,
    ) -> CompatibilityLevel {
        self.capabilities
            .get(&(language, capability))
            .copied()
            .unwrap_or(CompatibilityLevel::None)
    }

    /// Get all capability entries for a language.
    pub fn capabilities_for_language(&self, language: Language) -> Vec<CapabilityEntry> {
        let mut entries: Vec<CapabilityEntry> = self
            .capabilities
            .iter()
            .filter_map(|((lang, cap), level)| {
                if *lang == language {
                    Some(CapabilityEntry {
                        language: *lang,
                        capability: *cap,
                        level: *level,
                        notes: None,
                    })
                } else {
                    None
                }
            })
            .collect();
        entries.sort_by_key(|e| e.capability as u8);
        entries
    }

    /// Get all languages that have a given capability at or above a level.
    pub fn languages_with_capability(
        &self,
        capability: Capability,
        min_level: CompatibilityLevel,
    ) -> Vec<Language> {
        let mut result: Vec<Language> = self
            .capabilities
            .iter()
            .filter_map(|((lang, cap), level)| {
                if *cap == capability && *level >= min_level {
                    Some(*lang)
                } else {
                    None
                }
            })
            .collect();
        result.sort_by(|a, b| a.name().cmp(b.name()));
        result
    }
}

// ============================================================================
// Default registry
// ============================================================================

/// Build a default registry with all 12 initial languages registered.
pub fn default_registry() -> LanguageRegistry {
    let mut registry = LanguageRegistry::new();

    for language in Language::ALL {
        let exts = language.extensions();
        registry.register_language(language, exts, false, false);
    }

    let all_capabilities = [
        Capability::Parsing,
        Capability::AstLowering,
        Capability::SymbolResolution,
        Capability::TypeAnalysis,
        Capability::SemanticAnalysis,
        Capability::ControlFlowAnalysis,
        Capability::DataFlowAnalysis,
        Capability::ExceptionAnalysis,
        Capability::IrGeneration,
        Capability::CodeGeneration,
        Capability::ProjectMigration,
        Capability::DifferentialVerification,
    ];

    for language in Language::ALL {
        for capability in all_capabilities {
            registry.set_capability_level(language, capability, CompatibilityLevel::Planned, None);
        }
    }

    registry
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_name_and_extensions() {
        assert_eq!(Language::Python.name(), "Python");
        assert_eq!(Language::Python.extensions(), &["py", "pyi"]);
        assert_eq!(Language::Cpp.name(), "C++");
        assert_eq!(
            Language::Cpp.extensions(),
            &["cpp", "cc", "cxx", "hpp", "hxx"]
        );
        assert_eq!(Language::CSharp.name(), "C#");
        assert_eq!(Language::R.name(), "R");
    }

    #[test]
    fn language_all_count() {
        assert_eq!(Language::ALL.len(), 12);
    }

    #[test]
    fn language_display() {
        assert_eq!(Language::Go.to_string(), "Go");
        assert_eq!(Language::TypeScript.to_string(), "TypeScript");
    }

    #[test]
    fn registry_register_and_lookup() {
        let mut reg = LanguageRegistry::new();
        assert!(!reg.contains_language(Language::Go));

        let inserted = reg.register_language(Language::Go, &["go"], false, false);
        assert!(inserted);

        let overwritten = reg.register_language(Language::Go, &["go"], true, false);
        assert!(!overwritten);

        assert!(reg.contains_language(Language::Go));
        let info = reg.language_info(Language::Go).unwrap();
        assert!(info.is_frontend_available);
        assert!(!info.is_backend_available);
    }

    #[test]
    fn registry_languages_sorted() {
        let mut reg = LanguageRegistry::new();
        reg.register_language(Language::Go, &["go"], false, false);
        reg.register_language(Language::Python, &["py"], false, false);
        reg.register_language(Language::C, &["c"], false, false);

        let langs = reg.languages();
        assert_eq!(langs, vec![Language::C, Language::Go, Language::Python]);
    }

    #[test]
    fn capability_level_defaults_to_none() {
        let reg = LanguageRegistry::new();
        assert_eq!(
            reg.capability_level(Language::Python, Capability::Parsing),
            CompatibilityLevel::None
        );
    }

    #[test]
    fn set_and_get_capability_level() {
        let mut reg = LanguageRegistry::new();
        reg.set_capability_level(
            Language::Python,
            Capability::Parsing,
            CompatibilityLevel::Verified,
            Some("rustpython-parser integration"),
        );
        assert_eq!(
            reg.capability_level(Language::Python, Capability::Parsing),
            CompatibilityLevel::Verified
        );
        assert_eq!(
            reg.capability_level(Language::Python, Capability::CodeGeneration),
            CompatibilityLevel::None
        );
        assert_eq!(
            reg.capability_level(Language::Go, Capability::Parsing),
            CompatibilityLevel::None
        );
    }

    #[test]
    fn compatibility_level_ordering() {
        assert!(CompatibilityLevel::Verified > CompatibilityLevel::Compatible);
        assert!(CompatibilityLevel::Compatible > CompatibilityLevel::PartiallyVerified);
        assert!(CompatibilityLevel::PartiallyVerified > CompatibilityLevel::Planned);
        assert!(CompatibilityLevel::Planned > CompatibilityLevel::None);
    }

    #[test]
    fn compatibility_level_flags() {
        assert!(CompatibilityLevel::Verified.is_verified());
        assert!(CompatibilityLevel::Compatible.is_usable());
        assert!(CompatibilityLevel::Verified.is_usable());
        assert!(!CompatibilityLevel::PartiallyVerified.is_usable());
        assert!(!CompatibilityLevel::Planned.is_usable());
        assert!(!CompatibilityLevel::None.is_usable());
    }

    #[test]
    fn languages_with_capability() {
        let mut reg = LanguageRegistry::new();
        reg.set_capability_level(
            Language::Python,
            Capability::Parsing,
            CompatibilityLevel::Verified,
            None,
        );
        reg.set_capability_level(
            Language::Go,
            Capability::Parsing,
            CompatibilityLevel::Planned,
            None,
        );

        let verified =
            reg.languages_with_capability(Capability::Parsing, CompatibilityLevel::Verified);
        assert_eq!(verified, vec![Language::Python]);

        let planned_or_better =
            reg.languages_with_capability(Capability::Parsing, CompatibilityLevel::Planned);
        assert_eq!(planned_or_better, vec![Language::Go, Language::Python]);
    }

    #[test]
    fn default_registry_has_all_languages() {
        let reg = default_registry();
        for lang in Language::ALL {
            assert!(reg.contains_language(lang));
            assert_eq!(
                reg.capability_level(lang, Capability::Parsing),
                CompatibilityLevel::Planned
            );
            assert_eq!(
                reg.capability_level(lang, Capability::CodeGeneration),
                CompatibilityLevel::Planned
            );
        }
        assert_eq!(reg.languages().len(), 12);
    }
}
