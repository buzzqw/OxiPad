//! Firma Ed25519 degli asset di release OxiPad.
//!
//! ```text
//! oxipad-release-sign generate <chiave.pk8>
//! oxipad-release-sign pubkey   <chiave.pk8>
//! oxipad-release-sign sign-update <chiave.pk8> <tag> <file>...
//! oxipad-release-sign verify-update <tag> <file> [<file.sig>]
//! ```
//!
//! `sign-update` writes `<file>.sig` (128 hex characters): the signature
//! covers the tag, the asset file name and the file's SHA-256 digest.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use oxi_release::{Verifier, encode_hex, load_keypair, sha256_file, sign_update};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [command, key] if command == "generate" => generate(key),
        [command, key] if command == "pubkey" => pubkey(key),
        [command, key, tag, files @ ..] if command == "sign-update" && !files.is_empty() => {
            sign_files(key, tag, files)
        }
        [command, tag, file] if command == "verify-update" => verify_update(tag, file, None),
        [command, tag, file, sig] if command == "verify-update" => {
            verify_update(tag, file, Some(sig))
        }
        _ => {
            eprintln!(
                "uso: oxipad-release-sign generate <chiave.pk8>\n     \
                 oxipad-release-sign pubkey <chiave.pk8>\n     \
                 oxipad-release-sign sign-update <chiave.pk8> <tag> <file>...\n     \
                 oxipad-release-sign verify-update <tag> <file> [<file.sig>]"
            );
            ExitCode::FAILURE
        }
    }
}

fn generate(path: &str) -> ExitCode {
    if Path::new(path).exists() {
        eprintln!("{path}: esiste già, rifiuto di sovrascrivere la chiave");
        return ExitCode::FAILURE;
    }
    let rng = SystemRandom::new();
    let Ok(pkcs8) = Ed25519KeyPair::generate_pkcs8(&rng) else {
        eprintln!("generazione chiave fallita");
        return ExitCode::FAILURE;
    };
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = match options.open(path) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("{path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = file.write_all(pkcs8.as_ref()) {
        eprintln!("{path}: {error}");
        return ExitCode::FAILURE;
    }
    let Ok(keypair) = load_keypair(pkcs8.as_ref()) else {
        eprintln!("chiave generata non valida");
        return ExitCode::FAILURE;
    };
    println!("{}", encode_hex(keypair.public_key().as_ref()));
    ExitCode::SUCCESS
}

fn read_key(path: &str) -> Result<Ed25519KeyPair, ExitCode> {
    let bytes = fs::read(path).map_err(|error| {
        eprintln!("{path}: {error}");
        ExitCode::FAILURE
    })?;
    load_keypair(&bytes).map_err(|error| {
        eprintln!("{path}: {error}");
        ExitCode::FAILURE
    })
}

fn pubkey(path: &str) -> ExitCode {
    match read_key(path) {
        Ok(keypair) => {
            println!("{}", encode_hex(keypair.public_key().as_ref()));
            ExitCode::SUCCESS
        }
        Err(code) => code,
    }
}

fn signature_path(path: &str) -> PathBuf {
    PathBuf::from(format!("{path}.sig"))
}

fn sign_files(key: &str, tag: &str, files: &[String]) -> ExitCode {
    let keypair = match read_key(key) {
        Ok(keypair) => keypair,
        Err(code) => return code,
    };
    for path in files {
        let Some(name) = Path::new(path)
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string)
        else {
            eprintln!("{path}: nome file non UTF-8");
            return ExitCode::FAILURE;
        };
        let digest = match sha256_file(Path::new(path)) {
            Ok(digest) => digest,
            Err(error) => {
                eprintln!("{path}: {error}");
                return ExitCode::FAILURE;
            }
        };
        let signature = sign_update(&keypair, tag, &name, &digest);
        let target = signature_path(path);
        if let Err(error) = fs::write(&target, format!("{signature}\n")) {
            eprintln!("{}: {error}", target.display());
            return ExitCode::FAILURE;
        }
        println!("{}", target.display());
    }
    ExitCode::SUCCESS
}

fn verify_update(tag: &str, file: &str, sig: Option<&str>) -> ExitCode {
    let Some(name) = Path::new(file)
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
    else {
        eprintln!("{file}: nome file non UTF-8");
        return ExitCode::FAILURE;
    };
    let digest = match sha256_file(Path::new(file)) {
        Ok(digest) => digest,
        Err(error) => {
            eprintln!("{file}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let sig_path = sig
        .map(PathBuf::from)
        .unwrap_or_else(|| signature_path(file));
    let signature = match fs::read_to_string(&sig_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("{}: {error}", sig_path.display());
            return ExitCode::FAILURE;
        }
    };
    let verifier = match Verifier::official() {
        Ok(verifier) => verifier,
        Err(error) => {
            eprintln!("chiave pubblica ufficiale: {error}");
            return ExitCode::FAILURE;
        }
    };
    match verifier.verify_hex(tag, &name, &digest, &signature) {
        Ok(()) => {
            println!("firma valida: {tag} {name} {digest}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{file}: {error}");
            ExitCode::FAILURE
        }
    }
}
