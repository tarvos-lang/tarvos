# Tarvos Universal Architecture (Phase 1 Foundation)

## Design Principles

1. **Preserve existing compiler** — the Python-to-Rust compiler remains fully functional.
2. **Additive, not replacement** — new crates added alongside existing ones; no breaking API changes.
3. **Deterministic core** — parsing, semantic analysis, IR construction, code generation, verification are deterministic.
4. **AI as proposal, not truth** — AI output is validated before use.
5. **Honest capability tracking** — languages and features are listed as supported only when tested.

## Layered Architecture (candidate)

```
Existing Python Compiler (preserved)
       |
       v
tarvos-language-registry   (Language + Capability registry)
tarvos-plugin-api          (Plugin trait contracts)
tarvos-language-ir         (Language-aware IR)
tarvos-semantic-ir         (Universal Semantic IR)
tarvos-project-ir          (Project / Architecture IR)
tarvos-migration-core      (Deterministic transformation engine)
tarvos-project-intelligence (Repository scanning, detection)
tarvos-ai-core             (AI provider abstraction, validation)
tarvos-verification        (Differential testing, gates)
tarvos-cli                 (Extended CLI integration)
```

No crates created yet beyond `tarvos-language-registry` (planned).

## Existing Dependency Tree (for reference)

```
tarvos-cli
├── tarvos-core
│   ├── tarvos-ruff-frontend (compiler crate)
│   ├── tarvos-analysis
│   ├── tarvos-ast
│   ├── tarvos-ir
│   ├── tarvos-optimizer
│   ├── tarvos-parser
│   └── tarvos-codegen-rust
├── tarvos-ast
├── tarvos-parser
├── tarvos-ir
├── tarvos-analysis
├── tarvos-optimizer
├── tarvos-codegen-rust
├── tarvos-codegen-wasm
├── tarvos-codegen-cloud
└── which
```
