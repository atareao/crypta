# Spec Delta: src/templates.rs — Render to File (Agent-Safe)

## Contracts

### `render_file(secrets_file: &str, file_path: Option<&str>) -> Result<String>`

Reads template from file (or stdin if None), renders with secrets, returns rendered string.

**Note:** This function returns the rendered string. The CLI `render --out` command in `main.rs` handles writing to file via `write_private_output`. No changes needed here for the feature.

## Scenarios (BDD)

### Scenario: render_file substitutes variables from secrets
**Given** a secrets store with `DB_HOST=localhost` and `DB_PORT=5432`
**And** a template file `t.j2` with content `host={{ DB_HOST }} port={{ DB_PORT }}`
**When** calling `render_file(secrets_file, Some("t.j2"))`
**Then** returns `host=localhost port=5432`

### Scenario: render_file errors on undefined variable without leaking values
**Given** a secrets store with `DB_PASSWORD=secret123`
**And** a template file `t.j2` with content `{{ MISSING }}`
**When** calling `render_file(secrets_file, Some("t.j2"))`
**Then** returns error "La variable 'MISSING' no existe en el store de secretos"
**And** error message does not contain `secret123`
