# Engineering Decisions

## Decision: Preserve existing compiler

All existing crates and functionality are preserved. New crates are added alongside, not replacing existing ones. No breaking API changes to existing crates.

## Decision: State file locations

- `.tarvos/autonomous/` for machine-readable state (progress, task_state, completed, failed, verification)
- `docs/tarvos-universal/` for human-readable documentation

No existing user data was overwritten; these directories did not previously exist.

## Decision: Phase 1 crate naming

New crate `tarvos-language-registry` follows existing naming convention (`tarvos-*`).

## Decision: Language support

12 initial languages tracked: Python, JavaScript, TypeScript, PHP, Ruby, Go, R, Lua, C, C++, Java, C#. Future languages via plugins. Support is tracked independently and honestly — none claimed as implemented yet.
