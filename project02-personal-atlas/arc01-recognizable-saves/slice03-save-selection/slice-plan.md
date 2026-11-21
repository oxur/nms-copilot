# Slice03 — Shared save selection and startup

Version 1.0. 2026-11-20. Open. [Arc01](../arc-plan.md) and [ledger](ledger.md). Current assignment [cc-prompt.md](cc-prompt.md).

Duncan continued the approved OpenAI GPT-6.2 Sol High CDC and GPT-6 Luna High CC arrangement through all of Arc01. This slice consumes independently accepted source a54ad569fa23cce57c277f54b50ad717093e22c1 on the clean dedicated source worktree. The two-contributor arrangement, independently reviewed local commits, and separate external-action authority remain binding. The current checkpoint is Slice03, after which advance through Slices04/05 and arc composition as evidence permits. CDC owns planning and review. CC owns the dedicated source branch from dispatch to return.

First usable outcome: use stable profiles and aliases through actual save-consuming CLI commands and Copilot startup, including headless startup. The last deliberate selection is reopened on startup, with explicit one-shot overrides and actionable unavailable errors. Introduce first-run native chooser and lossless legacy migration. Runtime switching and request-scoped MCP are later slices. The [approved startup choice](../arc-plan.md#decisions-and-held-work) and [UX constraints](../../artifacts/save-account-ux.md#selection-contract) govern. Binding decisions, call sites, and discriminating cases are in the assignment. Preserve accepted Slice01 inventory and Slice02 profile behavior.

Readiness: nms-save owns checked physical discovery and private native evidence, with the registry already using a synchronized atomic transaction. nms-cli routes through main's resolver, list's model-backed dispatch, and import/export fallback helpers. nms-copilot main resolves before model/cache/watch or transport startup, and setup currently writes config and groups accounts by directory. New chooser belongs at that startup boundary. Existing Config preserves path/file/dir precedence and compatibility inline TOML; environment is currently folded into the configuration object and must be kept distinguishable for migration. Reuse dialoguer already linked in Copilot and currently pinned TOML for shared material. No new service or broad config rewrite.

Candidate gates: format, lint, affected tests, real synthetic CLI/headless and native PTY chooser/cancel replay. CDC runs the full native-capable workspace tests serially after handoff. Preserve the real household chooser and switching witness under A01-06. A synthetic native terminal run can establish this slice's chooser behavior, and cannot substitute for a required household witness.

## Assignment history

| Assignment | Date | Predecessor | Disposition |
| --- | --- | --- | --- |
| cc-prompt.md | 2026-11-20 | None | Initial Slice03 task |
