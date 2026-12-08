# CLI: `search` y `exists`

Comandos de solo lectura para descubrir/verificar claves **sin exponer valores**.

## `crypta search <PATTERN> [--glob]`

Lista claves que coinciden con el patrón.

- Por defecto: búsqueda por subcadena **case-insensitive**.
- `--glob` / `-g`: patrón glob (`*`, `?`, `[abc]`).
- Patrón vacío `""`: lista todas las claves.
- Sin coincidencias: exit 0, stdout vacío.
- `--log-access`: registra `search | <pattern>` en `access.log`.

```sh
crypta search DB
crypta search db            # case-insensitive
crypta search --glob "DB_*"
crypta search --glob "*_PASSWORD"
crypta search --log-access API
```

Salida (una clave por línea, orden alfabético):
```text
DB_HOST
DB_PASSWORD
```

## `crypta exists <KEY>`

Comprueba si una clave existe. **Sin salida** (stdout/stderr vacíos).

- Exit `0`: la clave existe.
- Exit `1`: la clave no existe.
- Exit `2`: error (archivo inexistente, sops, etc.).
- Acepta `SECRET_ID` como alternativa al argumento.
- `--log-access`: registra `exists | <key>` en `access.log` (sin valor).

```sh
crypta exists API_KEY && echo "existe"
crypta exists MISSING_KEY || echo "no existe"

SECRET_ID=API_KEY crypta exists
```

## Seguridad

- Ninguno de los comandos imprime valores.
- `exists` no valida el tipo del valor: si la clave está presente, devuelve 0 (aunque el valor no sea string).
- Ambos son seguros para uso en agentes/CI.
