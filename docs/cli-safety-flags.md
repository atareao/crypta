# CLI Safety Flags — `render --out`, `lookup --mask`, `get --mask`

## Resumen

Dos flags de seguridad para que agentes y automatizaciones usen `crypta` sin exponer secretos en claro:

| Comando | Flag | Efecto |
|---------|------|--------|
| `render` | `--out <PATH>` | Escribe plantilla renderizada a fichero (0600), stdout vacío |
| `lookup` | `--mask` | Muestra solo metadatos: `🔒 Secreto 'KEY' existe (N caracteres).` |
| `get` | `--mask` | Igual que `lookup --mask`, pero **no toca el portapapeles** |

## Motivación

Un agente con acceso a shell puede llamar a `crypta` directamente. Un servidor MCP no añade frontera real (el agente lo salta). La frontera es el **CLI**: si el CLI no ofrece modo seguro, el agente verá secretos en su contexto.

Estos flags imponen la frontera: **stdout nunca contiene valores**.

## `render --out <PATH>`

```sh
crypta render template.j2 --out /ruta/segura/config.conf
```

**Garantías:**
- Fichero creado con permisos `0600` (solo owner rw)
- **stdout siempre vacío** (ni en éxito ni en error)
- Logs van a stderr (`RUST_LOG=debug` no contamina stdout)
- Rechaza: symlinks, hardlinks a `secrets.yml`, FIFOs, directorios, ficheros no regulares
- Si falla el renderizado: **no crea el fichero** y no filtra valores en el error

**Errores típicos:**
```
❌ Error: No se permite escribir sobre un enlace simbólico: /ruta/link.conf
❌ Error: No se puede sobrescribir el archivo de secretos: /home/user/.secrets/secrets.yml
❌ Error: No se puede escribir en el destino: no es un fichero regular: /dev/stdout
```

## `lookup --mask` / `get --mask`

```sh
crypta lookup API_TOKEN --mask
crypta get API_TOKEN --mask
```

**Salida (éxito):**
```
🔒 Secreto 'API_TOKEN' existe (32 caracteres).
```

**Garantías:**
- **Nunca** imprime el valor (stdout/stderr/logs)
- Longitud en **caracteres** (no bytes): `contraseña` = 10 chars, 11 bytes
- `get --mask` **no abre portapapeles** → funciona en headless/CI
- Clave inexistente → error en español, exit != 0
- Valor no string (YAML number, bool) → error específico "no es una cadena de texto"
- `--log-access` registra `action | key` en `access.log` **sin el valor**

## Flujo Seguro para Agentes

```sh
# 1. Descubrir claves
crypta list

# 2. Materializar plantilla sin ver el resultado
crypta render docker-compose.j2 --out /workspace/docker-compose.yml

# 3. Verificar que las claves necesarias existen
crypta lookup DB_PASSWORD --mask
crypta lookup API_KEY --mask

# 4. (Opcional) Confirmar antes de sincronizar
crypta sync "deploy: actualizar secrets"
```

**Regla dura:** `crypta lookup` / `crypta get` **sin `--mask` está PROHIBIDO** en contexto de agente.

## Tests de Seguridad

19 tests de integración en `tests/cli_safety_flags_tests.rs` verifican:
- stdout vacío en `render --out` (éxito y error)
- Cero filtración de valores en stderr/errores
- Permisos 0600
- Rechazo symlinks/hardlinks/FIFOs/secrets.yml
- `lookup/get --mask` solo metadatos
- `get --mask` headless (sin DISPLAY)
- Conteo en caracteres (Unicode)
- Distinción valor no-string vs clave ausente
- Audit log sin valores

## Ejemplos Prácticos

### Renderizar config de base de datos
```sh
# template/db.j2
database_url: "{{ DB_USER }}:{{ DB_PASSWORD }}@{{ DB_HOST }}:{{ DB_PORT }}/{{ DB_NAME }}"
```

```sh
crypta render template/db.j2 --out /app/config/database.yml
# /app/config/database.yml creado (0600), stdout vacío
```

### Verificar secrets antes de deploy
```sh
for k in DB_PASSWORD API_KEY JWT_SECRET; do
  crypta lookup "$k" --mask || exit 1
done
# Solo metadata en stdout, deploy seguro
```

### CI headless con `get --mask`
```yaml
# .github/workflows/deploy.yml
- name: Verify secrets exist
  run: |
    crypta get PROD_DB_PASSWORD --mask
    crypta get PROD_API_KEY --mask
```

## Referencia Rápida

| Flag | Alias | Descripción |
|------|-------|-------------|
| `--out <PATH>` | — | `render`: escribe a fichero en lugar de stdout |
| `--mask` | — | `lookup`/`get`: solo metadatos, sin valor |
| `--log-access` | — | `lookup`/`get`: registra acceso en `access.log` |

## Variables de Entorno

| Variable | Uso |
|----------|-----|
| `SECRET_ID` | Sustituye argumento `KEY` en `lookup`/`get`/`set`/`delete` |
| `SOPS_AGE_KEY_FILE` | **Requerido en runtime**: ruta a clave privada Age para sops |
| `RUST_LOG` | Nivel de log: `error` (default), `info`, `debug`, `off` |
| `HOME` | Requerido para localizar `~/.secrets/` |

## Requisitos Previos

- `sops` en `$PATH`
- `age` / `age-keygen` en `$PATH` (para `crypta init`)
- `SOPS_AGE_KEY_FILE` exportado
- `$HOME` definido
