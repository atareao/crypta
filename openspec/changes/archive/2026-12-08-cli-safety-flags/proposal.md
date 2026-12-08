# Change Proposal: CLI Safety Flags for Agent-Safe Secret Handling

## Why

Crypta is an encrypted secrets CLI (SOPS + age). Today there is no guided way for an AI agent to use it without exposing plaintext secrets in the model context. An MCP server was evaluated and discarded: the agent already has shell access, and an MCP doesn't enforce a security boundary (can be bypassed by calling `crypta` directly). The real boundary is the CLI itself.

This change adds two CLI flags that let an agent orchestrate secret-dependent workflows without ever seeing secret values:
- `render --out <path>` — render a template writing the result to a file, never to stdout
- `lookup --mask` / `get --mask` — show only metadata (key exists, length, mask) instead of the value

A companion skill `crypta` documents the safe agent flow: `list` → `render --out` → `lookup --mask`; plaintext `lookup`/`get` is forbidden in agent context.

## What Changes

### In Scope
- `render --out <path>`: write rendered template to file (0600), leave stdout empty
- `lookup --mask`: print only `🔒 Secreto 'KEY' existe (N caracteres).` — never the value
- `get --mask`: same metadata output, no clipboard interaction
- Error handling: non-zero exit, Spanish messages, no value leakage in errors
- Security hardening: 0600 permissions, symlink/hardlink/FIFO rejection, secrets.yml overwrite protection
- Tests: 19 integration tests covering all scenarios
- Skill `crypta`: safe agent workflow documentation
- Documentation: `docs/cli-safety-flags.md`

### Out of Scope
- MCP server (follow-up only if clients without shell need access)
- New secret storage backends
- Changes to encryption format

## Impact

### Contracts (CLI)
- `crypta render --out <PATH> [FILE]` — new `--out` flag
- `crypta lookup [KEY] --mask` — new `--mask` flag
- `crypta get [KEY] --mask` — new `--mask` flag

### Modules Affected
- `src/main.rs` — CLI definitions + command routing (already done)
- `src/secrets.rs` — `mask_metadata`, `mask` functions (already done)
- `src/templates.rs` — `render_file` used by render command (already done)
- `tests/cli_safety_flags_tests.rs` — 19 new integration tests (already done)

### Risk Assessment
- Low: additive flags, no breaking changes to existing commands
- Security-critical: all tests verify zero value leakage in stdout/stderr/errors/logs

## Acceptance Criteria
- [x] `crypta render --out <path>` writes file and prints nothing to stdout
- [x] `crypta lookup --mask` / `get --mask` never reveal value (stdout/stderr/logs)
- [x] Unit/integration tests for both flags pass (19 tests)
- [x] `just check` (fmt + clippy -D warnings + test) passes
- [x] Skill `crypta` available with documented safe flow
- [x] `docs/cli-safety-flags.md` with feature detail
