//! # tarvos-compatibility
//!
//! Compatibility metadata system for Tarvos Universal.
//!
//! This crate provides compatibility reporting, risk classification, and
//! unsupported feature detection for language migration planning. It works
//! with [`tarvos_language_registry::LanguageRegistry`] to generate
//! evidence-based compatibility reports.
//!
//! Design principles:
//! - **Honest reporting**: capabilities are listed only at their verified level.
//! - **Risk-aware**: every unsupported feature gets a risk classification.
//! - **Actionable**: unsupported features include suggested alternatives.

use serde::{Deserialize, Serialize};
use tarvos_language_registry::{
    Capability, CompatibilityLevel, Language, LanguageRegistry, default_registry,
};

// ============================================================================
// Risk classification
// ============================================================================

/// Risk classification for unsupported or partially supported features.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RiskClassification {
    /// Low risk — workaround available, minimal behavioral impact.
    Low,
    /// Medium risk — workaround exists but may affect edge cases.
    Medium,
    /// High risk — significant behavioral changes likely.
    High,
    /// Critical risk — no viable workaround, migration blocked.
    Critical,
    /// Blocked — feature cannot be migrated under any current approach.
    Blocked,
}

impl RiskClassification {
    /// Whether this risk level blocks migration entirely.
    pub fn is_blocking(self) -> bool {
        matches!(self, RiskClassification::Critical | RiskClassification::Blocked)
    }

    /// Whether migration can proceed with this risk level (with caveats).
    pub fn is_migratable(self) -> bool {
        !self.is_blocking()
    }
}

impl std::fmt::Display for RiskClassification {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RiskClassification::Low => write!(f, "low"),
            RiskClassification::Medium => write!(f, "medium"),
            RiskClassification::High => write!(f, "high"),
            RiskClassification::Critical => write!(f, "critical"),
            RiskClassification::Blocked => write!(f, "blocked"),
        }
    }
}

// ============================================================================
// Unsupported feature
// ============================================================================

/// An unsupported or partially supported feature in a language migration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnsupportedFeature {
    /// The language this feature belongs to (source language).
    pub language: Language,
    /// The target language where the feature is missing, if applicable.
    pub target_language: Option<Language>,
    /// The capability that is unsupported.
    pub capability: Capability,
    /// Human-readable description of the unsupported feature.
    pub description: String,
    /// Risk classification for migrating without this feature.
    pub risk: RiskClassification,
    /// Suggested alternative or workaround, if any.
    pub suggested_alternative: Option<String>,
    /// Whether this is a hard block (migration cannot proceed).
    pub is_hard_block: bool,
}

impl UnsupportedFeature {
    /// Create a new unsupported feature entry for a single language.
    pub fn new(
        language: Language,
        capability: Capability,
        description: String,
        risk: RiskClassification,
        suggested_alternative: Option<String>,
    ) -> Self {
        let is_hard_block = risk.is_blocking();
        Self {
            language,
            target_language: None,
            capability,
            description,
            risk,
            suggested_alternative,
            is_hard_block,
        }
    }

    /// Create a new unsupported feature entry for a source-to-target migration path.
    pub fn new_for_migration(
        source_language: Language,
        target_language: Language,
        capability: Capability,
        description: String,
        risk: RiskClassification,
        suggested_alternative: Option<String>,
    ) -> Self {
        let is_hard_block = risk.is_blocking();
        Self {
            language: source_language,
            target_language: Some(target_language),
            capability,
            description,
            risk,
            suggested_alternative,
            is_hard_block,
        }
    }
}

// ============================================================================
// Compatibility report
// ============================================================================

/// A compatibility report for a language migration path.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityReport {
    /// Source language.
    pub source_language: Language,
    /// Target language.
    pub target_language: Language,
    /// Overall compatibility level for the migration path.
    pub overall_level: CompatibilityLevel,
    /// Per-capability compatibility levels for the source language.
    pub source_capabilities: Vec<(Capability, CompatibilityLevel)>,
    /// Per-capability compatibility levels for the target language.
    pub target_capabilities: Vec<(Capability, CompatibilityLevel)>,
    /// Unsupported features detected.
    pub unsupported_features: Vec<UnsupportedFeature>,
    /// Whether the migration can proceed (no hard blocks).
    pub can_proceed: bool,
    /// Overall risk classification.
    pub overall_risk: RiskClassification,
}

impl CompatibilityReport {
    /// Create a new compatibility report from registry data.
    pub fn new(
        source_language: Language,
        target_language: Language,
        registry: &LanguageRegistry,
    ) -> Self {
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

        let source_capabilities: Vec<(Capability, CompatibilityLevel)> = all_capabilities
            .iter()
            .map(|cap| (*cap, registry.capability_level(source_language, *cap)))
            .collect();

        let target_capabilities: Vec<(Capability, CompatibilityLevel)> = all_capabilities
            .iter()
            .map(|cap| (*cap, registry.capability_level(target_language, *cap)))
            .collect();

        let mut unsupported_features = Vec::new();
        let mut overall_level = CompatibilityLevel::Verified;
        let mut overall_risk = RiskClassification::Low;

        for (cap, level) in &source_capabilities {
            if *level == CompatibilityLevel::None || *level == CompatibilityLevel::Blocked {
                unsupported_features.push(UnsupportedFeature::new(
                    source_language,
                    *cap,
                    format!(
                        "{} is not supported for {}",
                        cap.description(),
                        source_language
                    ),
                    RiskClassification::Blocked,
                    Some(
                        "Use --python-fallback or implement the missing frontend".to_string(),
                    ),
                ));
                overall_level = CompatibilityLevel::Blocked;
                overall_risk = RiskClassification::Blocked;
            } else if *level == CompatibilityLevel::Planned {
                unsupported_features.push(UnsupportedFeature::new(
                    source_language,
                    *cap,
                    format!(
                        "{} is planned but not yet implemented for {}",
                        cap.description(),
                        source_language
                    ),
                    RiskClassification::High,
                    Some("Implement the missing frontend".to_string()),
                ));
                if overall_level > CompatibilityLevel::Planned {
                    overall_level = CompatibilityLevel::Planned;
                }
                if overall_risk < RiskClassification::High {
                    overall_risk = RiskClassification::High;
                }
            }
        }

        for (cap, level) in &target_capabilities {
            if *level == CompatibilityLevel::None || *level == CompatibilityLevel::Blocked {
                unsupported_features.push(UnsupportedFeature::new(
                    target_language,
                    *cap,
                    format!(
                        "{} is not supported for {}",
                        cap.description(),
                        target_language
                    ),
                    RiskClassification::Blocked,
                    Some("Implement the missing backend".to_string()),
                ));
                overall_level = CompatibilityLevel::Blocked;
                overall_risk = RiskClassification::Blocked;
            } else if *level == CompatibilityLevel::Planned {
                unsupported_features.push(UnsupportedFeature::new(
                    target_language,
                    *cap,
                    format!(
                        "{} is planned but not yet implemented for {}",
                        cap.description(),
                        target_language
                    ),
                    RiskClassification::High,
                    Some("Implement the missing backend".to_string()),
                ));
                if overall_level > CompatibilityLevel::Planned {
                    overall_level = CompatibilityLevel::Planned;
                }
                if overall_risk < RiskClassification::High {
                    overall_risk = RiskClassification::High;
                }
            }
        }

        let can_proceed = overall_level >= CompatibilityLevel::Compatible;

        Self {
            source_language,
            target_language,
            overall_level,
            source_capabilities,
            target_capabilities,
            unsupported_features,
            can_proceed,
            overall_risk,
        }
    }

    /// Get all hard-blocking unsupported features.
    pub fn hard_blocks(&self) -> Vec<&UnsupportedFeature> {
        self.unsupported_features
            .iter()
            .filter(|f| f.is_hard_block)
            .collect()
    }

    /// Get a summary string for the report.
    pub fn summary(&self) -> String {
        format!(
            "{} -> {}: {} (risk: {}, can_proceed: {})",
            self.source_language,
            self.target_language,
            self.overall_level,
            self.overall_risk,
            self.can_proceed
        )
    }
}

// ============================================================================
// Compatibility reporter
// ============================================================================

/// Generates compatibility reports from language registry data.
#[derive(Debug, Clone, Default)]
pub struct CompatibilityReporter {
    registry: LanguageRegistry,
}

impl CompatibilityReporter {
    /// Create a new reporter with the given registry.
    pub fn new(registry: LanguageRegistry) -> Self {
        Self { registry }
    }

    /// Create a reporter with the default registry (all 12 languages at Planned).
    pub fn default_with_registry() -> Self {
        Self::new(default_registry())
    }

    /// Generate a compatibility report for a source-to-target migration path.
    pub fn report(&self, source: Language, target: Language) -> CompatibilityReport {
        CompatibilityReport::new(source, target, &self.registry)
    }

    /// Get the compatibility level for a (language, capability) pair.
    pub fn capability_level(
        &self,
        language: Language,
        capability: Capability,
    ) -> CompatibilityLevel {
        self.registry.capability_level(language, capability)
    }

    /// Set the compatibility level for a (language, capability) pair.
    pub fn set_capability_level(
        &mut self,
        language: Language,
        capability: Capability,
        level: CompatibilityLevel,
    ) {
        self.registry
            .set_capability_level(language, capability, level, None);
    }

    /// List all languages known to the registry.
    pub fn languages(&self) -> Vec<Language> {
        self.registry.languages()
    }

    /// Check whether a language has a given capability at or above a level.
    pub fn has_capability(
        &self,
        language: Language,
        capability: Capability,
        min_level: CompatibilityLevel,
    ) -> bool {
        self.registry
            .capability_level(language, capability)
            >= min_level
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_classification_ordering() {
        assert!(RiskClassification::Blocked > RiskClassification::Critical);
        assert!(RiskClassification::Critical > RiskClassification::High);
        assert!(RiskClassification::High > RiskClassification::Medium);
        assert!(RiskClassification::Medium > RiskClassification::Low);
    }

    #[test]
    fn risk_classification_blocking() {
        assert!(RiskClassification::Critical.is_blocking());
        assert!(RiskClassification::Blocked.is_blocking());
        assert!(!RiskClassification::High.is_blocking());
        assert!(!RiskClassification::Medium.is_blocking());
        assert!(!RiskClassification::Low.is_blocking());
    }

    #[test]
    fn risk_classification_migratable() {
        assert!(RiskClassification::Low.is_migratable());
        assert!(RiskClassification::Medium.is_migratable());
        assert!(RiskClassification::High.is_migratable());
        assert!(!RiskClassification::Critical.is_migratable());
        assert!(!RiskClassification::Blocked.is_migratable());
    }

    #[test]
    fn unsupported_feature_new() {
        let feature = UnsupportedFeature::new(
            Language::Python,
            Capability::Parsing,
            "Parser not yet implemented".to_string(),
            RiskClassification::High,
            Some("Use rustpython-parser".to_string()),
        );
        assert_eq!(feature.language, Language::Python);
        assert_eq!(feature.capability, Capability::Parsing);
        assert_eq!(feature.risk, RiskClassification::High);
        assert!(!feature.is_hard_block);
        assert_eq!(
            feature.suggested_alternative,
            Some("Use rustpython-parser".to_string())
        );
    }

    #[test]
    fn unsupported_feature_hard_block() {
        let feature = UnsupportedFeature::new(
            Language::Go,
            Capability::CodeGeneration,
            "No Go backend".to_string(),
            RiskClassification::Blocked,
            None,
        );
        assert!(feature.is_hard_block);
    }

    #[test]
    fn compatibility_report_default_all_planned() {
        let reporter = CompatibilityReporter::default_with_registry();
        let report = reporter.report(Language::Python, Language::Go);

        // All capabilities are Planned in the default registry.
        assert_eq!(report.overall_level, CompatibilityLevel::Planned);
        assert!(!report.can_proceed);
        assert_eq!(report.overall_risk, RiskClassification::High);
        assert_eq!(report.source_language, Language::Python);
        assert_eq!(report.target_language, Language::Go);
        // Unsupported features exist for all Planned capabilities.
        assert!(!report.unsupported_features.is_empty());
        // No hard blocks (Planned is not a blocking risk).
        assert!(report.hard_blocks().is_empty());
    }

    #[test]
    fn compatibility_report_summary() {
        let reporter = CompatibilityReporter::default_with_registry();
        let report = reporter.report(Language::Python, Language::Go);
        let summary = report.summary();
        assert!(summary.contains("Python -> Go"));
        assert!(summary.contains("planned"));
    }

    #[test]
    fn reporter_capability_level() {
        let mut reporter = CompatibilityReporter::default_with_registry();
        assert_eq!(
            reporter.capability_level(Language::Python, Capability::Parsing),
            CompatibilityLevel::Planned
        );

        reporter.set_capability_level(
            Language::Python,
            Capability::Parsing,
            CompatibilityLevel::Verified,
        );
        assert_eq!(
            reporter.capability_level(Language::Python, Capability::Parsing),
            CompatibilityLevel::Verified
        );
    }

    #[test]
    fn reporter_has_capability() {
        let reporter = CompatibilityReporter::default_with_registry();
        assert!(reporter.has_capability(
            Language::Python,
            Capability::Parsing,
            CompatibilityLevel::Planned
        ));
        assert!(!reporter.has_capability(
            Language::Python,
            Capability::Parsing,
            CompatibilityLevel::Verified
        ));
    }

    #[test]
    fn reporter_languages() {
        let reporter = CompatibilityReporter::default_with_registry();
        let langs = reporter.languages();
        assert_eq!(langs.len(), 12);
    }
}
