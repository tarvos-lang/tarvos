pub fn embedded_runtime_source() -> String {
    const ENVIRONMENT_MODULE: &str = "mod environment;";
    const ENVIRONMENT_EXPORT: &str =
        "#[allow(unused_imports)]\npub use self::environment::Environment;";
    const EMBEDDER_DECLARATION: &str = "mod embed;\npub use self::embed::embedded_runtime_source;";
    let source = include_str!("lib.rs").replace("\r\n", "\n");
    assert!(
        source.contains(ENVIRONMENT_MODULE),
        "tarvos-val embedded environment declaration changed"
    );
    assert!(
        source.contains(ENVIRONMENT_EXPORT),
        "tarvos-val embedded environment export changed"
    );
    assert!(
        source.contains(EMBEDDER_DECLARATION),
        "tarvos-val embedded source declaration changed"
    );

    let source = source.replace(EMBEDDER_DECLARATION, "");
    let environment = include_str!("environment.rs");
    let replacement = format!("mod environment {{\n{environment}\n}}");
    let source = source.replace(ENVIRONMENT_MODULE, &replacement);
    source.replace(ENVIRONMENT_EXPORT, "")
}
