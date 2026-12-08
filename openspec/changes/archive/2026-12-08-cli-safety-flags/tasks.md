# Tasks: cli-safety-flags

## Implementation Tasks

- [x] `render --out <path>` flag in CLI (src/main.rs)
- [x] `lookup --mask` flag in CLI (src/main.rs)
- [x] `get --mask` flag in CLI (src/main.rs)
- [x] `mask_metadata` function in secrets.rs
- [x] `mask` function in secrets.rs
- [x] `write_private_output` with 0600 + symlink/hardlink/FIFO protection (src/main.rs)
- [x] 19 integration tests in tests/cli_safety_flags_tests.rs
- [x] `just check` passes (fmt + clippy -D warnings + test)

## Documentation Tasks

- [x] Create skill `crypta` with safe agent workflow
- [x] Create `docs/cli-safety-flags.md` with feature documentation

## Archive

- [x] Run `openspec archive cli-safety-flags` after all tasks complete
