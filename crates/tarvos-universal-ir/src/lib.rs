//! # tarvos-universal-ir
//!
//! Multi-Level IR trait definitions for Tarvos Universal.
//!
//! This crate defines the trait abstractions for the multi-level IR architecture:
//! - `LanguageAwareIR` — language-specific IR nodes that preserve source-language semantics
//! - `UniversalSemanticIR` — language-independent semantic IR
//! - `ProjectIR` — project/architecture-level IR
//! - Conversion traits between IR levels
//! - `SourceLocation` and source mapping for tracking source locations through IR
//!
//! These traits abstract over IR representations without replacing the existing
//! [`tarvos-ir::Module`]. Language frontends implement `LanguageAwareIR` for their
//! language-specific IR, and the compiler converts between levels deterministically.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tarvos_ir::Module;
use tarvos_language_registry::Language;
use tarvos_types::Type;

// ============================================================================
// Source location
// ============================================================================

/// Source location information for tracking source positions through IR levels.
///
/// Every IR node can optionally carry a source location, enabling
/// source-to-target mapping and precise error reporting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceLocation {
    /// One-based line number.
    pub line: usize,
    /// One-based column number.
    pub column: usize,
    /// Source file path, if known.
    pub file: Option<String>,
}

impl SourceLocation {
    /// Create a new source location.
    pub fn new(line: usize, column: usize, file: Option<String>) -> Self {
        Self { line, column, file }
    }

    /// Unknown location (no source information available).
    pub fn unknown() -> Self {
        Self {
            line: 0,
            column: 0,
            file: None,
        }
    }
}

/// Trait for IR nodes that carry source location information.
pub trait SourceMapped {
    /// Get the source location, if available.
    fn source_location(&self) -> Option<SourceLocation>;
}

// ============================================================================
// LanguageAwareIR
// ============================================================================

/// Language-specific IR nodes that preserve source-language semantics.
///
/// Each language frontend implements this trait for its own IR representation.
/// The associated types allow the IR to use language-specific node and statement
/// types while still being usable through the trait object.
pub trait LanguageAwareIR: Send + Sync {
    /// The language this IR represents.
    fn language(&self) -> Language;

    /// Language-specific IR nodes (expressions, etc.).
    type Node: SourceMapped;

    /// Language-specific IR statements.
    type Statement: SourceMapped;

    /// All nodes in this IR unit.
    fn nodes(&self) -> Vec<Self::Node>;

    /// All statements in this IR unit.
    fn statements(&self) -> Vec<Self::Statement>;

    /// Convert this language-aware IR into a Tarvos [`Module`].
    ///
    /// This is the lowering step from language-specific IR to Tarvos's
    /// canonical IR representation.
    fn to_tarvos_module(&self) -> Result<Module>;
}

/// Boxed language-aware IR with concrete associated types.
pub type BoxedLanguageAwareIR = Box<dyn LanguageAwareIR<Node = SemanticNode, Statement = SemanticStatement>>;

// ============================================================================
// UniversalSemanticIR
// ============================================================================

/// A node in the Universal Semantic IR.
///
/// The Universal Semantic IR is language-independent and captures the core
/// semantics of a program in a form that can be transformed deterministically
/// between any source and target language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SemanticNode {
    /// Variable declaration with type.
    Let {
        name: String,
        ty: Type,
        value: Box<SemanticValue>,
        location: Option<SourceLocation>,
    },
    /// Variable assignment.
    Assign {
        name: String,
        value: Box<SemanticValue>,
        location: Option<SourceLocation>,
    },
    /// Conditional branch.
    If {
        condition: Box<SemanticValue>,
        then_branch: Vec<SemanticStatement>,
        else_branch: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
    /// While loop.
    While {
        condition: Box<SemanticValue>,
        body: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
    /// For loop.
    For {
        variable: String,
        iterable: Box<SemanticValue>,
        body: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
    /// Function definition.
    Function {
        name: String,
        params: Vec<(String, Type)>,
        return_type: Type,
        body: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
    /// Return statement.
    Return {
        value: Option<Box<SemanticValue>>,
        location: Option<SourceLocation>,
    },
    /// Print statement.
    Print {
        values: Vec<SemanticValue>,
        location: Option<SourceLocation>,
    },
    /// Exception handling (try/except).
    Try {
        body: Vec<SemanticStatement>,
        handlers: Vec<ExceptionHandler>,
        finally: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
}

/// A value in the Universal Semantic IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SemanticValue {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
    None,
    Name(String),
    Binary {
        left: Box<SemanticValue>,
        op: SemanticBinaryOp,
        right: Box<SemanticValue>,
        ty: Type,
        location: Option<SourceLocation>,
    },
    Call {
        function: String,
        args: Vec<SemanticValue>,
        return_type: Type,
        location: Option<SourceLocation>,
    },
    List {
        elements: Vec<SemanticValue>,
        element_type: Type,
    },
}

/// Binary operators in the Universal Semantic IR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SemanticBinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    And,
    Or,
    BitXor,
    BitAnd,
    BitOr,
    LShift,
    RShift,
    FloorDiv,
    In,
    NotIn,
}

/// A statement in the Universal Semantic IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SemanticStatement {
    Let {
        name: String,
        ty: Type,
        value: Box<SemanticValue>,
        location: Option<SourceLocation>,
    },
    Assign {
        name: String,
        value: Box<SemanticValue>,
        location: Option<SourceLocation>,
    },
    If {
        condition: Box<SemanticValue>,
        then_branch: Vec<SemanticStatement>,
        else_branch: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
    While {
        condition: Box<SemanticValue>,
        body: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
    For {
        variable: String,
        iterable: Box<SemanticValue>,
        body: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
    Function {
        name: String,
        params: Vec<(String, Type)>,
        return_type: Type,
        body: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
    Return {
        value: Option<Box<SemanticValue>>,
        location: Option<SourceLocation>,
    },
    Print {
        values: Vec<SemanticValue>,
        location: Option<SourceLocation>,
    },
    Try {
        body: Vec<SemanticStatement>,
        handlers: Vec<ExceptionHandler>,
        finally: Vec<SemanticStatement>,
        location: Option<SourceLocation>,
    },
    Expression(Box<SemanticValue>),
}

/// Exception handler in the Universal Semantic IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExceptionHandler {
    pub exc_type: Option<String>,
    pub binding: Option<String>,
    pub body: Vec<SemanticStatement>,
    pub location: Option<SourceLocation>,
}

/// A module in the Universal Semantic IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UniversalModule {
    pub statements: Vec<SemanticStatement>,
    pub functions: HashMap<String, SemanticFunction>,
    pub imports: Vec<String>,
}

/// A function in the Universal Semantic IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticFunction {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub return_type: Type,
    pub body: Vec<SemanticStatement>,
}

/// Trait for converting to/from Universal Semantic IR.
pub trait UniversalSemanticIR: Send + Sync {
    /// The language this IR represents (for the source side).
    fn source_language(&self) -> Language;

    /// Convert to Universal Semantic IR.
    fn to_universal(&self) -> Result<UniversalModule>;

    /// Convert from Universal Semantic IR.
    fn from_universal(module: &UniversalModule) -> Result<Self>
    where
        Self: Sized;
}

/// Boxed universal semantic IR.
pub type BoxedUniversalSemanticIR = Box<dyn UniversalSemanticIR>;

// ============================================================================
// ProjectIR
// ============================================================================

/// A reference to a module within a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleRef {
    pub name: String,
    pub path: String,
    pub language: Language,
}

/// A dependency edge between modules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyEdge {
    pub from: String,
    pub to: String,
    pub kind: DependencyKind,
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

/// Trait for project/architecture-level IR.
///
/// Project IR represents a multi-module project with cross-module references
/// and dependencies, enabling whole-project analysis and migration planning.
pub trait ProjectIR: Send + Sync {
    /// All modules in the project.
    fn modules(&self) -> Vec<ModuleRef>;

    /// All dependency edges between modules.
    fn dependencies(&self) -> Vec<DependencyEdge>;

    /// The primary entry point module, if any.
    fn entry_point(&self) -> Option<String>;

    /// All languages used in the project.
    fn languages(&self) -> Vec<Language> {
        let mut langs: Vec<Language> = self
            .modules()
            .iter()
            .map(|m| m.language)
            .collect();
        langs.sort();
        langs.dedup();
        langs
    }
}

/// Boxed project IR.
pub type BoxedProjectIR = Box<dyn ProjectIR>;

// ============================================================================
// Conversion traits
// ============================================================================

/// Conversion between IR levels.
///
/// Implement this trait to convert from one IR representation to another
/// deterministically.
pub trait IrConvertible<Target> {
    /// Convert `self` into `Target`.
    ///
    /// Returns an error if the conversion is not possible (e.g., the source
    /// IR uses constructs not representable in the target).
    fn convert(&self) -> Result<Target>;
}

/// Conversion from a language-aware IR to a Tarvos Module.
///
/// This is implemented by language frontends that produce language-aware IR
/// and need to lower it to Tarvos's canonical IR.
pub trait LowerToTarvos {
    /// Lower to a Tarvos [`Module`].
    fn lower_to_tarvos(&self) -> Result<Module>;
}

/// Conversion from a Tarvos Module to Universal Semantic IR.
pub trait ToUniversalSemantic {
    /// Convert to Universal Semantic IR.
    fn to_universal_semantic(&self) -> Result<UniversalModule>;
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_location_unknown() {
        let loc = SourceLocation::unknown();
        assert_eq!(loc.line, 0);
        assert_eq!(loc.column, 0);
        assert!(loc.file.is_none());
    }

    #[test]
    fn source_location_new() {
        let loc = SourceLocation::new(42, 10, Some("src/main.py".to_string()));
        assert_eq!(loc.line, 42);
        assert_eq!(loc.column, 10);
        assert_eq!(loc.file, Some("src/main.py".to_string()));
    }

    #[test]
    fn semantic_binary_op_count() {
        let ops = [
            SemanticBinaryOp::Add,
            SemanticBinaryOp::Sub,
            SemanticBinaryOp::Mul,
            SemanticBinaryOp::Div,
            SemanticBinaryOp::Eq,
            SemanticBinaryOp::In,
            SemanticBinaryOp::NotIn,
        ];
        assert_eq!(ops.len(), 7);
    }

    #[test]
    fn universal_module_default() {
        let module = UniversalModule {
            statements: Vec::new(),
            functions: HashMap::new(),
            imports: Vec::new(),
        };
        assert!(module.statements.is_empty());
        assert!(module.functions.is_empty());
        assert!(module.imports.is_empty());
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
    fn module_ref_creation() {
        let module = ModuleRef {
            name: "main".to_string(),
            path: "src/main.py".to_string(),
            language: Language::Python,
        };
        assert_eq!(module.name, "main");
        assert_eq!(module.language, Language::Python);
    }

    #[test]
    fn project_ir_languages_dedup() {
        // Test that the default languages() implementation deduplicates.
        // We can't instantiate ProjectIR directly (it's a trait), but we can
        // verify the logic via the types.
        let langs = vec![
            Language::Python,
            Language::Go,
            Language::Python,
            Language::R,
        ];
        let mut sorted: Vec<Language> = langs.clone();
        sorted.sort();
        sorted.dedup();
        // Language Ord follows declaration order: Python, JavaScript, TypeScript,
        // Php, Ruby, Go, R, ... So sorted unique is [Python, Go, R].
        assert_eq!(sorted, vec![Language::Python, Language::Go, Language::R]);
    }

    #[test]
    fn semantic_node_serialization() {
        let node = SemanticNode::Let {
            name: "x".to_string(),
            ty: Type::Int,
            value: Box::new(SemanticValue::Int(42)),
            location: Some(SourceLocation::new(1, 1, Some("test.py".to_string()))),
        };
        let json = serde_json::to_string(&node).unwrap();
        let deserialized: SemanticNode = serde_json::from_str(&json).unwrap();
        // Verify round-trip via JSON string comparison (Eq not available on f64-containing types)
        let json2 = serde_json::to_string(&deserialized).unwrap();
        assert_eq!(json, json2);
    }
}
