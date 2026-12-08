use crate::git;
use anyhow::{Context, Result};
use arboard::Clipboard;
use rand::prelude::*;
use serde_yaml::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;
use tracing::{debug, info};
use wildmatch::WildMatch;

pub fn add(secrets_dir: &str, secrets_file: &str, key: &str, value: &str) -> Result<()> {
    info!("Añadiendo secreto '{}'", key);
    debug!("Directorio: {}, Archivo: {}", secrets_dir, secrets_file);

    verify_sops_installed()?;

    // Crear directorio si no existe
    fs::create_dir_all(secrets_dir).context("No se pudo crear el directorio de secretos")?;

    let decrypted_content = if !Path::new(secrets_file).exists() {
        // Si no existe, crear estructura YAML vacía
        info!("Creando nuevo archivo de secretos");
        String::new()
    } else {
        // Desencriptar archivo existente
        info!("Actualizando secreto existente '{}'", key);
        debug!("Desencriptando con sops...");

        let output = Command::new("sops")
            .arg("-d")
            .arg(secrets_file)
            .output()
            .context("No se pudo ejecutar sops")?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Error al desencriptar: {}", error);
        }

        String::from_utf8(output.stdout).context("El contenido desencriptado no es UTF-8 válido")?
    };

    // Parsear YAML y actualizar
    let mut data: Value = if decrypted_content.is_empty() {
        Value::Mapping(serde_yaml::Mapping::new())
    } else {
        serde_yaml::from_str(&decrypted_content).context("No se pudo parsear el contenido YAML")?
    };

    if let Value::Mapping(ref mut map) = data {
        map.insert(
            Value::String(key.to_string()),
            Value::String(value.to_string()),
        );
    }

    let updated_yaml = serde_yaml::to_string(&data).context("No se pudo serializar el YAML")?;
    debug!("YAML actualizado");

    // Encriptar con sops
    let encrypted_content = encrypt_with_sops(&updated_yaml, secrets_file)?;

    fs::write(secrets_file, encrypted_content)
        .context("No se pudo escribir el archivo de secretos")?;
    debug!("Archivo encriptado y guardado");

    println!("✅ Secreto '{}' añadido.", key);
    Ok(())
}

/// Desencripta el archivo de secretos y devuelve el valor de `key`.
///
/// Punto único de lectura: `get`, `show` y `mask` comparten aquí la
/// verificación de sops, el desencriptado y la búsqueda de la clave.
fn read_secret_value(secrets_file: &str, key: &str) -> Result<String> {
    if !Path::new(secrets_file).exists() {
        anyhow::bail!(
            "El archivo de secretos no existe: {}\n\nPrimero añade un secreto con: crypta add CLAVE valor",
            secrets_file
        );
    }

    verify_sops_installed()?;

    debug!("Desencriptando con sops...");
    let output = Command::new("sops")
        .arg("-d")
        .arg(secrets_file)
        .output()
        .context("No se pudo ejecutar sops")?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Error al desencriptar: {}", error);
    }

    let decrypted_content = String::from_utf8(output.stdout)
        .context("El contenido desencriptado no es UTF-8 válido")?;

    let yaml: Value =
        serde_yaml::from_str(&decrypted_content).context("No se pudo parsear el contenido YAML")?;

    let value = yaml
        .get(key)
        .with_context(|| format!("La clave '{}' no existe", key))?;
    value
        .as_str()
        .map(str::to_string)
        .with_context(|| format!("El valor de la clave '{}' no es una cadena de texto", key))
}

pub fn get(secrets_file: &str, key: &str, log_access: bool) -> Result<()> {
    info!("Obteniendo secreto '{}'", key);
    debug!("Archivo: {}", secrets_file);

    let val = read_secret_value(secrets_file, key)?;

    if log_access {
        write_access_log(secrets_file, "get", key)?;
    }

    // Copiar al portapapeles
    debug!("Copiando al portapapeles");
    let mut clipboard = Clipboard::new().context("No se pudo acceder al portapapeles")?;
    clipboard
        .set_text(val)
        .context("No se pudo copiar al portapapeles")?;
    info!("Secreto copiado al portapapeles exitosamente");

    println!("📋 Secreto '{}' copiado al portapapeles.", key);
    Ok(())
}

pub fn show(secrets_file: &str, key: &str, log_access: bool) -> Result<()> {
    info!("Mostrando secreto '{}'", key);
    debug!("Archivo: {}", secrets_file);

    let val = read_secret_value(secrets_file, key)?;

    if log_access {
        write_access_log(secrets_file, "lookup", key)?;
    }

    // Imprimir el valor por stdout, SIN newline final. El driver `shell` de
    // Podman captura el stdout de `crypta lookup` tal cual como valor del
    // secreto; un `\n` final lo corrompería (p. ej. rompe una HTTP Basic Auth
    // que compare la password exacta).
    write_value(&mut io::stdout(), &val)
}

/// Metadatos de un secreto que no exponen su valor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretMetadata {
    /// Clave consultada.
    pub key: String,
    /// Longitud exacta del valor, en caracteres.
    pub length: usize,
}

/// Devuelve metadatos de un secreto sin exponer su valor.
///
/// Falla si el archivo no existe, si sops falla o si la clave no está.
pub fn mask_metadata(secrets_file: &str, key: &str) -> Result<SecretMetadata> {
    let value = read_secret_value(secrets_file, key)?;
    Ok(SecretMetadata {
        key: key.to_string(),
        length: value.chars().count(),
    })
}

/// Muestra por stdout la existencia y longitud de un secreto, sin su valor.
///
/// `action` es la acción registrada en el log de auditoría (`get` o `lookup`).
pub fn mask(secrets_file: &str, key: &str, log_access: bool, action: &str) -> Result<()> {
    let metadata = mask_metadata(secrets_file, key)?;

    if log_access {
        write_access_log(secrets_file, action, key)?;
    }

    let mut stdout = io::stdout();
    writeln!(
        stdout,
        "🔒 Secreto '{}' existe ({} caracteres).",
        metadata.key, metadata.length
    )
    .context("No se pudo escribir en stdout")?;
    stdout.flush().context("No se pudo vaciar stdout")?;
    Ok(())
}

/// Escribe `val` en `writer` sin añadir un `\n` final.
fn write_value<W: Write>(writer: &mut W, val: &str) -> Result<()> {
    writer
        .write_all(val.as_bytes())
        .context("No se pudo escribir el valor en stdout")?;
    writer.flush().context("No se pudo vaciar stdout")?;
    Ok(())
}

pub fn list(secrets_file: &str) -> Result<()> {
    info!("Listando secretos");
    debug!("Archivo: {}", secrets_file);

    if !Path::new(secrets_file).exists() {
        anyhow::bail!(
            "El archivo de secretos no existe: {}\n\nPrimero añade un secreto con: crypta add CLAVE valor",
            secrets_file
        );
    }

    verify_sops_installed()?;

    debug!("Desencriptando con sops...");
    let output = Command::new("sops")
        .arg("-d")
        .arg(secrets_file)
        .output()
        .context("No se pudo ejecutar sops")?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Error al desencriptar: {}", error);
    }

    let decrypted_content = String::from_utf8(output.stdout)
        .context("El contenido desencriptado no es UTF-8 válido")?;

    let yaml: Value =
        serde_yaml::from_str(&decrypted_content).context("No se pudo parsear el contenido YAML")?;

    println!("🔑 Claves en {}:", secrets_file);

    if let Value::Mapping(map) = yaml {
        for key in map.keys() {
            if let Some(key_str) = key.as_str() {
                println!("{}", key_str);
            }
        }
    }

    Ok(())
}

/// Busca claves que coincidan con un patrón.
///
/// - `pattern`: subcadena (case-insensitive) o glob si `is_glob=true`
/// - Devuelve vector de claves ordenadas alfabéticamente
pub fn search_keys(secrets_file: &str, pattern: &str, is_glob: bool) -> Result<Vec<String>> {
    if !Path::new(secrets_file).exists() {
        anyhow::bail!(
            "El archivo de secretos no existe: {}\n\nPrimero añade un secreto con: crypta add CLAVE valor",
            secrets_file
        );
    }

    verify_sops_installed()?;

    debug!("Desencriptando con sops para búsqueda...");
    let output = Command::new("sops")
        .arg("-d")
        .arg(secrets_file)
        .output()
        .context("No se pudo ejecutar sops")?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Error al desencriptar: {}", error);
    }

    let decrypted_content = String::from_utf8(output.stdout)
        .context("El contenido desencriptado no es UTF-8 válido")?;

    let yaml: Value =
        serde_yaml::from_str(&decrypted_content).context("No se pudo parsear el contenido YAML")?;

    let mut keys = Vec::new();
    if let Value::Mapping(map) = yaml {
        for key in map.keys() {
            if let Some(key_str) = key.as_str() {
                let matches = if is_glob {
                    // fnmatch con FNM_CASEFOLD para case-insensitive
                    WildMatch::new(pattern).is_match(key_str)
                } else {
                    // Substring case-insensitive
                    key_str.to_lowercase().contains(&pattern.to_lowercase())
                };
                if matches || pattern.is_empty() {
                    keys.push(key_str.to_string());
                }
            }
        }
    }

    keys.sort();
    Ok(keys)
}

/// Verifica si una clave existe en el store.
///
/// No valida el tipo de valor: la clave existe aunque el valor no sea string.
pub fn key_exists(secrets_file: &str, key: &str) -> Result<bool> {
    if !Path::new(secrets_file).exists() {
        anyhow::bail!(
            "El archivo de secretos no existe: {}\n\nPrimero añade un secreto con: crypta add CLAVE valor",
            secrets_file
        );
    }

    verify_sops_installed()?;

    debug!("Desencriptando con sops para verificación de existencia...");
    let output = Command::new("sops")
        .arg("-d")
        .arg(secrets_file)
        .output()
        .context("No se pudo ejecutar sops")?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Error al desencriptar: {}", error);
    }

    let decrypted_content = String::from_utf8(output.stdout)
        .context("El contenido desencriptado no es UTF-8 válido")?;

    let yaml: Value =
        serde_yaml::from_str(&decrypted_content).context("No se pudo parsear el contenido YAML")?;

    if let Value::Mapping(map) = yaml {
        Ok(map.contains_key(Value::String(key.to_string())))
    } else {
        Ok(false)
    }
}

pub fn remove(secrets_file: &str, key: &str) -> Result<()> {
    info!("Eliminando secreto '{}'", key);
    debug!("Archivo: {}", secrets_file);

    if !Path::new(secrets_file).exists() {
        anyhow::bail!("El archivo de secretos no existe: {}", secrets_file);
    }

    verify_sops_installed()?;

    debug!("Desencriptando con sops...");
    let output = Command::new("sops")
        .arg("-d")
        .arg(secrets_file)
        .output()
        .context("No se pudo ejecutar sops")?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Error al desencriptar: {}", error);
    }

    let decrypted_content = String::from_utf8(output.stdout)
        .context("El contenido desencriptado no es UTF-8 válido")?;

    let mut yaml: Value =
        serde_yaml::from_str(&decrypted_content).context("No se pudo parsear el contenido YAML")?;

    if let Value::Mapping(ref mut map) = yaml {
        map.remove(Value::String(key.to_string()));
    }

    let updated_yaml = serde_yaml::to_string(&yaml).context("No se pudo serializar el YAML")?;
    debug!("YAML actualizado");

    // Encriptar con sops
    let encrypted_content = encrypt_with_sops(&updated_yaml, secrets_file)?;

    fs::write(secrets_file, encrypted_content)
        .context("No se pudo escribir el archivo de secretos")?;
    debug!("Archivo reencriptado y guardado");

    println!("🗑️ Secreto '{}' eliminado.", key);
    Ok(())
}

fn verify_sops_installed() -> Result<()> {
    debug!("Verificando que sops esté instalado...");

    let output = Command::new("which").arg("sops").output();

    match output {
        Ok(out) if out.status.success() => {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            debug!("sops encontrado en: {}", path);
            Ok(())
        }
        _ => {
            anyhow::bail!(
                "El comando 'sops' no está instalado.\n\n\
                Instala SOPS:\n\
                - Arch Linux: sudo pacman -S sops\n\
                - Ubuntu/Debian: sudo apt install sops\n\
                - macOS: brew install sops\n\
                - O descarga desde: https://github.com/getsops/sops/releases"
            )
        }
    }
}

fn encrypt_with_sops(yaml_content: &str, secrets_file: &str) -> Result<Vec<u8>> {
    debug!("Encriptando con sops...");

    // Obtener el directorio del archivo de secretos para .sops.yaml
    let secrets_path = Path::new(secrets_file);
    let work_dir = secrets_path
        .parent()
        .context("No se pudo obtener el directorio del archivo de secretos")?;

    // Pasar el contenido por stdin a sops -e para evitar escribir secretos
    // en texto plano al disco. sops lee de stdin cuando no se le pasa archivo.
    // Usamos --input-type y --output-type para asegurar formato correcto.
    // --filename-override es necesario en sops 3.13+ para que path_regex en
    // .sops.yaml matchee correctamente (sin esto, el filename virtual es
    // /dev/stdin y no matchea .*\.yml$).
    let filename = secrets_path
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("secrets.yml");
    let mut child = Command::new("sops")
        .args([
            "-e",
            "--input-type",
            "yaml",
            "--output-type",
            "yaml",
            "--filename-override",
            filename,
            "/dev/stdin",
        ])
        .current_dir(work_dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .context("No se pudo ejecutar sops")?;

    // Escribir contenido al stdin de sops
    use std::io::Write;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(yaml_content.as_bytes())
            .context("No se pudo escribir al stdin de sops")?;
    }
    drop(child.stdin.take());

    let output = child
        .wait_with_output()
        .context("No se pudo esperar por sops")?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Error al encriptar: {}", error);
    }

    Ok(output.stdout)
}

/// Extrae la clave pública de un archivo de clave privada Age
fn extract_public_key_from_file(key_file_path: &str) -> Result<String> {
    debug!("Extrayendo clave pública del archivo: {}", key_file_path);

    // Leer el archivo de clave privada
    let key_content =
        fs::read_to_string(key_file_path).context("No se pudo leer el archivo de clave privada")?;

    // Buscar el comentario que contiene la clave pública
    for line in key_content.lines() {
        if line.starts_with("# public key: ") {
            let public_key = line.replace("# public key: ", "").trim().to_string();
            debug!("Clave pública extraída: {}", public_key);
            return Ok(public_key);
        }
    }

    anyhow::bail!("No se pudo encontrar la clave pública en el archivo")
}

/// Extrae la clave pública de la salida de age-keygen
fn extract_public_key_from_output(output: &str) -> Result<String> {
    debug!("Extrayendo clave pública de la salida de age-keygen");

    // Buscar la línea que contiene "Public key:"
    for line in output.lines() {
        if line.contains("Public key:") || line.starts_with("# public key: ") {
            let public_key = if line.contains("Public key:") {
                line.split("Public key:")
                    .nth(1)
                    .unwrap_or("")
                    .trim()
                    .to_string()
            } else {
                line.replace("# public key: ", "").trim().to_string()
            };

            debug!("Clave pública extraída: {}", public_key);
            return Ok(public_key);
        }
    }

    anyhow::bail!("No se pudo extraer la clave pública de la salida de age-keygen")
}

pub fn init(secrets_dir: &str, secrets_file: &str, remote_url: Option<&str>) -> Result<()> {
    info!("Inicializando directorio de secretos");
    debug!("Directorio: {}, Archivo: {}", secrets_dir, secrets_file);

    verify_sops_installed()?;

    // Crear directorio si no existe
    if !Path::new(secrets_dir).exists() {
        info!("Creando directorio de secretos: {}", secrets_dir);
        fs::create_dir_all(secrets_dir).context("No se pudo crear el directorio de secretos")?;
        println!("📁 Directorio creado: {}", secrets_dir);
    } else {
        info!("El directorio ya existe: {}", secrets_dir);
        println!("📁 Directorio ya existe: {}", secrets_dir);
    }

    // Verificar si el archivo ya existe
    if Path::new(secrets_file).exists() {
        println!("⚠️  El archivo de secretos ya existe: {}", secrets_file);
        println!("💡 Usa 'crypta set --key CLAVE --value VALOR' para añadir secretos");
        return Ok(());
    }

    // Configurar el directorio para las claves Age
    let age_key_dir = format!("{}/sops/age", secrets_dir);
    let age_key_path = format!("{}/key.txt", age_key_dir);

    // Crear directorio para claves Age si no existe
    fs::create_dir_all(&age_key_dir).context("No se pudo crear el directorio para claves Age")?;

    let public_key = if Path::new(&age_key_path).exists() {
        info!("Clave Age ya existe, extrayendo clave pública");
        println!("🔑 Clave Age encontrada: {}", age_key_path);

        // Leer la clave privada existente y extraer la pública
        extract_public_key_from_file(&age_key_path)?
    } else {
        info!("Generando nueva clave Age");
        println!("🔑 Generando nueva clave Age: {}", age_key_path);

        // Generar nueva clave Age
        let output = Command::new("age-keygen")
            .arg("-o")
            .arg(&age_key_path)
            .output()
            .context("No se pudo ejecutar age-keygen. ¿Está instalado age?")?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Error al generar la clave Age: {}", error);
        }

        // La clave pública está en stderr de age-keygen
        let stderr_output = String::from_utf8_lossy(&output.stderr);
        extract_public_key_from_output(&stderr_output)?
    };

    // Crear archivo de configuración .sops.yaml
    let sops_config_path = format!("{}/.sops.yaml", secrets_dir);
    if !Path::new(&sops_config_path).exists() {
        info!("Creando archivo de configuración SOPS con clave pública");
        let sops_config = format!(
            r#"# Configuración de SOPS para crypta
# Generado automáticamente
# 
# Clave Age utilizada: {}
# Variables de entorno recomendadas:
#   export SOPS_AGE_KEY_FILE={}
# 
creation_rules:
  - path_regex: \.yml$
    age: {}
"#,
            age_key_path, age_key_path, public_key
        );

        fs::write(&sops_config_path, sops_config)
            .context("No se pudo crear el archivo .sops.yaml")?;

        println!("📄 Archivo de configuración creado: {}", sops_config_path);
    }

    // Configurar variable de entorno SOPS_AGE_KEY_FILE si no está definida
    if std::env::var("SOPS_AGE_KEY_FILE").is_err() {
        println!("⚠️  Variable de entorno no configurada");
        println!("💡 Para usar crypta, añade esto a tu archivo de configuración del shell:");
        println!("   export SOPS_AGE_KEY_FILE={}", age_key_path);
        println!("   ");
        println!(
            "   Bash/Zsh: echo 'export SOPS_AGE_KEY_FILE={}' >> ~/.bashrc",
            age_key_path
        );
        println!(
            "   Fish: echo 'set -gx SOPS_AGE_KEY_FILE {}' >> ~/.config/fish/config.fish",
            age_key_path
        );
    }

    // Configuración de repositorio git remoto
    if let Some(url) = remote_url {
        // Modo no interactivo: --remote flag
        info!("Configurando repositorio remoto: {}", url);
        println!("🔗 Configurando repositorio remoto...");
        git::init_repo_with_remote(secrets_dir, url)?;
    } else {
        // Modo interactivo: preguntar al usuario
        print!("¿Quieres configurar un repositorio remoto para sincronizar? (s/N): ");
        std::io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim().to_lowercase();

        if input == "s" || input == "si" || input == "y" || input == "yes" {
            print!("URL del repositorio: ");
            std::io::stdout().flush()?;
            let mut url = String::new();
            io::stdin().read_line(&mut url)?;
            let url = url.trim().to_string();

            if !url.is_empty() {
                git::init_repo_with_remote(secrets_dir, &url)?;
            }
        }
    }

    println!("✅ Inicialización completada exitosamente");
    println!("🔐 Clave Age: {}", age_key_path);
    println!("📄 Configuración SOPS: {}", sops_config_path);
    println!("💡 Ahora puedes añadir secretos con: crypta set --key CLAVE --value VALOR");

    Ok(())
}

/// Genera y escribe una contraseña aleatoria por stdout
/// Devuelve una contraseña aleatoria como `String`.
pub fn password_string(length: usize, special: bool) -> Result<String> {
    if length == 0 {
        anyhow::bail!("La longitud debe ser mayor que 0");
    }

    let mut rng = rand::rng();
    let mut chars: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
        .chars()
        .collect();

    if special {
        chars.extend("!@#$%^&*()-_=+[]{};:,.<>?/|\\".chars());
    }

    let mut password = String::with_capacity(length);
    for _ in 0..length {
        let idx = rng.random_range(0..chars.len());
        password.push(chars[idx]);
    }

    Ok(password)
}

/// Genera y escribe una contraseña aleatoria por stdout
pub fn generate_password(length: usize, special: bool) -> Result<()> {
    let password = password_string(length, special)?;
    println!("{}", password);
    Ok(())
}

/// Importa secretos desde un archivo o stdin en formato .env, JSON o YAML
pub fn import_secrets(
    secrets_dir: &str,
    secrets_file: &str,
    format: &str,
    input: &str,
    prefix: &str,
    dry_run: bool,
) -> Result<()> {
    info!("Importando secretos en formato {}", format);

    let pairs: BTreeMap<String, String> = match format {
        "env" => {
            let mut map = BTreeMap::new();
            for line in input.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some(eq_pos) = line.find('=') {
                    let key = line[..eq_pos].trim().to_string();
                    let value = line[eq_pos + 1..].trim().to_string();
                    if !key.is_empty() {
                        map.insert(key, value);
                    }
                }
            }
            map
        }
        "json" => {
            let parsed: BTreeMap<String, String> = serde_json::from_str(input).context(
                "No se pudo parsear el JSON. Debe ser un objeto plano con valores string",
            )?;
            parsed
        }
        "yaml" => {
            let parsed: BTreeMap<String, String> = serde_yaml::from_str(input).context(
                "No se pudo parsear el YAML. Debe ser un mapping plano con valores string",
            )?;
            parsed
        }
        _ => anyhow::bail!("Formato no soportado: '{}'. Usa: env, json o yaml", format),
    };

    if pairs.is_empty() {
        anyhow::bail!("No se encontraron secretos en la entrada");
    }

    println!("📦 Importando {} secreto(s)...", pairs.len());

    if dry_run {
        println!("🔍 Simulación (dry-run) — no se escribirá nada:");
        for (key, value) in &pairs {
            let full_key = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{}{}", prefix, key)
            };
            println!("   {} = {}", full_key, value);
        }
        return Ok(());
    }

    for (key, value) in &pairs {
        let full_key = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{}{}", prefix, key)
        };
        add(secrets_dir, secrets_file, &full_key, value)?;
    }

    println!(
        "✅ Importación completada: {} secreto(s) importado(s)",
        pairs.len()
    );
    Ok(())
}

/// Exporta todos los secretos en el formato especificado
pub fn export_secrets(secrets_file: &str, format: &str) -> Result<String> {
    info!("Exportando secretos en formato {}", format);

    if !Path::new(secrets_file).exists() {
        anyhow::bail!("El archivo de secretos no existe: {}", secrets_file);
    }

    verify_sops_installed()?;

    let output = Command::new("sops")
        .arg("-d")
        .arg(secrets_file)
        .output()
        .context("No se pudo ejecutar sops")?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Error al desencriptar: {}", error);
    }

    let decrypted_content = String::from_utf8(output.stdout)
        .context("El contenido desencriptado no es UTF-8 válido")?;

    let yaml: Value =
        serde_yaml::from_str(&decrypted_content).context("No se pudo parsear el contenido YAML")?;

    let mut pairs = BTreeMap::new();
    if let Value::Mapping(map) = yaml {
        for (k, v) in &map {
            if let (Some(key_str), Some(val_str)) = (k.as_str(), v.as_str()) {
                pairs.insert(key_str.to_string(), val_str.to_string());
            }
        }
    }

    let result = match format {
        "env" => {
            let mut out = String::new();
            for (key, value) in &pairs {
                out.push_str(&format!("{}={}\n", key, value));
            }
            out
        }
        "json" => serde_json::to_string_pretty(&pairs).context("No se pudo serializar a JSON")?,
        "yaml" => serde_yaml::to_string(&pairs).context("No se pudo serializar a YAML")?,
        _ => anyhow::bail!("Formato no soportado: '{}'. Usa: env, json o yaml", format),
    };

    Ok(result)
}

/// Escribe una entrada en el log de auditoría
pub fn write_access_log(secrets_file: &str, action: &str, key: &str) -> Result<()> {
    let secrets_path = Path::new(secrets_file);
    let log_path = secrets_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("access.log");

    let user = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "unknown".to_string());

    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let entry = format!("[{}] {} | {} | {}\n", timestamp, user, action, key);

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .context(format!(
            "No se pudo abrir el log de auditoría: {}",
            log_path.display()
        ))?;

    file.write_all(entry.as_bytes())
        .context("No se pudo escribir al log de auditoría")?;

    debug!("Entrada de auditoría escrita: {}", entry.trim());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regresión: `crypta lookup` DEBE emitir el valor exacto por stdout,
    /// sin newline final. El driver `shell` de Podman captura el stdout tal
    /// cual como valor del secreto, así que un `\n` sobrante lo corrompe.
    #[test]
    fn write_value_has_no_trailing_newline() {
        let mut buf: Vec<u8> = Vec::new();
        write_value(&mut buf, "AuthPass123").unwrap();
        assert_eq!(buf, b"AuthPass123");
    }

    #[test]
    fn write_value_preserves_inner_and_leading_whitespace() {
        let mut buf: Vec<u8> = Vec::new();
        write_value(&mut buf, "  a b\tc ").unwrap();
        assert_eq!(buf, b"  a b\tc ");
    }
}
