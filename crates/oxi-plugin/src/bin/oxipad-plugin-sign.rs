//! Firma dei plugin OxiPad.
//!
//! ```text
//! oxipad-plugin-sign generate <chiave.pk8>
//! oxipad-plugin-sign pubkey   <chiave.pk8>
//! oxipad-plugin-sign sign     <chiave.pk8> <cartella-plugin>
//! ```
//!
//! `sign` scrive `plugin.sig` (esadecimale) nella cartella del plugin.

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
        _ => {
            eprintln!(
                "uso: oxipad-plugin-sign generate <chiave.pk8>\n     \
                 oxipad-plugin-sign pubkey <chiave.pk8>\n     \
                 oxipad-plugin-sign sign <chiave.pk8> <cartella-plugin>"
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
