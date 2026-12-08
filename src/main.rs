//! mycelium — Phase 0: offline verification for certified adapters.
//!
//! The only job of this binary today is to answer one question without
//! trusting the producer:
//!
//!   given a certificate, an artifact directory, and a public key,
//!   do the bytes and the signature match?
//!
//! Everything else (forage, digest, grow, trial, graft, share) lands in
//! later phases. The verifier is first because a growth layer that cannot
//! be checked is worse than no growth layer at all.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const ROOT_PREFIX: &str = "sha256:";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        usage();
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    let result = match cmd {
        "keygen" => cmd_keygen(rest),
        "root" => cmd_root(rest),
        "sign" => cmd_sign(rest),
        "verify" => cmd_verify(rest),
        "help" | "--help" | "-h" => {
            usage();
            Ok(())
        }
        other => Err(format!("unknown command: {other}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("mycelium: {e}");
            ExitCode::FAILURE
        }
    }
}

fn usage() {
    eprintln!(
        "mycelium — on-device continual learning (Phase 0: verifier)\n\
         \n\
         usage:\n\
           mycelium keygen --out key.json\n\
           mycelium root <dir>\n\
           mycelium sign <cert.json> --key key.json\n\
           mycelium verify <cert.json> [--artifact <dir>] [--pubkey <hex>]\n"
    );
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn positional(args: &[String]) -> Option<&str> {
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            skip = true;
            continue;
        }
        return Some(a);
    }
    None
}

// ---------------------------------------------------------------- keygen

fn cmd_keygen(args: &[String]) -> Result<(), String> {
    let out = flag(args, "--out").ok_or("keygen: --out <path> is required")?;
    let sk = SigningKey::generate(&mut rand::rngs::OsRng);
    let vk = sk.verifying_key();
    let doc = serde_json::json!({
        "algorithm": "ed25519",
        "public": hex::encode(vk.to_bytes()),
        "secret": hex::encode(sk.to_bytes()),
    });
    fs::write(out, serde_json::to_string_pretty(&doc).unwrap())
        .map_err(|e| format!("write {out}: {e}"))?;
    println!("wrote {out}");
    println!("public key: {}", hex::encode(vk.to_bytes()));
    println!("warning: dev keypair — protect the secret, never commit it");
    Ok(())
}

// ------------------------------------------------------------------ root

fn cmd_root(args: &[String]) -> Result<(), String> {
    let dir = positional(args).ok_or("root: <dir> is required")?;
    let root = dir_root(Path::new(dir))?;
    println!("{root}");
    Ok(())
}

/// Deterministic directory root.
///
/// Files are sorted by relative path; for each file the hasher absorbs
/// `path`, a NUL separator, the little-endian byte length, and the bytes.
/// Symlinks are refused: a certificate must describe real files.
fn dir_root(dir: &Path) -> Result<String, String> {
    if !dir.is_dir() {
        return Err(format!("not a directory: {}", dir.display()));
    }
    let mut files = Vec::new();
    collect_files(dir, dir, &mut files)?;
    files.sort();
    let mut hasher = Sha256::new();
    for rel in &files {
        let path = dir.join(rel);
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("stat {}: {e}", path.display()))?;
        if !meta.file_type().is_file() {
            return Err(format!("not a regular file: {}", path.display()));
        }
        let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        hasher.update(rel.as_bytes());
        hasher.update([0u8]);
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    Ok(format!("{ROOT_PREFIX}{}", hex::encode(hasher.finalize())))
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("read_dir {}: {e}", dir.display()))?;
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .map_err(|_| format!("path escaped root: {}", path.display()))?
            .to_string_lossy()
            .to_string();
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("stat {}: {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!("symlink refused: {}", path.display()));
        }
        if meta.is_dir() {
            collect_files(root, &path, out)?;
        } else if meta.is_file() {
            out.push(rel);
        }
    }
    Ok(())
}

// ------------------------------------------------------------- canonical

/// Canonical JSON: object keys sorted recursively, no whitespace.
/// Signatures are over these bytes, so two serializers agree.
fn canonical(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut s = String::from("{");
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&serde_json::to_string(k).unwrap());
                s.push(':');
                s.push_str(&canonical(&map[*k]));
            }
            s.push('}');
            s
        }
        Value::Array(items) => {
            let mut s = String::from("[");
            for (i, v) in items.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&canonical(v));
            }
            s.push(']');
            s
        }
        other => serde_json::to_string(other).unwrap(),
    }
}

/// The signed view of a certificate: everything except `signature` and
/// `signer`.
///
/// Both fields are produced by signing, not part of the signed body. A
/// certificate that already carries a `signer` from a previous signing is
/// re-signed over the same body, so signing is idempotent.
fn unsigned(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut m = Map::new();
            for (k, v) in map {
                if k != "signature" && k != "signer" {
                    m.insert(k.clone(), v.clone());
                }
            }
            Value::Object(m)
        }
        other => other.clone(),
    }
}

fn load_json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))
}

// ------------------------------------------------------------------ sign

fn cmd_sign(args: &[String]) -> Result<(), String> {
    let cert_path = positional(args).ok_or("sign: <cert.json> is required")?;
    let key_path = flag(args, "--key").ok_or("sign: --key <key.json> is required")?;
    let key = load_json(Path::new(key_path))?;
    let secret = key
        .get("secret")
        .and_then(Value::as_str)
        .ok_or("sign: key file has no `secret`")?;
    let secret_bytes: [u8; 32] = hex::decode(secret)
        .map_err(|e| format!("sign: bad secret hex: {e}"))?
        .try_into()
        .map_err(|_| "sign: secret must be 32 bytes".to_string())?;
    let signing = SigningKey::from_bytes(&secret_bytes);
    let vk = signing.verifying_key();

    let cert = load_json(Path::new(cert_path))?;
    let body = unsigned(&cert);
    let sig = signing.sign(canonical(&body).as_bytes());

    let mut out = body;
    if let Value::Object(ref mut m) = out {
        m.insert(
            "signer".to_string(),
            Value::String(hex::encode(vk.to_bytes())),
        );
        m.insert(
            "signature".to_string(),
            Value::String(hex::encode(sig.to_bytes())),
        );
    }
    fs::write(cert_path, serde_json::to_string_pretty(&out).unwrap())
        .map_err(|e| format!("write {cert_path}: {e}"))?;
    println!("signed {cert_path}");
    println!("signer: {}", hex::encode(vk.to_bytes()));
    Ok(())
}

// ---------------------------------------------------------------- verify

fn cmd_verify(args: &[String]) -> Result<(), String> {
    let cert_path = positional(args).ok_or("verify: <cert.json> is required")?;
    let cert = load_json(Path::new(cert_path))?;

    let sig_hex = cert
        .get("signature")
        .and_then(Value::as_str)
        .ok_or("verify: certificate has no `signature`")?;
    let sig_bytes: [u8; 64] = hex::decode(sig_hex)
        .map_err(|e| format!("verify: bad signature hex: {e}"))?
        .try_into()
        .map_err(|_| "verify: signature must be 64 bytes".to_string())?;
    let signature = Signature::from_bytes(&sig_bytes);

    let pub_hex = match flag(args, "--pubkey") {
        Some(k) => k.to_string(),
        None => {
            let k = cert
                .get("signer")
                .and_then(Value::as_str)
                .ok_or("verify: no --pubkey and no `signer` in certificate")?;
            eprintln!("warning: verifying with the certificate's own `signer`; pass --pubkey to pin it");
            k.to_string()
        }
    };

    // If the certificate names a signer and the caller pinned one, they
    // must be the same. This catches a certificate re-signed by a
    // different key while keeping the old `signer` label.
    if flag(args, "--pubkey").is_some() {
        if let Some(declared) = cert.get("signer").and_then(Value::as_str) {
            if declared != pub_hex {
                return Err(format!(
                    "verify: certificate names signer {declared}, but --pubkey is {pub_hex}"
                ));
            }
        }
    }
    let pub_bytes: [u8; 32] = hex::decode(&pub_hex)
        .map_err(|e| format!("verify: bad public key hex: {e}"))?
        .try_into()
        .map_err(|_| "verify: public key must be 32 bytes".to_string())?;
    let verifying = VerifyingKey::from_bytes(&pub_bytes)
        .map_err(|e| format!("verify: invalid public key: {e}"))?;

    let body = unsigned(&cert);
    let message = canonical(&body);
    verifying
        .verify(message.as_bytes(), &signature)
        .map_err(|_| "verify: signature does not match the certificate".to_string())?;
    println!("signature: ok");

    if let Some(dir) = flag(args, "--artifact") {
        let actual = dir_root(Path::new(dir))?;
        let declared = body
            .get("weights_root")
            .and_then(Value::as_str)
            .ok_or("verify: certificate has no `weights_root`")?;
        if actual != declared {
            return Err(format!(
                "verify: artifact root mismatch\n  declared: {declared}\n  actual:   {actual}"
            ));
        }
        println!("artifact:  ok ({actual})");
    } else {
        println!("artifact:  skipped (no --artifact)");
    }

    println!("verified");
    Ok(())
}
