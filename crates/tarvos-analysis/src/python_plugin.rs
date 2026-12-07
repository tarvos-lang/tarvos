use tarvos_plugin_api::{LanguagePlugin, ParsedAst, Module, Language, PluginRegistry, BoxedLanguagePlugin};

use tarvos_ast::Module as AstModule;
use anyhow::Result;
use serde_json::Value;
use compiler::parse_python;

// === Python LanguagePlugin Implementation ===

/// A language plugin for Python source code.
/// Wraps the existing compiler's parse_python infrastructure.
struct PythonPlugin;

impl LanguagePlugin for PythonPlugin {
    fn language_id(&self) -> Language {
        Language::Python
    }

    fn name(&self) -> &'static str {
        "Python"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["py", "pyi"]
    }

    fn parse(&self, source: &str) -> Result<ParsedAst> {
        // Use the existing compiler infrastructure to parse Python
        let module = parse_python(source)
            .map_err(|e| anyhow::anyhow!("Python parse error: {}", e))?;

        // Convert the Module to a serde_json Value for the nodes field
        let nodes = serde_json::to_value(&module)
            .map_err(|e| anyhow::anyhow!("JSON serialization error: {}", e))?;

        Ok(ParsedAst {
            language: Language::Python,
            source: source.to_string(),
            nodes,
        })
    }

    fn lower(&self, ast: ParsedAst) -> Result<Module> {
        // Deserialize the nodes back into a Module
        let module = serde_json::from_value::<AstModule>(ast.nodes)
            .map_err(|e| anyhow::anyhow!("JSON deserialization error: {}", e))?;

        Ok(module)
    }
}

// === Boxed Plugin Type ===

pub type BoxedPythonPlugin = Box<dyn LanguagePlugin>;

// === Registration Function ===

/// Register a Python language plugin with the given registry.
pub fn register_python_plugin(reg: &mut PluginRegistry) -> bool {
    let plugin = Box::new(PythonPlugin) as BoxedLanguagePlugin;
    reg.register_plugin(plugin)
}