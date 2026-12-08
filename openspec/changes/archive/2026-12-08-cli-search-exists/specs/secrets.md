# Spec Delta: src/secrets.rs — Search and Exists Functions

## Contracts

### `search_keys(secrets_file: &str, pattern: &str, is_glob: bool) -> Result<Vec<String>>`

Returns list of keys matching pattern.

**Parameters:**
- `secrets_file`: path to encrypted secrets file
- `pattern`: substring or glob pattern
- `is_glob`: if true, use glob matching; else case-insensitive substring

**Returns:** `Vec<String>` of matching keys (sorted alphabetically)

**Behavior:**
- Decrypts file via sops
- Parses YAML, extracts keys from top-level mapping
- Matches keys (not values)
- Case-insensitive for substring; `fnmatch` for glob
- Returns empty vec if no matches (not an error)

### `key_exists(secrets_file: &str, key: &str) -> Result<bool>`

Checks if a key exists in the store.

**Parameters:**
- `secrets_file`: path to encrypted secrets file
- `key`: exact key name

**Returns:** `bool` — true if key exists, false if not

**Errors:**
- File not found
- SOPS decryption failure
- YAML parse error

**Behavior:**
- Does NOT validate value type (key exists = true even if value is non-string)
- Only checks key presence in top-level mapping

## Scenarios (BDD)

### Scenario: search_keys returns matching keys sorted
**Given** a secrets store with keys `Z_KEY`, `A_KEY`, `M_KEY`
**When** calling `search_keys(file, "KEY", false)`
**Then** returns `["A_KEY", "M_KEY", "Z_KEY"]`

### Scenario: search_keys with glob pattern
**Given** a secrets store with keys `DB_HOST`, `DB_PORT`, `API_KEY`
**When** calling `search_keys(file, "DB_*", true)`
**Then** returns `["DB_HOST", "DB_PORT"]`

### Scenario: search_keys empty pattern returns all
**Given** a secrets store with keys `A`, `B`, `C`
**When** calling `search_keys(file, "", false)`
**Then** returns `["A", "B", "C"]`

### Scenario: key_exists returns true for existing key
**Given** a secrets store with key `API_KEY`
**When** calling `key_exists(file, "API_KEY")`
**Then** returns `Ok(true)`

### Scenario: key_exists returns false for missing key
**Given** a secrets store with key `API_KEY`
**When** calling `key_exists(file, "MISSING")`
**Then** returns `Ok(false)`

### Scenario: key_exists returns true for non-string value
**Given** a secrets store with `API_KEY=12345` (integer)
**When** calling `key_exists(file, "API_KEY")`
**Then** returns `Ok(true)`
