# Spec Delta: src/main.rs — Search and Exists Commands

## Contracts

### `search [OPTIONS] <PATTERN>`

Lists secret keys matching a pattern.

**Parameters:**
- `PATTERN` (required): substring to match (case-insensitive)
- `--glob` / `-g`: treat pattern as glob (e.g., `DB_*`, `*_PASSWORD`)
- `--log-access`: optional audit log entry

**Output (success):**
```
DB_HOST
DB_PASSWORD
API_KEY
```
(one key per line, no prefix, no values)

**Behavior:**
- Case-insensitive substring match by default
- With `--glob`: uses `fnmatch` semantics (`*`, `?`, `[range]`)
- Empty pattern matches all keys (equivalent to `list`)
- No keys matched: exit 0, stdout empty
- Never prints values
- If `--log-access`: writes `search | pattern` to audit log

### `exists <KEY>`

Checks if a key exists in the store.

**Parameters:**
- `KEY` (required): exact key name (or `SECRET_ID` env var)
- `--log-access`: optional audit log entry

**Output:** None (stdout/stderr always empty)

**Exit codes:**
- `0` — key exists
- `1` — key does not exist
- `2` — other error (file not found, sops error, etc.)

**Behavior:**
- No output ever (not even errors to stdout; errors go to stderr)
- Does not decrypt values (only checks key presence in YAML)
- If `--log-access`: writes `exists | key` to audit log

## Scenarios (BDD)

### Scenario: search with substring match
**Given** a secrets store with keys `DB_HOST`, `DB_PASSWORD`, `API_KEY`, `REDIS_URL`
**When** running `crypta search DB`
**Then** exit code is 0
**And** stdout contains `DB_HOST` and `DB_PASSWORD` (one per line)
**And** stdout does not contain `API_KEY` or `REDIS_URL`
**And** stderr is empty

### Scenario: search with glob pattern
**Given** a secrets store with keys `DB_HOST`, `DB_PASSWORD`, `API_KEY`, `AWS_SECRET`
**When** running `crypta search --glob "*_PASSWORD"`
**Then** exit code is 0
**And** stdout contains `DB_PASSWORD`
**And** stdout does not contain `DB_HOST`

### Scenario: search with no matches
**Given** a secrets store with keys `DB_HOST`, `API_KEY`
**When** running `crypta search NONEXISTENT`
**Then** exit code is 0
**And** stdout is empty
**And** stderr is empty

### Scenario: search empty pattern lists all
**Given** a secrets store with keys `DB_HOST`, `API_KEY`
**When** running `crypta search ""`
**Then** exit code is 0
**And** stdout contains both keys

### Scenario: exists with existing key
**Given** a secrets store with key `API_KEY`
**When** running `crypta exists API_KEY`
**Then** exit code is 0
**And** stdout is empty
**And** stderr is empty

### Scenario: exists with missing key
**Given** a secrets store with key `API_KEY`
**When** running `crypta exists MISSING`
**Then** exit code is 1
**And** stdout is empty
**And** stderr is empty

### Scenario: exists with SECRET_ID env var
**Given** a secrets store with key `API_KEY`
**And** `SECRET_ID=API_KEY`
**When** running `crypta exists`
**Then** exit code is 0

### Scenario: exists with non-string value still returns 0
**Given** a secrets store with `API_KEY=12345` (YAML integer)
**When** running `crypta exists API_KEY`
**Then** exit code is 0 (key exists, value type irrelevant)

### Scenario: search --log-access writes audit entry
**Given** a secrets store with keys `DB_HOST`, `DB_PASSWORD`
**When** running `crypta search --log-access DB`
**Then** exit code is 0
**And** `access.log` contains `search | DB`

### Scenario: exists --log-access writes audit entry
**Given** a secrets store with key `API_KEY`
**When** running `crypta exists --log-access API_KEY`
**Then** exit code is 0
**And** `access.log` contains `exists | API_KEY`
