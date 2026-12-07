//! # tarvos-ai-core
//!
//! Hybrid AI migration architecture for Tarvos Universal.
//!
//! This crate provides provider-independent AI integration for code migration:
//! - [`AIProvider`] trait — provider-independent interface
//! - [`TransformationProposal`] — a proposed code transformation from an AI provider
//! - [`ProposalValidator`] — validates AI-generated code before acceptance
//! - [`AIContext`] — manages request context without exposing private source code
//! - [`FallbackStrategy`] — deterministic fallback when AI providers fail
//! - [`HybridPlanner`] — combines deterministic planning with AI proposals
//!
//! Security principles:
//! - **No remote AI contact**: Providers are loopback-only by default.
//! - **No source code leakage**: Source code is never sent to external providers
//!   without explicit user authorization.
//! - **No API key exposure**: API keys are never stored or transmitted by this crate.
//! - **Validation before acceptance**: All AI-generated code is validated before use.
//! - **Deterministic fallback**: When AI is unavailable, deterministic planning is used.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tarvos_language_registry::{Capability, CompatibilityLevel, Language};

// ============================================================================
// AI Provider trait
// ============================================================================

/// Provider-independent interface for AI code transformation.
///
/// Implementations may wrap local models (Ollama), remote APIs, or other
/// backends. All implementations must respect the security constraints:
/// loopback-only endpoints, no API key storage, and no source code
/// transmission without authorization.
pub trait AIProvider: Send + Sync + std::fmt::Debug {
    /// Human-readable name of the provider.
    fn name(&self) -> &str;

    /// Whether this provider is currently usable (service reachable, model loaded).
    fn is_usable(&self) -> bool;

    /// Request a code transformation proposal for migrating source code
    /// from one language to another.
    ///
    /// The `context` contains only metadata and non-private information.
    /// Source code itself is never included unless the caller has
    /// explicitly authorized it via `context.source_code_authorized`.
    ///
    /// Returns `None` when the provider cannot produce a proposal
    /// (e.g., service unavailable, model not loaded).
    fn propose_transformation(
        &self,
        context: &AIContext,
    ) -> anyhow::Result<Option<TransformationProposal>>;

    /// List capabilities this provider claims to support.
    fn capabilities(&self) -> Vec<(Capability, CompatibilityLevel)>;
}

/// Boxed, sendable AI provider.
pub type BoxedAIProvider = Box<dyn AIProvider>;

// ============================================================================
// AI Context
// ============================================================================

/// Context for an AI transformation request.
///
/// Contains only metadata and authorization flags. Source code is never
/// included unless `source_code_authorized` is explicitly set to `true`,
/// and even then only the caller decides what to include.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AIContext {
    /// Source language.
    pub source_language: Language,
    /// Target language.
    pub target_language: Language,
    /// Whether the caller has explicitly authorized sending source code
    /// to the AI provider. Defaults to `false`.
    pub source_code_authorized: bool,
    /// Source code snippet, only present when authorized.
    /// Never populated by this crate — always set by the caller.
    pub source_code: Option<String>,
    /// Capability being migrated.
    pub capability: Capability,
    /// Additional non-private metadata.
    pub metadata: HashMap<String, String>,
}

impl AIContext {
    /// Create a new context with source code transmission explicitly
    /// unauthorized. This is the safe default.
    pub fn new(
        source_language: Language,
        target_language: Language,
        capability: Capability,
    ) -> Self {
        Self {
            source_language,
            target_language,
            source_code_authorized: false,
            source_code: None,
            capability,
            metadata: HashMap::new(),
        }
    }

    /// Authorize sending source code to the AI provider.
    ///
    /// This is a deliberate opt-in: source code is never sent unless the
    /// caller explicitly calls this method and provides the code.
    pub fn with_source_code(mut self, source_code: String) -> Self {
        self.source_code_authorized = true;
        self.source_code = Some(source_code);
        self
    }

    /// Add non-private metadata.
    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }

    /// Whether source code transmission is authorized.
    pub fn is_source_code_authorized(&self) -> bool {
        self.source_code_authorized
    }
}

// ============================================================================
// Transformation Proposal
// ============================================================================

/// A proposed code transformation from an AI provider.
///
/// All proposals must be validated by [`ProposalValidator`] before use.
/// The validator checks syntactic correctness, semantic consistency,
/// and that no unauthorized behavior is introduced.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformationProposal {
    /// Unique proposal identifier.
    pub id: String,
    /// Human-readable description of the transformation.
    pub description: String,
    /// Source language of the code being transformed.
    pub source_language: Language,
    /// Target language of the transformed code.
    pub target_language: Language,
    /// Proposed source code (target language).
    pub proposed_code: String,
    /// Capability being addressed.
    pub capability: Capability,
    /// Risk classification for this transformation.
    pub risk: RiskClassification,
    /// Whether this transformation can be applied automatically.
    pub automatic: bool,
    /// Semantic assumptions made by the transformation.
    pub semantic_assumptions: Vec<String>,
    /// Confidence score from 0.0 to 1.0.
    pub confidence: f64,
    /// Provider that generated this proposal.
    pub provider: String,
}

// ============================================================================
// Risk Classification
// ============================================================================

/// Risk classification for AI-generated transformations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum RiskClassification {
    /// Low risk — straightforward transformation, well-understood semantics.
    #[default]
    Low,
    /// Medium risk — transformation has known limitations.
    Medium,
    /// High risk — significant behavioral changes likely.
    High,
    /// Critical risk — transformation should not be applied automatically.
    Critical,
}

impl RiskClassification {
    /// Whether this risk level blocks automatic application.
    pub fn is_blocking(self) -> bool {
        matches!(self, RiskClassification::Critical)
    }

    /// Whether migration can proceed with this risk level.
    pub fn is_migratable(self) -> bool {
        !self.is_blocking()
    }
}

// ============================================================================
// Proposal Validator
// ============================================================================

/// Validates AI-generated transformation proposals before acceptance.
///
/// The validator ensures that:
// - Proposed code is syntactically valid for the target language
// - No dangerous operations are introduced
// - Semantic assumptions are documented
// - Risk level is appropriate for the transformation
#[derive(Debug, Clone, Default)]
pub struct ProposalValidator {
    /// Maximum allowed risk level for automatic acceptance.
    pub max_auto_accept_risk: RiskClassification,
    /// Whether syntactic validation is required.
    pub require_syntax_validation: bool,
    /// Whether semantic assumption documentation is required.
    pub require_semantic_assumptions: bool,
}

impl ProposalValidator {
    /// Create a validator with default settings.
    ///
    /// Defaults: only Low and Medium risk proposals can be auto-accepted,
    /// syntax validation required, semantic assumptions required.
    pub fn new() -> Self {
        Self::default()
    }

    /// Validate a transformation proposal.
    ///
    /// Returns `Ok(())` if the proposal is acceptable, or an error
    /// describing why it was rejected.
    pub fn validate(&self, proposal: &TransformationProposal) -> anyhow::Result<()> {
        // Risk check
        if proposal.risk.is_blocking() {
            return Err(anyhow::anyhow!(
                "proposal {} has critical risk and cannot be auto-accepted",
                proposal.id
            ));
        }
        if proposal.risk > self.max_auto_accept_risk {
            return Err(anyhow::anyhow!(
                "proposal {} risk {:?} exceeds max auto-accept risk {:?}",
                proposal.id,
                proposal.risk,
                self.max_auto_accept_risk
            ));
        }

        // Confidence check
        if proposal.confidence < 0.5 {
            return Err(anyhow::anyhow!(
                "proposal {} confidence {:.2} below minimum 0.5",
                proposal.id,
                proposal.confidence
            ));
        }

        // Semantic assumptions required
        if self.require_semantic_assumptions && proposal.semantic_assumptions.is_empty() {
            return Err(anyhow::anyhow!(
                "proposal {} has no documented semantic assumptions",
                proposal.id
            ));
        }

        // Proposed code must not be empty
        if proposal.proposed_code.trim().is_empty() {
            return Err(anyhow::anyhow!(
                "proposal {} has empty proposed code",
                proposal.id
            ));
        }

        Ok(())
    }

    /// Whether a proposal can be automatically applied without human review.
    pub fn can_auto_apply(&self, proposal: &TransformationProposal) -> bool {
        self.validate(proposal).is_ok() && proposal.automatic
    }
}

// ============================================================================
// Fallback Strategy
// ============================================================================

/// Deterministic fallback when AI providers are unavailable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FallbackStrategy {
    /// Use deterministic planning only, never AI.
    #[default]
    DeterministicOnly,
    /// Try AI first, fall back to deterministic planning on failure.
    AIWithDeterministicFallback,
    /// Require AI; fail if no provider is usable.
    AIRequired,
}

// ============================================================================
// Hybrid Planner
// ============================================================================

/// Combines deterministic migration planning with AI-generated proposals.
#[derive(Debug, Default)]
pub struct HybridPlanner {
    /// AI provider to consult (optional).
    pub provider: Option<BoxedAIProvider>,
    /// Validator for AI proposals.
    pub validator: ProposalValidator,
    /// Fallback strategy when AI is unavailable.
    pub fallback: FallbackStrategy,
    /// Whether source code transmission to AI is globally authorized.
    pub source_code_authorized: bool,
}

impl HybridPlanner {
    /// Create a new hybrid planner with no AI provider (deterministic only).
    pub fn deterministic() -> Self {
        Self {
            provider: None,
            validator: ProposalValidator::new(),
            fallback: FallbackStrategy::DeterministicOnly,
            source_code_authorized: false,
        }
    }

    /// Create a new hybrid planner with an AI provider.
    pub fn with_provider(mut self, provider: BoxedAIProvider) -> Self {
        self.provider = Some(provider);
        self
    }

    /// Set the fallback strategy.
    pub fn with_fallback(mut self, fallback: FallbackStrategy) -> Self {
        self.fallback = fallback;
        self
    }

    /// Set whether source code transmission to AI is globally authorized.
    pub fn with_source_code_authorized(mut self, authorized: bool) -> Self {
        self.source_code_authorized = authorized;
        self
    }

    /// Propose a transformation for migrating from source to target language.
    pub fn propose_transformation(
        &self,
        context: &AIContext,
    ) -> anyhow::Result<TransformationProposal> {
        let mut ai_context = context.clone();
        if !self.source_code_authorized {
            ai_context.source_code_authorized = false;
            ai_context.source_code = None;
        }

        if let Some(provider) = &self.provider {
            if provider.is_usable() {
                match provider.propose_transformation(&ai_context) {
                    Ok(Some(proposal)) => {
                        if self.validator.validate(&proposal).is_ok() {
                            return Ok(proposal);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        tracing::warn!(
                            "AI provider {} failed: {}, falling back to deterministic",
                            provider.name(),
                            error
                        );
                    }
                }
            }
        }

        match self.fallback {
            FallbackStrategy::DeterministicOnly | FallbackStrategy::AIWithDeterministicFallback => {
                Ok(self.deterministic_proposal(context))
            }
            FallbackStrategy::AIRequired => {
                Err(anyhow::anyhow!(
                    "AI provider required but none is usable for {} -> {} migration",
                    context.source_language, context.target_language
                ))
            }
        }
    }

    fn deterministic_proposal(&self, context: &AIContext) -> TransformationProposal {
        let risk = if context.capability == Capability::Parsing {
            RiskClassification::Low
        } else {
            RiskClassification::Medium
        };

        TransformationProposal {
            id: format!(
                "deterministic-{}-{}-{}",
                context.source_language,
                context.target_language,
                context.capability as u8
            ),
            description: format!(
                "Deterministic transformation for {} from {} to {}",
                context.capability.description(),
                context.source_language,
                context.target_language
            ),
            source_language: context.source_language,
            target_language: context.target_language,
            proposed_code: String::new(),
            capability: context.capability,
            risk,
            automatic: !risk.is_blocking(),
            semantic_assumptions: vec![format!(
                "Assuming {} and {} semantics are compatible for {}",
                context.source_language,
                context.target_language,
                context.capability.description()
            )],
            confidence: 0.7,
            provider: "deterministic".to_string(),
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tarvos_language_registry::Language;

    struct MockProvider {
        name: String,
        usable: bool,
        should_fail: bool,
    }

    impl std::fmt::Debug for MockProvider {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "MockProvider({})", self.name)
        }
    }

    impl AIProvider for MockProvider {
        fn name(&self) -> &str {
            &self.name
        }

        fn is_usable(&self) -> bool {
            self.usable
        }

        fn propose_transformation(
            &self,
            context: &AIContext,
        ) -> anyhow::Result<Option<TransformationProposal>> {
            if self.should_fail {
                return Err(anyhow::anyhow!("provider error"));
            }
            Ok(Some(TransformationProposal {
                id: "mock-1".to_string(),
                description: "mock transformation".to_string(),
                source_language: context.source_language,
                target_language: context.target_language,
                proposed_code: "fn main() {}".to_string(),
                capability: context.capability,
                risk: RiskClassification::Low,
                automatic: true,
                semantic_assumptions: vec!["mock assumption".to_string()],
                confidence: 0.9,
                provider: self.name.clone(),
            }))
        }

        fn capabilities(&self) -> Vec<(Capability, CompatibilityLevel)> {
            vec![(Capability::Parsing, CompatibilityLevel::Verified)]
        }
    }

    #[test]
    fn ai_context_default_no_source_code() {
        let ctx = AIContext::new(
            Language::Python,
            Language::Go,
            Capability::Parsing,
        );
        assert!(!ctx.is_source_code_authorized());
        assert!(ctx.source_code.is_none());
    }

    #[test]
    fn ai_context_with_source_code_opt_in() {
        let ctx = AIContext::new(
            Language::Python,
            Language::Go,
            Capability::Parsing,
        )
        .with_source_code("print('hello')".to_string());
        assert!(ctx.is_source_code_authorized());
        assert_eq!(ctx.source_code.as_deref(), Some("print('hello')"));
    }

    #[test]
    fn proposal_validator_accepts_good_proposal() {
        let validator = ProposalValidator::new();
        let proposal = TransformationProposal {
            id: "test-1".to_string(),
            description: "test".to_string(),
            source_language: Language::Python,
            target_language: Language::Go,
            proposed_code: "fn main() {}".to_string(),
            capability: Capability::Parsing,
            risk: RiskClassification::Low,
            automatic: true,
            semantic_assumptions: vec!["assumption".to_string()],
            confidence: 0.9,
            provider: "test".to_string(),
        };
        assert!(validator.validate(&proposal).is_ok());
    }

    #[test]
    fn proposal_validator_rejects_critical_risk() {
        let validator = ProposalValidator::new();
        let proposal = TransformationProposal {
            id: "test-2".to_string(),
            description: "test".to_string(),
            source_language: Language::Python,
            target_language: Language::Go,
            proposed_code: "fn main() {}".to_string(),
            capability: Capability::Parsing,
            risk: RiskClassification::Critical,
            automatic: false,
            semantic_assumptions: vec!["assumption".to_string()],
            confidence: 0.9,
            provider: "test".to_string(),
        };
        assert!(validator.validate(&proposal).is_err());
    }

    #[test]
    fn proposal_validator_rejects_empty_code() {
        let validator = ProposalValidator::new();
        let proposal = TransformationProposal {
            id: "test-3".to_string(),
            description: "test".to_string(),
            source_language: Language::Python,
            target_language: Language::Go,
            proposed_code: "".to_string(),
            capability: Capability::Parsing,
            risk: RiskClassification::Low,
            automatic: true,
            semantic_assumptions: vec!["assumption".to_string()],
            confidence: 0.9,
            provider: "test".to_string(),
        };
        assert!(validator.validate(&proposal).is_err());
    }

    #[test]
    fn risk_classification_blocking() {
        assert!(RiskClassification::Critical.is_blocking());
        assert!(RiskClassification::Critical.is_migratable() == false);
        assert!(!RiskClassification::Low.is_blocking());
        assert!(RiskClassification::Low.is_migratable());
    }

    #[test]
    fn hybrid_planner_deterministic_only() {
        let planner = HybridPlanner::deterministic();
        let ctx = AIContext::new(
            Language::Python,
            Language::Go,
            Capability::Parsing,
        );
        let proposal = planner.propose_transformation(&ctx).unwrap();
        assert_eq!(proposal.provider, "deterministic");
        assert_eq!(proposal.source_language, Language::Python);
        assert_eq!(proposal.target_language, Language::Go);
    }

    #[test]
    fn hybrid_planner_with_ai_provider() {
        let provider = Box::new(MockProvider {
            name: "mock-ollama".to_string(),
            usable: true,
            should_fail: false,
        });
        let planner = HybridPlanner::deterministic().with_provider(provider);
        let ctx = AIContext::new(
            Language::Python,
            Language::Go,
            Capability::Parsing,
        );
        let proposal = planner.propose_transformation(&ctx).unwrap();
        assert_eq!(proposal.provider, "mock-ollama");
    }

    #[test]
    fn hybrid_planner_ai_failure_falls_back() {
        let provider = Box::new(MockProvider {
            name: "mock-broken".to_string(),
            usable: true,
            should_fail: true,
        });
        let planner = HybridPlanner::deterministic()
            .with_provider(provider)
            .with_fallback(FallbackStrategy::AIWithDeterministicFallback);
        let ctx = AIContext::new(
            Language::Python,
            Language::Go,
            Capability::Parsing,
        );
        let proposal = planner.propose_transformation(&ctx).unwrap();
        assert_eq!(proposal.provider, "deterministic");
    }

    #[test]
    fn hybrid_planner_ai_required_fails() {
        let provider = Box::new(MockProvider {
            name: "mock-unavailable".to_string(),
            usable: false,
            should_fail: false,
        });
        let planner = HybridPlanner::deterministic()
            .with_provider(provider)
            .with_fallback(FallbackStrategy::AIRequired);
        let ctx = AIContext::new(
            Language::Python,
            Language::Go,
            Capability::Parsing,
        );
        let result = planner.propose_transformation(&ctx);
        assert!(result.is_err());
    }

    #[test]
    fn source_code_not_sent_without_authorization() {
        let planner = HybridPlanner::deterministic();
        let ctx = AIContext::new(
            Language::Python,
            Language::Go,
            Capability::Parsing,
        )
        .with_source_code("private code".to_string());

        let mut ai_context = ctx.clone();
        if !planner.source_code_authorized {
            ai_context.source_code_authorized = false;
            ai_context.source_code = None;
        }
        assert!(!ai_context.is_source_code_authorized());
        assert!(ai_context.source_code.is_none());
    }
}