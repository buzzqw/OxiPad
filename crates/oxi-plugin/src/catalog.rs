//! Catalogo dei plugin (punto 11 di oxi-note): un `index.json` firmato
//! Ed25519 con la stessa chiave dei plugin, pubblicato per esempio in un
//! repository GitHub dedicato. Ogni voce indica i tre file del bundle
//! (`plugin.toml`, `plugin.wasm`, `plugin.sig`) con dimensione e SHA-256.
//!
//! Installazione: scarica i file in una cartella temporanea accanto alla
//! destinazione, controlla dimensione e SHA-256, verifica la firma del
//! bundle e che id e versione del manifest coincidano con il catalogo,
//! poi sostituisce la cartella del plugin con un `rename`. Un errore in
//! qualunque passo lascia il plugin installato com'era.
//!
//! ```json
//! {
//!   "schema": 1,
//!   "plugins": [{
//!     "id": "hello", "name": "Hello", "version": "1.0.0",
//!     "description": "…", "author": "…",
//!     "files": {
//!       "manifest":  {"path": "hello/plugin.toml", "size": 312, "sha256": "…"},
//!       "wasm":      {"path": "hello/plugin.wasm", "size": 9001, "sha256": "…"},
//!       "signature": {"path": "hello/plugin.sig",  "size": 128, "sha256": "…"}
//!     }
//!   }]
//! }
//! ```
//!
//! I percorsi sono relativi all'URL dell'indice; la firma dell'indice è
//! in `index.json.sig` (esadecimale o base64).

use std::collections::HashSet;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ring::digest;
use ring::signature::{self, UnparsedPublicKey};
use serde::{Deserialize, Serialize};

use crate::PluginError;
use crate::signature::{PluginBundle, Verifier, decode_signature};

const DOMAIN: &[u8] = b"oxipad-catalog-v1\0";
pub const SCHEMA: u32 = 1;
/// Limite per file scaricato (un plugin WASM sta ben sotto).
const MAX_DOWNLOAD: u64 = 64 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRef {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Files {
    pub manifest: FileRef,
    pub wasm: FileRef,
    pub signature: FileRef,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub homepage: String,
    pub files: Files,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    pub schema: u32,
    pub plugins: Vec<Entry>,
}

/// Messaggio firmato per l'indice (dominio separato da quello dei plugin:
/// una firma di plugin non vale come firma di catalogo).
pub fn signed_message(index: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(DOMAIN.len() + index.len());
    message.extend_from_slice(DOMAIN);
    message.extend_from_slice(index);
    message
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    digest::digest(&digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Id usabile come nome di cartella: niente separatori né `..`.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id != "."
        && id != ".."
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && !id.starts_with('.')
}

/// Scarica `url` (`http(s)://` o `file://`), al massimo [`MAX_DOWNLOAD`].
pub fn fetch(url: &str) -> Result<Vec<u8>, PluginError> {
    if let Some(path) = url.strip_prefix("file://") {
        let meta = fs::metadata(path)?;
        if meta.len() > MAX_DOWNLOAD {
            return Err(PluginError::Catalog(format!("{url}: file troppo grande")));
        }
        return Ok(fs::read(path)?);
    }
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(PluginError::Catalog(format!(
            "{url}: ammessi solo https://, http:// e file://"
        )));
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(TIMEOUT)
        .user_agent(concat!("OxiPad/", env!("CARGO_PKG_VERSION")))
        .build();
    let response = agent
        .get(url)
        .call()
        .map_err(|error| PluginError::Catalog(format!("{url}: {error}")))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_DOWNLOAD + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| PluginError::Catalog(format!("{url}: {error}")))?;
    if bytes.len() as u64 > MAX_DOWNLOAD {
        return Err(PluginError::Catalog(format!("{url}: file troppo grande")));
    }
    Ok(bytes)
}

/// URL di un file del catalogo: relativo alla cartella dell'indice.
fn resolve(index_url: &str, path: &str) -> Result<String, PluginError> {
    if path.contains("..") || path.starts_with('/') || path.contains("://") {
        return Err(PluginError::Catalog(format!(
            "percorso non ammesso: {path}"
        )));
    }
    let base = index_url
        .rsplit_once('/')
        .map_or(index_url, |(base, _)| base);
    Ok(format!("{base}/{path}"))
}

/// Verifica e interpreta un indice già scaricato.
pub fn parse_verified(
    index: &[u8],
    signature_text: &str,
    verifier: &Verifier,
) -> Result<Catalog, PluginError> {
    let signature_bytes = decode_signature(signature_text)?;
    UnparsedPublicKey::new(&signature::ED25519, verifier.public_key())
        .verify(&signed_message(index), &signature_bytes)
        .map_err(|_| PluginError::Signature("firma del catalogo non valida".into()))?;
    let catalog: Catalog = serde_json::from_slice(index)
        .map_err(|error| PluginError::Catalog(format!("indice non valido: {error}")))?;
    if catalog.schema != SCHEMA {
        return Err(PluginError::Catalog(format!(
            "schema {} non supportato (atteso {SCHEMA})",
            catalog.schema
        )));
    }
    let mut seen = HashSet::new();
    for entry in catalog.plugins.iter() {
        if !valid_id(&entry.id) {
            return Err(PluginError::Catalog(format!(
                "id non valido: {:?}",
                entry.id
            )));
        }
        if !seen.insert(entry.id.as_str()) {
            return Err(PluginError::Catalog(format!(
                "id duplicato nel catalogo: {:?}",
                entry.id
            )));
        }
    }
    Ok(catalog)
}

/// Scarica `index.json` e `index.json.sig` e li verifica.
pub fn load(index_url: &str, verifier: &Verifier) -> Result<Catalog, PluginError> {
    let index = fetch(index_url)?;
    let signature = fetch(&format!("{index_url}.sig"))?;
    let signature = String::from_utf8(signature)
        .map_err(|_| PluginError::Signature("firma del catalogo non testuale".into()))?;
    parse_verified(&index, &signature, verifier)
}

/// Versione installata di un plugin, dal suo manifest.
pub fn installed_version(plugins_dir: &Path, id: &str) -> Option<String> {
    if !valid_id(id) {
        return None;
    }
    let text = fs::read_to_string(plugins_dir.join(id).join("plugin.toml")).ok()?;
    crate::manifest::Manifest::parse(&text)
        .ok()
        .map(|manifest| manifest.version)
}

fn download_checked(index_url: &str, file: &FileRef) -> Result<Vec<u8>, PluginError> {
    let bytes = fetch(&resolve(index_url, &file.path)?)?;
    if bytes.len() as u64 != file.size {
        return Err(PluginError::Catalog(format!(
            "{}: {} byte invece di {}",
            file.path,
            bytes.len(),
            file.size
        )));
    }
    if !sha256_hex(&bytes).eq_ignore_ascii_case(file.sha256.trim()) {
        return Err(PluginError::Catalog(format!(
            "{}: SHA-256 diverso",
            file.path
        )));
    }
    Ok(bytes)
}

/// Directory di staging/unica accanto ai plugin, 0700 e nome non
/// prevedibile: due installazioni concorrenti non si rubano la cartella e
/// un eventuale link simbolico non viene seguito.
fn unique_dir(parent: &Path, prefix: &str) -> std::io::Result<PathBuf> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    for _ in 0..64 {
        let serial = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(".{prefix}-{}-{stamp}-{serial}", std::process::id()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "nessun nome temporaneo libero per il plugin",
    ))
}

/// Installa o aggiorna `entry` in `plugins_dir/<id>/`.
pub fn install(
    index_url: &str,
    entry: &Entry,
    plugins_dir: &Path,
    verifier: &Verifier,
) -> Result<PathBuf, PluginError> {
    if !valid_id(&entry.id) {
        return Err(PluginError::Catalog(format!(
            "id non valido: {:?}",
            entry.id
        )));
    }
    fs::create_dir_all(plugins_dir)?;
    let target = plugins_dir.join(&entry.id);
    let staging = unique_dir(plugins_dir, &format!("installing-{}", entry.id))?;
    let result = (|| {
        let manifest = download_checked(index_url, &entry.files.manifest)?;
        let wasm = download_checked(index_url, &entry.files.wasm)?;
        let signature = download_checked(index_url, &entry.files.signature)?;
        fs::write(staging.join("plugin.toml"), manifest)?;
        fs::write(staging.join("plugin.wasm"), wasm)?;
        fs::write(staging.join("plugin.sig"), signature)?;
        let bundle = PluginBundle::load(&staging, verifier)?;
        if bundle.manifest.id != entry.id || bundle.manifest.version != entry.version {
            return Err(PluginError::Catalog(format!(
                "il bundle è {} {}, il catalogo dice {} {}",
                bundle.manifest.id, bundle.manifest.version, entry.id, entry.version
            )));
        }
        // Sostituzione: la vecchia versione si sposta in una cartella
        // privata, la nuova entra con un rename, la vecchia si cancella
        // solo alla fine.
        let had_old = target.exists();
        let old = if had_old {
            Some(unique_dir(plugins_dir, &format!("old-{}", entry.id))?)
        } else {
            None
        };
        if let Some(old) = &old
            && let Err(error) = fs::rename(&target, old.join("bundle"))
        {
            let _ = fs::remove_dir_all(old);
            return Err(error.into());
        }
        if let Err(error) = fs::rename(&staging, &target) {
            if let Some(old) = &old {
                let _ = fs::rename(old.join("bundle"), &target);
                let _ = fs::remove_dir_all(old);
            }
            return Err(error.into());
        }
        oxi_build::temp::sync_parent_dir(plugins_dir);
        if let Some(old) = old {
            let _ = fs::remove_dir_all(old);
        }
        Ok(target.clone())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Disinstalla `plugins_dir/<id>/`.
pub fn uninstall(plugins_dir: &Path, id: &str) -> Result<(), PluginError> {
    if !valid_id(id) {
        return Err(PluginError::Catalog(format!("id non valido: {id:?}")));
    }
    fs::remove_dir_all(plugins_dir.join(id))?;
    Ok(())
}

/// Voce di catalogo per un bundle già firmato (per lo strumento di firma).
pub fn entry_for_bundle(dir: &Path, prefix: &str) -> Result<Entry, PluginError> {
    let manifest_bytes = fs::read(dir.join("plugin.toml"))?;
    let text = std::str::from_utf8(&manifest_bytes)
        .map_err(|error| PluginError::Manifest(error.to_string()))?;
    let manifest = crate::manifest::Manifest::parse(text)?;
    let file = |name: &str| -> Result<FileRef, PluginError> {
        let bytes = fs::read(dir.join(name))?;
        Ok(FileRef {
            path: format!("{}{name}", prefix),
            size: bytes.len() as u64,
            sha256: sha256_hex(&bytes),
        })
    };
    Ok(Entry {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone(),
        author: manifest.author.clone(),
        homepage: String::new(),
        files: Files {
            manifest: file("plugin.toml")?,
            wasm: file("plugin.wasm")?,
            signature: file("plugin.sig")?,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signature::signing;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oxipad-catalog-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ids_cannot_escape_the_plugins_folder() {
        for bad in ["", ".", "..", "../x", "a/b", ".hidden", "a b", "x\\y"] {
            assert!(!valid_id(bad), "{bad:?}");
        }
        assert!(valid_id("oxipad.hello-world_2"));
        assert!(resolve("https://h/x/index.json", "../etc/passwd").is_err());
        assert!(resolve("https://h/x/index.json", "/etc/passwd").is_err());
        assert!(resolve("https://h/x/index.json", "file:///etc/passwd").is_err());
        assert_eq!(
            resolve("https://h/x/index.json", "a/plugin.wasm").unwrap(),
            "https://h/x/a/plugin.wasm"
        );
    }

    #[test]
    fn index_signature_is_checked_with_its_own_domain() {
        let (public, keypair) = signing::keypair().unwrap();
        let verifier = Verifier::from_hex(&public).unwrap();
        let index = br#"{"schema":1,"plugins":[]}"#;
        let good = signing::encode_hex(keypair.sign(&signed_message(index)).as_ref());
        assert!(parse_verified(index, &good, &verifier).is_ok());
        // Indice alterato.
        assert!(parse_verified(br#"{"schema":1,"plugins":[] }"#, &good, &verifier).is_err());
        // Firma di plugin (altro dominio) sugli stessi byte: rifiutata.
        let plugin_sig = signing::encode_hex(
            keypair
                .sign(&crate::signature::signed_message(index, b""))
                .as_ref(),
        );
        assert!(parse_verified(index, &plugin_sig, &verifier).is_err());
        // Schema sconosciuto.
        let future = br#"{"schema":2,"plugins":[]}"#;
        let sig = signing::encode_hex(keypair.sign(&signed_message(future)).as_ref());
        assert!(parse_verified(future, &sig, &verifier).is_err());
    }

    /// Bundle firmato finto: il runtime non serve, solo la firma.
    fn signed_bundle(
        dir: &Path,
        id: &str,
        version: &str,
        keypair: &ring::signature::Ed25519KeyPair,
    ) {
        fs::create_dir_all(dir).unwrap();
        let manifest = format!(
            "schema = 1\nid = \"{id}\"\nname = \"Prova\"\nversion = \"{version}\"\napi = 1\n"
        );
        let wasm = b"\0asm\x01\0\0\0".to_vec();
        fs::write(dir.join("plugin.toml"), &manifest).unwrap();
        fs::write(dir.join("plugin.wasm"), &wasm).unwrap();
        let sig = keypair.sign(&crate::signature::signed_message(
            manifest.as_bytes(),
            &wasm,
        ));
        fs::write(dir.join("plugin.sig"), signing::encode_hex(sig.as_ref())).unwrap();
    }

    #[test]
    fn install_update_and_tamper_detection_from_a_file_catalog() {
        let (public, keypair) = signing::keypair().unwrap();
        let verifier = Verifier::from_hex(&public).unwrap();
        let root = temp("install");
        let repo = root.join("repo");
        let plugins = root.join("plugins");
        signed_bundle(&repo.join("prova"), "prova", "1.0.0", &keypair);
        let entry = match entry_for_bundle(&repo.join("prova"), "prova/") {
            Ok(entry) => entry,
            // Manifest con campi obbligatori diversi: il test lo dice.
            Err(error) => panic!("manifest di prova non valido: {error}"),
        };
        let index_url = format!("file://{}", repo.join("index.json").display());
        let catalog = Catalog {
            schema: SCHEMA,
            plugins: vec![entry.clone()],
        };
        let index = serde_json::to_vec_pretty(&catalog).unwrap();
        fs::write(repo.join("index.json"), &index).unwrap();
        fs::write(
            repo.join("index.json.sig"),
            signing::encode_hex(keypair.sign(&signed_message(&index)).as_ref()),
        )
        .unwrap();

        // Due voci con lo stesso id: catalogo rifiutato.
        let duplicate = Catalog {
            schema: SCHEMA,
            plugins: vec![entry.clone(), entry.clone()],
        };
        let duplicate_bytes = serde_json::to_vec(&duplicate).unwrap();
        let duplicate_sig =
            signing::encode_hex(keypair.sign(&signed_message(&duplicate_bytes)).as_ref());
        assert!(parse_verified(&duplicate_bytes, &duplicate_sig, &verifier).is_err());

        let loaded = load(&index_url, &verifier).unwrap();
        assert_eq!(loaded, catalog);
        install(&index_url, &loaded.plugins[0], &plugins, &verifier).unwrap();
        assert_eq!(
            installed_version(&plugins, "prova").as_deref(),
            Some("1.0.0")
        );

        // Aggiornamento: nuova versione nel catalogo.
        signed_bundle(&repo.join("prova"), "prova", "1.1.0", &keypair);
        let newer = entry_for_bundle(&repo.join("prova"), "prova/").unwrap();
        install(&index_url, &newer, &plugins, &verifier).unwrap();
        assert_eq!(
            installed_version(&plugins, "prova").as_deref(),
            Some("1.1.0")
        );

        // WASM manomesso: SHA-256 diverso, la versione installata resta.
        fs::write(repo.join("prova/plugin.wasm"), b"\0asm\x01\0\0\0evil").unwrap();
        assert!(install(&index_url, &newer, &plugins, &verifier).is_err());
        assert_eq!(
            installed_version(&plugins, "prova").as_deref(),
            Some("1.1.0")
        );
        // Nessuna cartella temporanea rimasta.
        let leftovers: Vec<_> = fs::read_dir(&plugins)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with('.'))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");

        // Catalogo che dichiara una versione diversa dal bundle: rifiutato.
        signed_bundle(&repo.join("prova"), "prova", "1.1.0", &keypair);
        let mut lying = entry_for_bundle(&repo.join("prova"), "prova/").unwrap();
        lying.version = "9.9.9".into();
        assert!(install(&index_url, &lying, &plugins, &verifier).is_err());

        uninstall(&plugins, "prova").unwrap();
        assert_eq!(installed_version(&plugins, "prova"), None);
        let _ = fs::remove_dir_all(root);
    }
}
