//! # tarvos-migration-planner
//!
//! Migration planning engine for Tarvos Universal.
//!
//! This crate provides transformation planning for source-to-target language
//! migration. It performs capability gap analysis between languages, generates
//! ordered transformation steps, and classifies risk for each step.
//!
//! Design principles:
//! - **Deterministic planning**: same inputs always produce the same plan.
//! - **Capability-aware**: plans are based on actual language capabilities.
//! - **Risk-classified**: every step gets an explicit risk classification.
//! - **Semantic assumptions documented**: every transformation states its assumptions.

use serde::{Deserialize, Serialize};
use tarvos_compatibility::{RiskClassification, UnsupportedFeature};
use tarvos_language_registry::{Capability, CompatibilityLevel, Language};
use tarvos_project_intelligence::ProjectAnalysisReport;

// ============================================================================
// Transformation step
// ============================================================================

/// A single transformation step in a migration plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformationStep {
    /// Unique step identifier within the plan.
    pub id: String,
    /// Human-readable description of what this step does.
    pub description: String,
    /// The capability being transformed.
    pub capability: Capability,
    /// Input requirements that must be satisfied before this step.
    pub input_requirements: Vec<String>,
    /// Output requirements that this step guarantees.
    pub output_requirements: Vec<String>,
    /// Semantic assumptions made by this transformation.
    pub semantic_assumptions: Vec<String>,
    /// Risk classification for this step.
    pub risk: RiskClassification,
    /// Whether this step can be automatically performed.
    pub automatic: bool,
    /// Suggested manual intervention, if automatic is false.
    pub manual_intervention: Option<String>,
    /// Compatibility level achieved after this step.
    pub achieved_level: CompatibilityLevel,
}

impl TransformationStep {
    /// Create a new transformation step.
    pub fn new(
        id: String,
        description: String,
        capability: Capability,
        input_requirements: Vec<String>,
        output_requirements: Vec<String>,
        semantic_assumptions: Vec<String>,
        risk: RiskClassification,
        automatic: bool,
        achieved_level: CompatibilityLevel,
    ) -> Self {
        Self {
            id,
            description,
            capability,
            input_requirements,
            output_requirements,
            semantic_assumptions,
            risk,
            automatic,
            manual_intervention: if automatic {
                None
            } else {
                Some("Manual review required".to_string())
            },
            achieved_level,
        }
    }

    /// Whether this step is a hard blocker (cannot proceed without manual intervention).
    pub fn is_blocking(&self) -> bool {
        self.risk.is_blocking() && !self.automatic
    }
}

// ============================================================================
// Transformation plan
// ============================================================================

/// A complete migration plan from a source language to a target language.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformationPlan {
    /// Unique plan identifier.
    pub id: String,
    /// Source language.
    pub source_language: Language,
    /// Target language.
    pub target_language: Language,
    /// Ordered transformation steps.
    pub steps: Vec<TransformationStep>,
    /// Overall plan risk (highest risk among steps).
    pub overall_risk: RiskClassification,
    /// Whether the plan can proceed automatically.
    pub automatic: bool,
    /// Overall compatibility level achieved.
    pub achieved_level: CompatibilityLevel,
    /// Capability gaps identified during planning.
    pub capability_gaps: Vec<CapabilityGap>,
    /// Estimated effort level (qualitative).
    pub estimated_effort: EffortLevel,
}

/// Qualitative effort level for a migration plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffortLevel {
    Minimal,
    Moderate,
    Significant,
    Major,
}

impl EffortLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            EffortLevel::Minimal => "minimal",
            EffortLevel::Moderate => "moderate",
            EffortLevel::Significant => "significant",
            EffortLevel::Major => "major",
        }
    }
}

/// A capability gap between source and target languages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityGap {
    pub capability: Capability,
    pub source_level: CompatibilityLevel,
    pub target_level: CompatibilityLevel,
    pub gap_description: String,
    pub risk: RiskClassification,
}

impl TransformationPlan {
    /// Create a new empty transformation plan.
    pub fn new(id: String, source_language: Language, target_language: Language) -> Self {
        Self {
            id,
            source_language,
            target_language,
            steps: Vec::new(),
            overall_risk: RiskClassification::Low,
            automatic: true,
            achieved_level: CompatibilityLevel::None,
            capability_gaps: Vec::new(),
            estimated_effort: EffortLevel::Minimal,
        }
    }

    /// Add a step to the plan.
    pub fn add_step(&mut self, step: TransformationStep) {
        let step_risk = step.risk;
        if step_risk > self.overall_risk {
            self.overall_risk = step_risk;
        }
        if !step.automatic {
            self.automatic = false;
        }
        if step.achieved_level > self.achieved_level {
            self.achieved_level = step.achieved_level;
        }
        self.steps.push(step);
        self.recalculate_effort();
    }

    /// Get all blocking steps.
    pub fn blocking_steps(&self) -> Vec<&TransformationStep> {
        self.steps.iter().filter(|s| s.is_blocking()).collect()
    }

    /// Get steps requiring manual intervention.
    pub fn manual_steps(&self) -> Vec<&TransformationStep> {
        self.steps.iter().filter(|s| !s.automatic).collect()
    }

    /// Recalculate estimated effort based on steps and gaps.
    fn recalculate_effort(&mut self) {
        let step_count = self.steps.len();
        let manual_count = self.manual_steps().len();
        let gap_count = self.capability_gaps.len();

        self.estimated_effort = if gap_count == 0 && manual_count == 0 && step_count <= 3 {
            EffortLevel::Minimal
        } else if gap_count <= 2 && manual_count <= 1 && step_count <= 6 {
            EffortLevel::Moderate
        } else if gap_count <= 5 && manual_count <= 3 {
            EffortLevel::Significant
        } else {
            EffortLevel::Major
        };
    }

    /// Get a summary string for the plan.
    pub fn summary(&self) -> String {
        format!(
            "{} -> {}: {} steps, risk={}, effort={}, automatic={}",
            self.source_language,
            self.target_language,
            self.steps.len(),
            self.overall_risk,
            self.estimated_effort.as_str(),
            self.automatic
        )
    }

    /// Convert this transformation plan into a [`MigrationManifest`]
    /// for persistence in the migration state system.
    pub fn to_manifest(
        &self,
        source_path: std::path::PathBuf,
    ) -> tarvos_migration_state::MigrationManifest {
        let mut manifest = tarvos_migration_state::MigrationManifest::new(
            self.id.clone(),
            source_path,
            self.source_language,
            self.target_language,
        );

        let status = match self.overall_risk {
            tarvos_compatibility::RiskClassification::Critical => {
                tarvos_migration_state::MigrationStatus::Blocked
            }
            tarvos_compatibility::RiskClassification::High => {
                tarvos_migration_state::MigrationStatus::NeedsApproval
            }
            tarvos_compatibility::RiskClassification::Medium => {
                tarvos_migration_state::MigrationStatus::PartiallyVerified
            }
            tarvos_compatibility::RiskClassification::Low => {
                if self.automatic {
                    tarvos_migration_state::MigrationStatus::Compatible
                } else {
                    tarvos_migration_state::MigrationStatus::NeedsApproval
                }
            }
            tarvos_compatibility::RiskClassification::Blocked => {
                tarvos_migration_state::MigrationStatus::Blocked
            }
        };
        manifest.set_status(status);

        for step in &self.steps {
            manifest.add_evidence(format!(
                "Step {}: {} (risk={}, automatic={})",
                step.id, step.description, step.risk, step.automatic
            ));
        }

        for gap in &self.capability_gaps {
            manifest.add_evidence(format!(
                "Capability gap: {:?} at {:?} in source, need {:?} in target",
                gap.capability, gap.source_level, gap.target_level
            ));
        }

        manifest
    }
}

// ============================================================================
// Migration planner
// ============================================================================

/// Generates migration plans by analyzing capability gaps between languages.
#[derive(Debug, Clone, Default)]
pub struct MigrationPlanner {}

impl MigrationPlanner {
    /// Create a new planner.
    pub fn new() -> Self {
        Self::default()
    }

    /// Generate a migration plan from source to target language.
    ///
    /// Analyzes capability gaps using the provided compatibility data and
    /// produces an ordered plan with risk-classified transformation steps.
    pub fn plan(
        &self,
        id: &str,
        source: Language,
        target: Language,
        compatibility: &tarvos_compatibility::CompatibilityReporter,
    ) -> TransformationPlan {
        let mut plan = TransformationPlan::new(id.to_string(), source, target);

        // Analyze capability gaps for all capabilities.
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

        for cap in all_capabilities {
            let source_level = compatibility.capability_level(source, cap);
            let target_level = compatibility.capability_level(target, cap);

            if source_level < target_level {
                // Gap: source doesn't have what target needs.
                let gap = CapabilityGap {
                    capability: cap,
                    source_level,
                    target_level,
                    gap_description: format!(
                        "{} at {:?} in source, need {:?} in target",
                        cap.description(),
                        source_level,
                        target_level
                    ),
                    risk: Self::gap_risk(source_level, target_level),
                };
                plan.capability_gaps.push(gap);
            }
        }

        // Generate transformation steps based on gaps.
        let gaps = plan.capability_gaps.clone();
        Self::generate_steps(&mut plan, source, target, &gaps);

        plan
    }

    /// Generate a migration plan from a [`ProjectAnalysisReport`].
    ///
    /// Uses the detected languages from the scan to inform source/target
    /// selection, and the dependency graph to record cross-module references
    /// in the plan's evidence.
    pub fn plan_from_scan(
        &self,
        id: &str,
        report: &ProjectAnalysisReport,
        target: Language,
        compatibility: &tarvos_compatibility::CompatibilityReporter,
    ) -> TransformationPlan {
        let source = report
            .primary_language()
            .map(|lang| lang.language)
            .unwrap_or(Language::Python);

        let mut plan = self.plan(id, source, target, compatibility);

        // Record detected languages as evidence.
        for detected in &report.languages {
            plan.capability_gaps.push(CapabilityGap {
                capability: Capability::IrGeneration,
                source_level: compatibility.capability_level(detected.language, Capability::IrGeneration),
                target_level: compatibility.capability_level(target, Capability::IrGeneration),
                gap_description: format!(
                    "Detected {} ({:.0}% confidence, {} files)",
                    detected.language,
                    detected.confidence * 100.0,
                    detected.file_count
                ),
                risk: MigrationPlanner::gap_risk(
                    compatibility.capability_level(detected.language, Capability::IrGeneration),
                    compatibility.capability_level(target, Capability::IrGeneration),
                ),
            });
        }

        // Record dependency edges as evidence.
        for edge in &report.dependencies {
            plan.capability_gaps.push(CapabilityGap {
                capability: Capability::SymbolResolution,
                source_level: CompatibilityLevel::PartiallyVerified,
                target_level: CompatibilityLevel::PartiallyVerified,
                gap_description: format!(
                    "Cross-module dependency: {} -> {} ({:?})",
                    edge.from, edge.to, edge.kind
                ),
                risk: RiskClassification::Low,
            });
        }

        plan.recalculate_effort();
        plan
    }

    /// Determine risk for a capability gap.
    fn gap_risk(source: CompatibilityLevel, target: CompatibilityLevel) -> RiskClassification {
        match (source, target) {
            (CompatibilityLevel::None, CompatibilityLevel::Verified) => {
                RiskClassification::Critical
            }
            (CompatibilityLevel::None, CompatibilityLevel::Compatible) => {
                RiskClassification::High
            }
            (CompatibilityLevel::None, CompatibilityLevel::PartiallyVerified) => {
                RiskClassification::High
            }
            (CompatibilityLevel::None, CompatibilityLevel::Planned) => {
                RiskClassification::Medium
            }
            (CompatibilityLevel::Planned, CompatibilityLevel::Verified) => {
                RiskClassification::Medium
            }
            (CompatibilityLevel::Planned, CompatibilityLevel::Compatible) => {
                RiskClassification::Low
            }
            (CompatibilityLevel::PartiallyVerified, CompatibilityLevel::Verified) => {
                RiskClassification::Low
            }
            _ => RiskClassification::Low,
        }
    }

    /// Generate transformation steps from capability gaps.
    fn generate_steps(
        plan: &mut TransformationPlan,
        source: Language,
        target: Language,
        gaps: &[CapabilityGap],
    ) {
        let mut step_counter = 0;

        for gap in gaps {
            step_counter += 1;
            let automatic = gap.risk.is_migratable();
            let achieved = if gap.target_level >= CompatibilityLevel::Compatible {
                gap.target_level
            } else {
                CompatibilityLevel::Planned
            };

            let step = TransformationStep::new(
                format!("step-{}", step_counter),
                format!(
                    "Transform {} from {:?} to {:?}",
                    gap.capability.description(), gap.source_level, gap.target_level
                ),
                gap.capability,
                vec![format!(
                    "Source {} at {:?}",
                    gap.capability.description(),
                    gap.source_level
                )],
                vec![format!(
                    "Target {} at {:?}",
                    gap.capability.description(),
                    gap.target_level
                )],
                vec![format!(
                    "Assuming {} semantics are compatible between {} and {}",
                    gap.capability.description(), source, target
                )],
                gap.risk,
                automatic,
                achieved,
            );
            plan.add_step(step);
        }

        // If no gaps, add a compatibility confirmation step.
        if gaps.is_empty() {
            plan.add_step(TransformationStep::new(
                "step-confirm".to_string(),
                "Verify source and target compatibility".to_string(),
                Capability::Parsing,
                vec!["Source and target languages registered".to_string()],
                vec!["Compatibility confirmed".to_string()],
                vec!["Both languages have parsing capability".to_string()],
                RiskClassification::Low,
                true,
                CompatibilityLevel::Compatible,
            ));
        }
    }

    /// Detect unsupported features for a source-to-target migration path.
    ///
    /// Returns a list of features that exist in the source language but
    /// cannot be migrated to the target language at an acceptable level.
    pub fn detect_unsupported_features(
        &self,
        source: Language,
        target: Language,
        compatibility: &tarvos_compatibility::CompatibilityReporter,
    ) -> Vec<UnsupportedFeature> {
        let mut unsupported = Vec::new();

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

        for cap in all_capabilities {
            let source_level = compatibility.capability_level(source, cap);
            let target_level = compatibility.capability_level(target, cap);

            if source_level == CompatibilityLevel::Verified
                && target_level == CompatibilityLevel::None
            {
                unsupported.push(UnsupportedFeature::new_for_migration(
                    source,
                    target,
                    cap,
                    format!(
                        "{} is verified in {} but not supported in {}",
                        cap.description(),
                        source,
                        target
                    ),
                    RiskClassification::Critical,
                    Some(format!(
                        "Use --python-fallback or implement {} backend for {}",
                        cap.description(),
                        target
                    )),
                ));
            } else if source_level >= CompatibilityLevel::Compatible
                && target_level == CompatibilityLevel::None
            {
                unsupported.push(UnsupportedFeature::new_for_migration(
                    source,
                    target,
                    cap,
                    format!(
                        "{} is supported in {} but not in {}",
                        cap.description(),
                        source,
                        target
                    ),
                    RiskClassification::High,
                    Some(format!(
                        "Implement {} backend for {}",
                        cap.description(),
                        target
                    )),
                ));
            }
        }

        unsupported
    }

    /// Create approval checkpoints for high-risk transformation steps.
    ///
    /// Creates checkpoints for any step with risk level High or Critical
    /// that is not automatic. Low and Medium risk steps are bypassed if
    /// migratable.
    pub fn create_approval_checkpoints(
        &self,
        plan: &TransformationPlan,
    ) -> Vec<ApprovalCheckpoint> {
        let mut checkpoints = Vec::new();

        for step in &plan.steps {
            if (!step.automatic)
                && (step.risk == RiskClassification::High
                    || step.risk == RiskClassification::Critical)
            {
                checkpoints.push(ApprovalCheckpoint::new(
                    format!("checkpoint-{}", step.id),
                    format!(
                        "High-risk transformation: {}",
                        step.description
                    ),
                    step.id.clone(),
                    step.risk,
                ));
            } else if step.risk == RiskClassification::Medium && !step.automatic {
                checkpoints.push(ApprovalCheckpoint::new(
                    format!("checkpoint-{}", step.id),
                    format!(
                        "Medium-risk transformation requires review: {}",
                        step.description
                    ),
                    step.id.clone(),
                    step.risk,
                ));
            }
        }

        checkpoints
    }

    /// Check whether all approval checkpoints are resolved and allow proceeding.
    pub fn all_checkpoints_resolved(checkpoints: &[ApprovalCheckpoint]) -> bool {
        checkpoints.iter().all(|c| c.can_proceed())
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tarvos_compatibility::CompatibilityReporter;

    #[test]
    fn transformation_step_creation() {
        let step = TransformationStep::new(
            "step-1".to_string(),
            "Transform parsing".to_string(),
            Capability::Parsing,
            vec!["Source has parsing".to_string()],
            vec!["Target has parsing".to_string()],
            vec!["Parsing semantics are compatible".to_string()],
            RiskClassification::Low,
            true,
            CompatibilityLevel::Compatible,
        );
        assert_eq!(step.id, "step-1");
        assert_eq!(step.capability, Capability::Parsing);
        assert_eq!(step.risk, RiskClassification::Low);
        assert!(step.automatic);
        assert!(!step.is_blocking());
        assert_eq!(step.achieved_level, CompatibilityLevel::Compatible);
    }

    #[test]
    fn transformation_step_is_blocking() {
        let blocking = TransformationStep::new(
            "step-1".to_string(),
            "test".to_string(),
            Capability::Parsing,
            vec![],
            vec![],
            vec![],
            RiskClassification::Critical,
            false,
            CompatibilityLevel::None,
        );
        assert!(blocking.is_blocking());

        let non_blocking = TransformationStep::new(
            "step-2".to_string(),
            "test".to_string(),
            Capability::Parsing,
            vec![],
            vec![],
            vec![],
            RiskClassification::Critical,
            true,
            CompatibilityLevel::None,
        );
        assert!(!non_blocking.is_blocking());

        let low_risk = TransformationStep::new(
            "step-3".to_string(),
            "test".to_string(),
            Capability::Parsing,
            vec![],
            vec![],
            vec![],
            RiskClassification::Low,
            false,
            CompatibilityLevel::None,
        );
        assert!(!low_risk.is_blocking());
    }

    #[test]
    fn transformation_plan_new() {
        let plan = TransformationPlan::new(
            "plan-1".to_string(),
            Language::Python,
            Language::Go,
        );
        assert_eq!(plan.id, "plan-1");
        assert_eq!(plan.source_language, Language::Python);
        assert_eq!(plan.target_language, Language::Go);
        assert!(plan.steps.is_empty());
        assert_eq!(plan.overall_risk, RiskClassification::Low);
        assert!(plan.automatic);
        assert_eq!(plan.achieved_level, CompatibilityLevel::None);
    }

    #[test]
    fn transformation_plan_add_step() {
        let mut plan = TransformationPlan::new(
            "plan-1".to_string(),
            Language::Python,
            Language::Go,
        );

        let step = TransformationStep::new(
            "step-1".to_string(),
            "test".to_string(),
            Capability::Parsing,
            vec![],
            vec![],
            vec![],
            RiskClassification::High,
            false,
            CompatibilityLevel::Planned,
        );
        plan.add_step(step);

        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.overall_risk, RiskClassification::High);
        assert!(!plan.automatic);
        assert_eq!(plan.achieved_level, CompatibilityLevel::Planned);
    }

    #[test]
    fn transformation_plan_blocking_and_manual_steps() {
        let mut plan = TransformationPlan::new(
            "plan-1".to_string(),
            Language::Python,
            Language::Go,
        );

        plan.add_step(TransformationStep::new(
            "step-1".to_string(),
            "auto low risk".to_string(),
            Capability::Parsing,
            vec![],
            vec![],
            vec![],
            RiskClassification::Low,
            true,
            CompatibilityLevel::Compatible,
        ));
        plan.add_step(TransformationStep::new(
            "step-2".to_string(),
            "manual high risk".to_string(),
            Capability::CodeGeneration,
            vec![],
            vec![],
            vec![],
            RiskClassification::High,
            false,
            CompatibilityLevel::Compatible,
        ));
        plan.add_step(TransformationStep::new(
            "step-3".to_string(),
            "blocked".to_string(),
            Capability::IrGeneration,
            vec![],
            vec![],
            vec![],
            RiskClassification::Critical,
            false,
            CompatibilityLevel::None,
        ));

        assert_eq!(plan.blocking_steps().len(), 1);
        assert_eq!(plan.blocking_steps()[0].id, "step-3");
        assert_eq!(plan.manual_steps().len(), 2);
        assert!(!plan.automatic);
    }

    #[test]
    fn transformation_plan_summary() {
        let mut plan = TransformationPlan::new(
            "plan-1".to_string(),
            Language::Python,
            Language::Go,
        );
        plan.add_step(TransformationStep::new(
            "step-1".to_string(),
            "test".to_string(),
            Capability::Parsing,
            vec![],
            vec![],
            vec![],
            RiskClassification::Low,
            true,
            CompatibilityLevel::Compatible,
        ));
        let summary = plan.summary();
        assert!(summary.contains("Python -> Go"));
        assert!(summary.contains("1 steps"));
    }

    #[test]
    fn effort_level_as_str() {
        assert_eq!(EffortLevel::Minimal.as_str(), "minimal");
        assert_eq!(EffortLevel::Moderate.as_str(), "moderate");
        assert_eq!(EffortLevel::Significant.as_str(), "significant");
        assert_eq!(EffortLevel::Major.as_str(), "major");
    }

    #[test]
    fn migration_planner_new() {
        let planner = MigrationPlanner::new();
        let _ = planner;
    }

    #[test]
    fn migration_planner_plan_all_planned() {
        let reporter = CompatibilityReporter::default_with_registry();
        let planner = MigrationPlanner::new();
        let plan = planner.plan("plan-1", Language::Python, Language::Go, &reporter);

        // Both languages are Planned for all capabilities, so no gaps.
        // Should have one confirmation step.
        assert!(plan.capability_gaps.is_empty());
        assert_eq!(plan.steps.len(), 1);
        assert!(plan.automatic);
        assert_eq!(plan.overall_risk, RiskClassification::Low);
    }

    #[test]
    fn migration_planner_plan_compatible() {
        let mut reporter = CompatibilityReporter::default_with_registry();
        for cap in [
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
        ] {
            reporter.set_capability_level(Language::Python, cap, CompatibilityLevel::Compatible);
            reporter.set_capability_level(Language::Go, cap, CompatibilityLevel::Compatible);
        }

        let planner = MigrationPlanner::new();
        let plan = planner.plan("plan-1", Language::Python, Language::Go, &reporter);

        assert!(plan.capability_gaps.is_empty());
        assert_eq!(plan.steps.len(), 1);
        assert!(plan.automatic);
        assert_eq!(plan.overall_risk, RiskClassification::Low);
    }

    #[test]
    fn gap_risk_none_to_verified() {
        assert_eq!(
            MigrationPlanner::gap_risk(
                CompatibilityLevel::None,
                CompatibilityLevel::Verified
            ),
            RiskClassification::Critical
        );
    }

    #[test]
    fn gap_risk_none_to_compatible() {
        assert_eq!(
            MigrationPlanner::gap_risk(
                CompatibilityLevel::None,
                CompatibilityLevel::Compatible
            ),
            RiskClassification::High
        );
    }

    #[test]
    fn gap_risk_planned_to_compatible() {
        assert_eq!(
            MigrationPlanner::gap_risk(
                CompatibilityLevel::Planned,
                CompatibilityLevel::Compatible
            ),
            RiskClassification::Low
        );
    }

    #[test]
    fn gap_risk_no_gap() {
        assert_eq!(
            MigrationPlanner::gap_risk(
                CompatibilityLevel::Compatible,
                CompatibilityLevel::Compatible
            ),
            RiskClassification::Low
        );
    }
}

// ============================================================================
// Tests for unsupported features and approval checkpoints
// ============================================================================

#[cfg(test)]
mod tests_unsupported {
    use super::*;
    use tarvos_compatibility::CompatibilityReporter;
    use tarvos_project_intelligence::{DependencyEdge, DependencyKind, DetectedLanguage, ProjectAnalysisReport};

    #[test]
    fn unsupported_feature_creation() {
        let feature = UnsupportedFeature::new_for_migration(
            Language::Python,
            Language::Go,
            Capability::CodeGeneration,
            "No Go backend available".to_string(),
            RiskClassification::High,
            Some("Implement Go backend".to_string()),
        );
        assert_eq!(feature.capability, Capability::CodeGeneration);
        assert_eq!(feature.risk, RiskClassification::High);
        assert!(!feature.suggested_alternative.is_none());
        assert_eq!(feature.language, Language::Python);
        assert_eq!(feature.target_language, Some(Language::Go));
        assert!(!feature.is_hard_block); // High risk is not a hard block
    }

    #[test]
    fn unsupported_feature_is_blocking() {
        let critical = UnsupportedFeature::new_for_migration(
            Language::Python,
            Language::Go,
            Capability::Parsing,
            "Parser not available".to_string(),
            RiskClassification::Critical,
            None,
        );
        assert!(critical.is_hard_block);

        let blocked = UnsupportedFeature::new_for_migration(
            Language::Python,
            Language::Go,
            Capability::CodeGeneration,
            "No backend".to_string(),
            RiskClassification::Blocked,
            None,
        );
        assert!(blocked.is_hard_block);
    }

    #[test]
    fn migration_gate_status_display() {
        assert_eq!(MigrationGateStatus::Pending.to_string(), "pending");
        assert_eq!(MigrationGateStatus::Approved.to_string(), "approved");
        assert_eq!(MigrationGateStatus::Rejected.to_string(), "rejected");
        assert_eq!(MigrationGateStatus::Bypassed.to_string(), "bypassed");
    }

    #[test]
    fn migration_gate_status_can_proceed() {
        assert!(!MigrationGateStatus::Pending.can_proceed());
        assert!(!MigrationGateStatus::Rejected.can_proceed());
        assert!(MigrationGateStatus::Approved.can_proceed());
        assert!(MigrationGateStatus::Bypassed.can_proceed());
    }

    #[test]
    fn approval_checkpoint_creation() {
        let checkpoint = ApprovalCheckpoint::new(
            "checkpoint-1".to_string(),
            "Review high-risk step".to_string(),
            "step-1".to_string(),
            RiskClassification::High,
        );
        assert_eq!(checkpoint.id, "checkpoint-1");
        assert_eq!(checkpoint.status, MigrationGateStatus::Pending);
        assert!(!checkpoint.can_proceed());
        assert!(checkpoint.resolved_at.is_none());
    }

    #[test]
    fn approval_checkpoint_approve() {
        let mut checkpoint = ApprovalCheckpoint::new(
            "checkpoint-1".to_string(),
            "Review step".to_string(),
            "step-1".to_string(),
            RiskClassification::High,
        );
        checkpoint.approve(Some("Looks good".to_string()));
        assert_eq!(checkpoint.status, MigrationGateStatus::Approved);
        assert!(checkpoint.can_proceed());
        assert!(checkpoint.resolved_at.is_some());
        assert_eq!(checkpoint.reviewer_notes, Some("Looks good".to_string()));
    }

    #[test]
    fn approval_checkpoint_reject() {
        let mut checkpoint = ApprovalCheckpoint::new(
            "checkpoint-1".to_string(),
            "Review step".to_string(),
            "step-1".to_string(),
            RiskClassification::High,
        );
        checkpoint.reject(Some("Not acceptable".to_string()));
        assert_eq!(checkpoint.status, MigrationGateStatus::Rejected);
        assert!(!checkpoint.can_proceed());
        assert!(checkpoint.resolved_at.is_some());
    }

    #[test]
    fn approval_checkpoint_bypass_low_risk() {
        let mut checkpoint = ApprovalCheckpoint::new(
            "checkpoint-1".to_string(),
            "Review step".to_string(),
            "step-1".to_string(),
            RiskClassification::Low,
        );
        checkpoint.bypass();
        assert_eq!(checkpoint.status, MigrationGateStatus::Bypassed);
        assert!(checkpoint.can_proceed());
    }

    #[test]
    fn approval_checkpoint_bypass_high_risk_fails() {
        let mut checkpoint = ApprovalCheckpoint::new(
            "checkpoint-1".to_string(),
            "Review step".to_string(),
            "step-1".to_string(),
            RiskClassification::High,
        );
        checkpoint.bypass();
        assert_eq!(checkpoint.status, MigrationGateStatus::Pending);
        assert!(!checkpoint.can_proceed());
    }

    #[test]
    fn detect_unsupported_features_critical() {
        let mut reporter = CompatibilityReporter::default_with_registry();
        reporter.set_capability_level(
            Language::Python,
            Capability::Parsing,
            CompatibilityLevel::Verified,
        );
        reporter.set_capability_level(
            Language::Go,
            Capability::Parsing,
            CompatibilityLevel::None,
        );

        let planner = MigrationPlanner::new();
        let unsupported = planner.detect_unsupported_features(
            Language::Python,
            Language::Go,
            &reporter,
        );

        assert!(!unsupported.is_empty());
        let parsing_feature = unsupported
            .iter()
            .find(|f| f.capability == Capability::Parsing)
            .expect("Should find parsing as unsupported");
        assert_eq!(parsing_feature.risk, RiskClassification::Critical);
        assert!(parsing_feature.is_hard_block);
    }

    #[test]
    fn detect_unsupported_features_no_gap() {
        let mut reporter = CompatibilityReporter::default_with_registry();
        reporter.set_capability_level(
            Language::Python,
            Capability::Parsing,
            CompatibilityLevel::Verified,
        );
        reporter.set_capability_level(
            Language::Go,
            Capability::Parsing,
            CompatibilityLevel::Verified,
        );

        let planner = MigrationPlanner::new();
        let unsupported = planner.detect_unsupported_features(
            Language::Python,
            Language::Go,
            &reporter,
        );

        assert!(!unsupported.iter().any(|f| f.capability == Capability::Parsing));
    }

    #[test]
    fn create_approval_checkpoints_high_risk() {
        let mut plan = TransformationPlan::new(
            "plan-1".to_string(),
            Language::Python,
            Language::Go,
        );
        plan.add_step(TransformationStep::new(
            "step-1".to_string(),
            "Transform code generation".to_string(),
            Capability::CodeGeneration,
            vec![],
            vec![],
            vec![],
            RiskClassification::High,
            false,
            CompatibilityLevel::Compatible,
        ));
        plan.add_step(TransformationStep::new(
            "step-2".to_string(),
            "Transform parsing".to_string(),
            Capability::Parsing,
            vec![],
            vec![],
            vec![],
            RiskClassification::Low,
            true,
            CompatibilityLevel::Compatible,
        ));

        let planner = MigrationPlanner::new();
        let checkpoints = planner.create_approval_checkpoints(&plan);

        assert_eq!(checkpoints.len(), 1);
        assert_eq!(checkpoints[0].step_id, "step-1");
        assert!(!checkpoints[0].can_proceed());
    }

    #[test]
    fn create_approval_checkpoints_medium_risk() {
        let mut plan = TransformationPlan::new(
            "plan-1".to_string(),
            Language::Python,
            Language::Go,
        );
        plan.add_step(TransformationStep::new(
            "step-1".to_string(),
            "Transform type analysis".to_string(),
            Capability::TypeAnalysis,
            vec![],
            vec![],
            vec![],
            RiskClassification::Medium,
            false,
            CompatibilityLevel::Compatible,
        ));

        let planner = MigrationPlanner::new();
        let checkpoints = planner.create_approval_checkpoints(&plan);

        assert_eq!(checkpoints.len(), 1);
        assert_eq!(checkpoints[0].step_id, "step-1");
    }

    #[test]
    fn all_checkpoints_resolved() {
        let mut approved = ApprovalCheckpoint::new(
            "c-1".to_string(),
            "desc".to_string(),
            "s-1".to_string(),
            RiskClassification::Low,
        );
        approved.approve(None);

        let mut bypassed = ApprovalCheckpoint::new(
            "c-2".to_string(),
            "desc".to_string(),
            "s-2".to_string(),
            RiskClassification::Low,
        );
        bypassed.bypass();

        let pending = ApprovalCheckpoint::new(
            "c-3".to_string(),
            "desc".to_string(),
            "s-3".to_string(),
            RiskClassification::Low,
        );

        assert!(MigrationPlanner::all_checkpoints_resolved(&[approved.clone(), bypassed.clone()]));
        assert!(!MigrationPlanner::all_checkpoints_resolved(&[approved, pending]));
    }

    #[test]
    fn migration_planner_plan_from_scan() {
        let reporter = CompatibilityReporter::default_with_registry();
        let planner = MigrationPlanner::new();

        let report = ProjectAnalysisReport {
            root_path: std::path::PathBuf::from("/tmp/repo"),
            languages: vec![DetectedLanguage {
                language: Language::Python,
                confidence: 0.95,
                evidence: vec!["src/main.py".to_string()],
                file_count: 10,
            }],
            frameworks: Vec::new(),
            build_systems: Vec::new(),
            package_managers: Vec::new(),
            entry_points: Vec::new(),
            dependencies: vec![
                DependencyEdge {
                    from: "main".to_string(),
                    to: "utils".to_string(),
                    kind: DependencyKind::Import,
                    evidence: vec!["import utils".to_string()],
                },
            ],
            total_files: 10,
            analyzed_at: "2026-01-01T00:00:00Z".to_string(),
            warnings: Vec::new(),
        };

        let plan = planner.plan_from_scan("plan-scan", &report, Language::Go, &reporter);

        // Source should be detected as Python (primary language from scan).
        assert_eq!(plan.source_language, Language::Python);
        assert_eq!(plan.target_language, Language::Go);
        // Should have evidence from detected language and dependency.
        assert!(!plan.capability_gaps.is_empty());
        assert!(plan
            .capability_gaps
            .iter()
            .any(|g| g.gap_description.contains("Python")));
        assert!(plan
            .capability_gaps
            .iter()
            .any(|g| g.gap_description.contains("main -> utils")));
    }

    #[test]
    fn transformation_plan_to_manifest() {
        let mut plan = TransformationPlan::new(
            "plan-manifest-1".to_string(),
            Language::Python,
            Language::Go,
        );
        plan.add_step(TransformationStep::new(
            "step-1".to_string(),
            "Transform parsing".to_string(),
            Capability::Parsing,
            vec!["Source has parsing".to_string()],
            vec!["Target has parsing".to_string()],
            vec!["Parsing semantics are compatible".to_string()],
            RiskClassification::Low,
            true,
            CompatibilityLevel::Compatible,
        ));
        plan.add_step(TransformationStep::new(
            "step-2".to_string(),
            "Transform code generation".to_string(),
            Capability::CodeGeneration,
            vec![],
            vec![],
            vec![],
            RiskClassification::High,
            false,
            CompatibilityLevel::Compatible,
        ));

        let manifest = plan.to_manifest(std::path::PathBuf::from("/tmp/source"));

        assert_eq!(manifest.id, "plan-manifest-1");
        assert_eq!(manifest.source_language, Language::Python);
        assert_eq!(manifest.target_language, Language::Go);
        assert_eq!(
            manifest.status,
            tarvos_migration_state::MigrationStatus::NeedsApproval
        );
        assert!(!manifest.evidence.is_empty());
        assert!(manifest
            .evidence
            .iter()
            .any(|e| e.contains("Transform parsing")));
        assert!(manifest
            .evidence
            .iter()
            .any(|e| e.contains("Transform code generation")));
    }
}


// ============================================================================
// Unsupported feature detection uses tarvos_compatibility::UnsupportedFeature
// ============================================================================

// ============================================================================
// Migration gate status
// ============================================================================

/// Status of a migration approval checkpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MigrationGateStatus {
    /// Checkpoint has not yet been reviewed.
    Pending,
    /// Checkpoint has been explicitly approved.
    Approved,
    /// Checkpoint has been explicitly rejected.
    Rejected,
    /// Checkpoint was bypassed (only allowed for low-risk migrations).
    Bypassed,
}

impl MigrationGateStatus {
    /// Whether migration can proceed past this checkpoint.
    pub fn can_proceed(&self) -> bool {
        matches!(
            self,
            MigrationGateStatus::Approved | MigrationGateStatus::Bypassed
        )
    }
}

impl std::fmt::Display for MigrationGateStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MigrationGateStatus::Pending => write!(f, "pending"),
            MigrationGateStatus::Approved => write!(f, "approved"),
            MigrationGateStatus::Rejected => write!(f, "rejected"),
            MigrationGateStatus::Bypassed => write!(f, "bypassed"),
        }
    }
}

// ============================================================================
// Approval checkpoint
// ============================================================================

/// A checkpoint requiring explicit approval before migration can proceed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalCheckpoint {
    /// Unique checkpoint identifier.
    pub id: String,
    /// Human-readable description of what requires approval.
    pub description: String,
    /// The step that triggered this checkpoint.
    pub step_id: String,
    /// Current status of the checkpoint.
    pub status: MigrationGateStatus,
    /// Risk level that triggered this checkpoint.
    pub risk: RiskClassification,
    /// Timestamp when the checkpoint was created (RFC 3339).
    pub created_at: String,
    /// Timestamp when the checkpoint was resolved, if any.
    pub resolved_at: Option<String>,
    /// Notes from the reviewer, if any.
    pub reviewer_notes: Option<String>,
}

impl ApprovalCheckpoint {
    /// Create a new pending approval checkpoint.
    pub fn new(
        id: String,
        description: String,
        step_id: String,
        risk: RiskClassification,
    ) -> Self {
        Self {
            id,
            description,
            step_id,
            status: MigrationGateStatus::Pending,
            risk,
            created_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            resolved_at: None,
            reviewer_notes: None,
        }
    }

    /// Approve the checkpoint.
    pub fn approve(&mut self, notes: Option<String>) {
        self.status = MigrationGateStatus::Approved;
        self.resolved_at = Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        self.reviewer_notes = notes;
    }

    /// Reject the checkpoint.
    pub fn reject(&mut self, notes: Option<String>) {
        self.status = MigrationGateStatus::Rejected;
        self.resolved_at = Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        self.reviewer_notes = notes;
    }

    /// Bypass the checkpoint (only allowed for low-risk migrations).
    pub fn bypass(&mut self) {
        if self.risk == RiskClassification::Low {
            self.status = MigrationGateStatus::Bypassed;
            self.resolved_at = Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        }
    }

    /// Whether migration can proceed past this checkpoint.
    pub fn can_proceed(&self) -> bool {
        self.status.can_proceed()
    }
}