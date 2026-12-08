# Change Proposal: CLI Search and Exists Commands

## Why

Agents and scripts need two common operations that are currently missing:
- **Search**: find keys matching a pattern (substring, prefix, glob) without listing all secrets
- **Exists**: boolean check if a key exists (exit 0/1), useful for scripting without parsing output

Both complement the safety flags (`--mask`, `--out`) by providing read-only, no-value-exposure operations.

## What Changes

### In Scope
- `crypta search <PATTERN>` — list keys matching pattern (substring by default, `--glob` for glob)
- `crypta exists <KEY>` — exit 0 if key exists, 1 if not; no output, no value exposure
- Both respect safety: never print values, work with `--log-access` for audit
- Tests for both commands
- Documentation updates

### Out of Scope
- Regex patterns (substring/glob sufficient for now)
- Value search (keys only)

## Impact

### Contracts (CLI)
- `crypta search [OPTIONS] <PATTERN>` — new command
- `crypta exists <KEY>` — new command

### Modules Affected
- `src/main.rs` — CLI definitions + command routing
- `src/secrets.rs` — new `search_keys`, `key_exists` functions
- `tests/` — new integration tests

### Risk Assessment
- Low: read-only operations, no secret exposure
- Complements existing safety model

## Acceptance Criteria
- [ ] `crypta search foo` lists keys containing "foo"
- [ ] `crypta search --glob "DB_*"` lists keys with glob pattern
- [ ] `crypta exists KEY` exits 0 if exists, 1 if not; stdout/stderr empty
- [ ] Both support `--log-access` for audit
- [ ] Tests pass, `just check` green
- [ ] Docs updated
