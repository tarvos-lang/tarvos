//! # tarvos-plugin-api
//!
//! Trait-based plugin contracts for Tarvos Universal.
//!
//! This crate defines the plugin interfaces that enable extensible language
//! support, IR adaptation, and source generation. Plugins are discovered and
//! managed through [`PluginRegistry`].
//!
//! Design principles:
//! - **Trait-based**: plugins implement Rust traits; no complex plugin runtime.
//! - **Deterministic**: plugin traits return `Result`, never panic on invalid input.
//! - **Simple**: the smallest trait set that satisfies real requirements.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use tarvos_ir::Module;
use tarvos_language_registry::{Capability, CompatibilityLevel, Language};

// ============================================================================
// Parsed AST
// ============================================================================

/// A parsed AST from any language frontend, in a language-agnostic wrapper.
///
/// Frontends parse source code into this structure. The `nodes` field holds
/// the language-specific AST as a serde_json value, keeping this crate free of
/// language-specific AST definitions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedAst {
    pub language: Language,
    pub source: String,
    pub nodes: serde_json::Value,
}

// ============================================================================
// LanguagePlugin trait
// ============================================================================

/// The primary plugin trait for a language frontend.
///
/// A `LanguagePlugin` knows how to parse source code for a specific language
/// and lower it into Tarvos IR. Plugins are registered with a
/// [`PluginRegistry`] and looked up by [`Language`].
pub trait LanguagePlugin: Send + Sync {
    /// The language this plugin handles.
    fn language_id(&self) -> Language;

    /// Human-readable name of the language.
    fn name(&self) -> &'static str;

    /// File extensions (without leading dot) handled by this plugin.
    fn file_extensions(&self) -> &'static [&'static str];

    /// Whether this plugin can parse a file at the given path.
    fn can_parse(&self, path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");
        self.file_extensions().iter().any(|e| *e == ext)
    }

    /// Parse source code into a [`ParsedAst`].
    ///
    /// Returns an error if the source cannot be parsed. The error should
    /// include source location information where possible.
    fn parse(&self, source: &str) -> Result<ParsedAst>;

    /// Lower a [`ParsedAst`] into Tarvos IR [`Module`].
    ///
    /// This performs AST → IR lowering specific to the language. Returns an
    /// error if the AST contains constructs that cannot be represented in IR.
    fn lower(&self, ast: ParsedAst) -> Result<Module>;

    /// The capabilities this plugin claims, with their compatibility levels.
    ///
    /// Default: all capabilities at `CompatibilityLevel::Planned`.
    fn capabilities(&self) -> Vec<(Capability, CompatibilityLevel)> {
        let mut caps = Vec::new();
        for cap in [
            Capability::Parsing,
            Capability::AstLowering,
            Capability::IrGeneration,
        ] {
            caps.push((cap, CompatibilityLevel::Planned));
        }
        caps
    }
}

/// Boxed, sendable language plugin.
pub type BoxedLanguagePlugin = Box<dyn LanguagePlugin>;

// ============================================================================
// ParserAdapter trait
// ============================================================================

/// Adapter for converting raw parser output into a [`ParsedAst`].
///
/// Different language frontends may produce ASTs in different formats (JSON,
/// custom structs, etc.). A `ParserAdapter` normalizes them into [`ParsedAst`].
pub trait ParserAdapter: Send + Sync {
    /// The language this adapter handles.
    fn language_id(&self) -> Language;

    /// Convert raw parser output into a [`ParsedAst`].
    fn adapt(&self, raw: serde_json::Value, source: String) -> Result<ParsedAst>;
}

/// Boxed parser adapter.
pub type BoxedParserAdapter = Box<dyn ParserAdapter>;

// ============================================================================
// IRAdapter trait
// ============================================================================

/// Adapter for converting between Tarvos IR and language-specific IR forms.
///
/// Used when a language frontend produces an IR that differs from Tarvos's
/// canonical [`Module`] representation.
pub trait IRAdapter: Send + Sync {
    /// The language this adapter handles.
    fn language_id(&self) -> Language;

    /// Convert a language-specific IR value into Tarvos [`Module`].
    fn to_tarvos_ir(&self, value: serde_json::Value) -> Result<Module>;

    /// Convert a Tarvos [`Module`] into a language-specific IR value.
    fn from_tarvos_ir(&self, module: &Module) -> Result<serde_json::Value>;
}

/// Boxed IR adapter.
pub type BoxedIRAdapter = Box<dyn IRAdapter>;

// ============================================================================
// SourceGenerator trait
// ============================================================================

/// Trait for generating target source code from Tarvos IR.
///
/// A `SourceGenerator` takes a Tarvos [`Module`] and emits source code in a
/// target language.
pub trait SourceGenerator: Send + Sync {
    /// The target language this generator produces.
    fn target_language(&self) -> Language;

    /// Human-readable name of the generator.
    fn name(&self) -> &'static str;

    /// File extension for generated files (without leading dot).
    fn file_extension(&self) -> &'static str;

    /// Generate target source code from a Tarvos [`Module`].
    fn generate(&self, module: &Module) -> Result<String>;
}

/// Boxed source generator.
pub type BoxedSourceGenerator = Box<dyn SourceGenerator>;

// ============================================================================
// PluginRegistry
// ============================================================================

/// Registry for discovering and managing language plugins.
///
/// Plugins are registered by [`Language`] and can be looked up for parsing,
/// lowering, and code generation. The registry is the single point of plugin
/// discovery for the Tarvos compiler.
#[derive(Default)]
pub struct PluginRegistry {
    plugins: HashMap<Language, BoxedLanguagePlugin>,
    parsers: HashMap<Language, BoxedParserAdapter>,
    ir_adapters: HashMap<Language, BoxedIRAdapter>,
    generators: HashMap<Language, BoxedSourceGenerator>,
}

impl PluginRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a language plugin.
    ///
    /// Returns `true` if the plugin was newly inserted, `false` if a plugin
    /// for the same language already existed and was overwritten.
    pub fn register_plugin(&mut self, plugin: BoxedLanguagePlugin) -> bool {
        let lang = plugin.language_id();
        self.plugins.insert(lang, plugin).is_none()
    }

    /// Register a parser adapter.
    pub fn register_parser(&mut self, adapter: BoxedParserAdapter) -> bool {
        let lang = adapter.language_id();
        self.parsers.insert(lang, adapter).is_none()
    }

    /// Register an IR adapter.
    pub fn register_ir_adapter(&mut self, adapter: BoxedIRAdapter) -> bool {
        let lang = adapter.language_id();
        self.ir_adapters.insert(lang, adapter).is_none()
    }

    /// Register a source generator.
    pub fn register_generator(&mut self, generator: BoxedSourceGenerator) -> bool {
        let lang = generator.target_language();
        self.generators.insert(lang, generator).is_none()
    }

    /// Look up a language plugin by language.
    pub fn plugin(&self, language: Language) -> Option<&dyn LanguagePlugin> {
        self.plugins.get(&language).map(|p| p.as_ref())
    }

    /// Look up a parser adapter by language.
    pub fn parser(&self, language: Language) -> Option<&dyn ParserAdapter> {
        self.parsers.get(&language).map(|p| p.as_ref())
    }

    /// Look up an IR adapter by language.
    pub fn ir_adapter(&self, language: Language) -> Option<&dyn IRAdapter> {
        self.ir_adapters.get(&language).map(|p| p.as_ref())
    }

    /// Look up a source generator by language.
    pub fn generator(&self, language: Language) -> Option<&dyn SourceGenerator> {
        self.generators.get(&language).map(|p| p.as_ref())
    }

    /// List all languages that have a registered plugin.
    pub fn languages(&self) -> Vec<Language> {
        let mut result: Vec<Language> = self.plugins.keys().copied().collect();
        result.sort_by(|a, b| a.name().cmp(b.name()));
        result
    }

    /// Check whether a language has a plugin registered.
    pub fn has_plugin(&self, language: Language) -> bool {
        self.plugins.contains_key(&language)
    }

    /// Parse source using the registered plugin for the source's language.
    pub fn parse_with_plugin(
        &self,
        language: Language,
        source: &str,
    ) -> Result<ParsedAst> {
        let plugin = self
            .plugin(language)
            .ok_or_else(|| anyhow::anyhow!("no plugin registered for language {language}"))?;
        plugin.parse(source)
    }

    /// Lower a parsed AST using the registered plugin for the language.
    pub fn lower_with_plugin(
        &self,
        language: Language,
        ast: ParsedAst,
    ) -> Result<Module> {
        let plugin = self
            .plugin(language)
            .ok_or_else(|| anyhow::anyhow!("no plugin registered for language {language}"))?;
        plugin.lower(ast)
    }

    /// Generate target source using the registered generator for the language.
    pub fn generate_with_plugin(
        &self,
        language: Language,
        module: &Module,
    ) -> Result<String> {
        let generator = self
            .generator(language)
            .ok_or_else(|| {
                anyhow::anyhow!("no source generator registered for language {language}")
            })?;
        generator.generate(module)
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A mock plugin for testing.
    struct MockPlugin {
        lang: Language,
    }

    impl LanguagePlugin for MockPlugin {
        fn language_id(&self) -> Language {
            self.lang
        }

        fn name(&self) -> &'static str {
            "Mock Language"
        }

        fn file_extensions(&self) -> &'static [&'static str] {
            &["mock"]
        }

        fn parse(&self, source: &str) -> Result<ParsedAst> {
            Ok(ParsedAst {
                language: self.lang,
                source: source.to_string(),
                nodes: json!({"type": "module", "body": []}),
            })
        }

        fn lower(&self, _ast: ParsedAst) -> Result<Module> {
            Ok(Module {
                statements: vec![],
            })
        }
    }

    /// A mock source generator for testing.
    struct MockGenerator {
        lang: Language,
    }

    impl SourceGenerator for MockGenerator {
        fn target_language(&self) -> Language {
            self.lang
        }

        fn name(&self) -> &'static str {
            "Mock Generator"
        }

        fn file_extension(&self) -> &'static str {
            "rs"
        }

        fn generate(&self, _module: &Module) -> Result<String> {
            Ok("fn main() {}\n".to_string())
        }
    }

    #[test]
    fn plugin_register_and_lookup() {
        let mut reg = PluginRegistry::new();
        assert!(!reg.has_plugin(Language::Go));

        let inserted = reg.register_plugin(Box::new(MockPlugin { lang: Language::Go }));
        assert!(inserted);

        let overwritten = reg.register_plugin(Box::new(MockPlugin { lang: Language::Go }));
        assert!(!overwritten);

        assert!(reg.has_plugin(Language::Go));
        let plugin = reg.plugin(Language::Go).unwrap();
        assert_eq!(plugin.language_id(), Language::Go);
        assert_eq!(plugin.name(), "Mock Language");
    }

    #[test]
    fn generator_register_and_lookup() {
        let mut reg = PluginRegistry::new();
        let inserted = reg.register_generator(Box::new(MockGenerator { lang: Language::Python }));
        assert!(inserted);

        let overwritten = reg.register_generator(Box::new(MockGenerator { lang: Language::Python }));
        assert!(!overwritten);

        let gen = reg.generator(Language::Python).unwrap();
        assert_eq!(gen.target_language(), Language::Python);
        assert_eq!(gen.name(), "Mock Generator");
    }

    #[test]
    fn registry_languages_sorted() {
        let mut reg = PluginRegistry::new();
        reg.register_plugin(Box::new(MockPlugin { lang: Language::Go }));
        reg.register_plugin(Box::new(MockPlugin { lang: Language::Python }));
        reg.register_plugin(Box::new(MockPlugin { lang: Language::C }));

        let langs = reg.languages();
        assert_eq!(langs, vec![Language::C, Language::Go, Language::Python]);
    }

    #[test]
    fn parse_with_plugin() {
        let mut reg = PluginRegistry::new();
        reg.register_plugin(Box::new(MockPlugin { lang: Language::Python }));

        let ast = reg.parse_with_plugin(Language::Python, "x = 1").unwrap();
        assert_eq!(ast.language, Language::Python);
        assert_eq!(ast.source, "x = 1");
    }

    #[test]
    fn parse_with_plugin_missing() {
        let reg = PluginRegistry::new();
        let result = reg.parse_with_plugin(Language::Go, "x = 1");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("no plugin registered for language Go"));
    }

    #[test]
    fn can_parse_by_extension() {
        let plugin = MockPlugin { lang: Language::Python };
        // MockPlugin has extensions ["mock"], so "script.mock" matches.
        assert!(plugin.can_parse(Path::new("script.mock")));
        assert!(!plugin.can_parse(Path::new("script.py")));
        assert!(!plugin.can_parse(Path::new("script.js")));
        assert!(!plugin.can_parse(Path::new("script")));
    }

    #[test]
    fn generate_with_plugin() {
        let mut reg = PluginRegistry::new();
        reg.register_generator(Box::new(MockGenerator { lang: Language::Python }));

        let module = Module { statements: vec![] };
        let output = reg.generate_with_plugin(Language::Python, &module).unwrap();
        assert_eq!(output, "fn main() {}\n");
    }

    #[test]
    fn plugin_capabilities_default() {
        let plugin = MockPlugin { lang: Language::Python };
        let caps = plugin.capabilities();
        assert_eq!(caps.len(), 3);
        assert!(caps.contains(&(
            Capability::Parsing,
            CompatibilityLevel::Planned
        )));
    }
}
