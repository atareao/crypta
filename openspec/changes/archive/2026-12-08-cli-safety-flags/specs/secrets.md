# Spec Delta: src/secrets.rs — Mask Metadata Functions

## Contracts

### `mask_metadata(secrets_file: &str, key: &str) -> Result<SecretMetadata>`

Returns metadata about a secret without exposing its value.

**Returns:**
```rust
pub struct SecretMetadata {
    pub key: String,
    pub length: usize,  // character count, not bytes
}
```

**Errors:**
- File not found
- SOPS decryption failure
- Key not found: "La clave 'KEY' no existe"
- Value not a string: "El valor de la clave 'KEY' no es una cadena de texto"

### `mask(secrets_file: &str, key: &str, log_access: bool, action: &str) -> Result<()>`

Prints metadata to stdout, optionally logs audit entry.

**Output:**
```
🔒 Secreto 'KEY' existe (N caracteres).
```

**Behavior:**
- Uses `mask_metadata` internally
- If `log_access=true`, writes to `access.log` with `action` ("get" or "lookup")
- Audit log format: `[YYYY-MM-DD HH:MM:SS] user | action | key`
- Never logs the secret value

## Scenarios (BDD)

### Scenario: mask_metadata returns correct character count
**Given** a secrets store with `PASSWORD=contraseña` (10 chars, 11 bytes)
**When** calling `mask_metadata(secrets_file, "PASSWORD")`
**Then** returns `SecretMetadata { key: "PASSWORD", length: 10 }`

### Scenario: mask_metadata rejects non-string values
**Given** a secrets store with `API_TOKEN=12345` (YAML integer)
**When** calling `mask_metadata(secrets_file, "API_TOKEN")`
**Then** returns error "El valor de la clave 'API_TOKEN' no es una cadena de texto"

### Scenario: mask prints formatted metadata
**Given** a secrets store with `API_TOKEN=abcdef123456`
**When** calling `mask(secrets_file, "API_TOKEN", false, "lookup")`
**Then** stdout receives `🔒 Secreto 'API_TOKEN' existe (12 caracteres).\n`
**And** returns Ok(())

### Scenario: mask with log_access writes audit entry without value
**Given** a secrets store with `API_TOKEN=secret123`
**When** calling `mask(secrets_file, "API_TOKEN", true, "lookup")`
**Then** stdout receives metadata line
**And** `access.log` contains `[timestamp] user | lookup | API_TOKEN`
**And** `access.log` does not contain `secret123`
