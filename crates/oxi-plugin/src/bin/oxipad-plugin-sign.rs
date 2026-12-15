//! Firma dei plugin OxiPad.
//!
//! ```text
//! oxipad-plugin-sign generate <chiave.pk8>
//! oxipad-plugin-sign pubkey   <chiave.pk8>
//! oxipad-plugin-sign sign     <chiave.pk8> <cartella-plugin>
//! oxipad-plugin-sign catalog  <chiave.pk8> <cartella-catalogo>
//! ```
//!
//! `sign` scrive `plugin.sig` (esadecimale) nella cartella del plugin.
//! `catalog` legge le sottocartelle con un bundle firmato, scrive
//! `index.json` (dimensioni e SHA-256 dei file) e lo firma in
//! `index.json.sig`: la cartella si pubblica così com'è.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use oxi_plugin::signature::signing;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [command, key] if command == "generate" => generate(key),
        [command, key] if command == "pubkey" => pubkey(key),
        [command, key, dir] if command == "sign" => sign(key, dir),
        [command, key, dir] if command == "catalog" => catalog(key, dir),
        _ => {
            eprintln!(
                "uso: oxipad-plugin-sign generate <chiave.pk8>\n     \
                 oxipad-plugin-sign pubkey <chiave.pk8>\n     \
                 oxipad-plugin-sign sign <chiave.pk8> <cartella-plugin>\n     \
                 oxipad-plugin-sign catalog <chiave.pk8> <cartella-catalogo>"
            );
            ExitCode::FAILURE
        }
    }
}

fn generate(path: &str) -> ExitCode {
    let rng = SystemRandom::new();
    let Ok(pkcs8) = Ed25519KeyPair::generate_pkcs8(&rng) else {
        eprintln!("generazione chiave fallita");
        return ExitCode::FAILURE;
    };
    if let Err(error) = fs::write(path, pkcs8.as_ref()) {
        eprintln!("{path}: {error}");
        return ExitCode::FAILURE;
    }
    let Ok(keypair) = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()) else {
        eprintln!("chiave generata non valida");
        return ExitCode::FAILURE;
    };
    println!("{}", signing::encode_hex(keypair.public_key().as_ref()));
    ExitCode::SUCCESS
}

fn load_key(path: &str) -> Result<Ed25519KeyPair, ExitCode> {
    let bytes = fs::read(path).map_err(|error| {
        eprintln!("{path}: {error}");
        ExitCode::FAILURE
    })?;
    Ed25519KeyPair::from_pkcs8(&bytes).map_err(|_| {
        eprintln!("{path}: non è una chiave Ed25519 PKCS#8 valida");
        ExitCode::FAILURE
    })
}

fn pubkey(path: &str) -> ExitCode {
    match load_key(path) {
        Ok(keypair) => {
            println!("{}", signing::encode_hex(keypair.public_key().as_ref()));
            ExitCode::SUCCESS
        }
        Err(code) => code,
    }
}

fn sign(key: &str, dir: &str) -> ExitCode {
    let keypair = match load_key(key) {
        Ok(keypair) => keypair,
        Err(code) => return code,
    };
    let dir = Path::new(dir);
    let manifest = match fs::read(dir.join("plugin.toml")) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("{}: {error}", dir.join("plugin.toml").display());
            return ExitCode::FAILURE;
        }
    };
    let wasm = match fs::read(dir.join("plugin.wasm")) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("{}: {error}", dir.join("plugin.wasm").display());
            return ExitCode::FAILURE;
        }
    };
    let signature = signing::sign(&keypair, &manifest, &wasm);
    if let Err(error) = fs::write(dir.join("plugin.sig"), signature) {
        eprintln!("{}: {error}", dir.join("plugin.sig").display());
        return ExitCode::FAILURE;
    }
    println!("{}", dir.join("plugin.sig").display());
    ExitCode::SUCCESS
}

fn catalog(key: &str, dir: &str) -> ExitCode {
    use oxi_plugin::catalog::{self, Catalog, SCHEMA};
    let keypair = match load_key(key) {
        Ok(keypair) => keypair,
        Err(code) => return code,
    };
    let dir = Path::new(dir);
    let mut folders: Vec<_> = match fs::read_dir(dir) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.join("plugin.toml").is_file())
            .collect(),
        Err(error) => {
            eprintln!("{}: {error}", dir.display());
            return ExitCode::FAILURE;
        }
    };
    folders.sort();
    let mut plugins = Vec::new();
    for folder in folders {
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        match catalog::entry_for_bundle(&folder, &format!("{name}/")) {
            Ok(entry) => plugins.push(entry),
            Err(error) => {
                eprintln!("{}: {error}", folder.display());
                return ExitCode::FAILURE;
            }
        }
    }
    let index = match serde_json::to_vec_pretty(&Catalog {
        schema: SCHEMA,
        plugins,
    }) {
        Ok(index) => index,
        Err(error) => {
            eprintln!("index.json: {error}");
            return ExitCode::FAILURE;
        }
    };
    let signature = signing::encode_hex(keypair.sign(&catalog::signed_message(&index)).as_ref());
    if let Err(error) = fs::write(dir.join("index.json"), &index)
        .and_then(|()| fs::write(dir.join("index.json.sig"), signature))
    {
        eprintln!("{}: {error}", dir.display());
        return ExitCode::FAILURE;
    }
    println!("{}", dir.join("index.json").display());
    ExitCode::SUCCESS
}
