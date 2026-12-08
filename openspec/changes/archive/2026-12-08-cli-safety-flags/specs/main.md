# Spec Delta: src/main.rs — CLI Safety Flags

## Contracts

### `render --out <PATH> [FILE]`

Renders a Jinja2 template using secrets from the store, writes result to `PATH` instead of stdout.

**Parameters:**
- `file` (optional): template file path; if omitted, reads from stdin
- `--out <PATH>`: output file path (required for agent-safe mode)

**Behavior:**
- On success: exit 0, stdout empty, file created with 0600 permissions
- On error: exit != 0, Spanish error to stderr, no secret leakage
- Rejects: symlinks, hardlinks to secrets.yml, FIFOs, non-regular files, directories

### `lookup [KEY] --mask`

Shows secret metadata without revealing value.

**Parameters:**
- `key` (optional): secret key; falls back to `SECRET_ID` env var
- `--mask`: enable metadata-only mode
- `--log-access`: optional audit log entry

**Output (success):**
```
🔒 Secreto 'KEY' existe (N caracteres).
```

**Behavior:**
- Never prints value to stdout/stderr
- Counts characters (not bytes) for length
- Non-string values: error "no es una cadena de texto"
- Missing key: error "no existe"

### `get [KEY] --mask`

Same metadata output as `lookup --mask`, but does NOT copy to clipboard.

**Parameters:** Same as `lookup --mask`

**Behavior:**
- Identical stdout output to `lookup --mask`
- No clipboard interaction (works headless)
- Audit log if `--log-access`

## Scenarios (BDD)

### Scenario: render --out writes file, leaves stdout empty
**Given** a secrets store with `DB_HOST=localhost` and `DB_PASSWORD=secret123`
**And** a template file `t.j2` with content `Host: {{ DB_HOST }}; Pass: {{ DB_PASSWORD }}`
**When** running `crypta render --out rendered.conf t.j2`
**Then** exit code is 0
**And** stdout is empty
**And** `rendered.conf` contains `Host: localhost; Pass: secret123`
**And** `rendered.conf` has permissions 0600
**And** stderr does not contain `secret123`

### Scenario: render --out with template error leaks no secrets
**Given** a secrets store with `DB_PASSWORD=secret123`
**And** a template file `t.j2` with content `{{ DB_PASSWORD | int }}` (invalid filter)
**When** running `crypta render --out out.txt t.j2`
**Then** exit code != 0
**And** stdout is empty
**And** stderr does not contain `secret123`
**And** stderr does not contain "Referenced variables"
**And** `out.txt` does not exist

### Scenario: lookup --mask shows metadata only
**Given** a secrets store with `API_TOKEN=abcdef123456`
**When** running `crypta lookup API_TOKEN --mask`
**Then** exit code is 0
**And** stdout is `🔒 Secreto 'API_TOKEN' existe (12 caracteres).\n`
**And** stdout does not contain `abcdef123456`
**And** stderr does not contain `abcdef123456`

### Scenario: get --mask works headless (no clipboard)
**Given** a secrets store with `API_TOKEN=abcdef123456`
**When** running `crypta get API_TOKEN --mask` with no DISPLAY/WAYLAND_DISPLAY
**Then** exit code is 0
**And** stdout is `🔒 Secreto 'API_TOKEN' existe (12 caracteres).\n`
**And** no clipboard error occurs
**And** stdout/stderr do not contain `abcdef123456`

### Scenario: mask with non-string value errors without leaking
**Given** a secrets store with `API_TOKEN=12345` (YAML number, not string)
**When** running `crypta lookup API_TOKEN --mask`
**Then** exit code != 0
**And** stderr contains "no es una cadena"
**And** stderr does not contain "no existe"
**And** stdout/stderr do not contain `12345`

### Scenario: mask --log-access writes audit log without value
**Given** a secrets store with `API_TOKEN=secret123`
**When** running `crypta lookup API_TOKEN --mask --log-access`
**Then** exit code is 0
**And** `access.log` contains line with `lookup` and `API_TOKEN`
**And** `access.log` does not contain `secret123`
