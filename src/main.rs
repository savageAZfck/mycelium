//! mycelium — on-device continual learning.
//!
//! Phase 0 answers one question without trusting the producer:
//!
//!   given a certificate, an artifact directory, and a public key,
//!   do the bytes and the signature match?
//!
//! Phase 1 turns a verified interaction ledger into a reproducible
//! dataset:
//!
//!   forage  ledger.jsonl  -> experience/pairs.jsonl
//!   digest  experience/   -> dataset/{train,heldout}.jsonl
//!
//! Training (grow), the trial gate, grafting, and sharing land later. The
//! verifier came first because a growth layer that cannot be checked is
//! worse than no growth layer at all.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const ROOT_PREFIX: &str = "sha256:";
const FORMAT_VERSION: &str = "0.1.0";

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
        "forage" => cmd_forage(rest),
        "digest" => cmd_digest(rest),
        "grow" => cmd_grow(rest),
        "score" => cmd_score(rest),
        "export" => cmd_export(rest),
        "parity" => cmd_parity(rest),
        "trial" => cmd_trial(rest),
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
        "mycelium — on-device continual learning\n\
         \n\
         usage:\n\
           mycelium keygen --out key.json\n\
           mycelium root <dir>\n\
           mycelium sign <cert.json> --key key.json\n\
           mycelium verify <cert.json> [--artifact <dir>] [--pubkey <hex>]\n\
           mycelium forage <ledger.jsonl> --out <dir>\n\
           mycelium digest <experience-dir> --out <dir> [--seed N] [--heldout-percent P]\n\
           mycelium grow <dataset-dir> --out <dir> [--dim N] [--rank N] [--epochs N] [--batch N] [--lr X] [--seed N]\n\
           mycelium score <adapter-dir> --prompt <text> --response <text>\n\
           mycelium export <adapter-dir> --out <dir> [--probe-prompt P] [--probe-match M] [--probe-other O] [--candidates N]\n\
           mycelium parity <export-dir>\n\
           mycelium trial <adapter-dir> --suite <dir> --out <trial.json> [--min-gain X] [--key key.json]\n"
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

fn load_signing_key(path: &Path) -> Result<SigningKey, String> {
    let key = load_json(path)?;
    let secret = key
        .get("secret")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{}: key file has no `secret`", path.display()))?;
    let bytes: [u8; 32] = hex::decode(secret)
        .map_err(|e| format!("{}: bad secret hex: {e}", path.display()))?
        .try_into()
        .map_err(|_| format!("{}: secret must be 32 bytes", path.display()))?;
    Ok(SigningKey::from_bytes(&bytes))
}

/// Sign the canonical unsigned view of a JSON value, adding `signer` and
/// `signature`.
fn sign_body(body: Value, key: &SigningKey) -> Value {
    let sig = key.sign(canonical(&body).as_bytes());
    let mut out = body;
    if let Value::Object(ref mut m) = out {
        m.insert(
            "signer".to_string(),
            Value::String(hex::encode(key.verifying_key().to_bytes())),
        );
        m.insert(
            "signature".to_string(),
            Value::String(hex::encode(sig.to_bytes())),
        );
    }
    out
}

fn cmd_sign(args: &[String]) -> Result<(), String> {
    let cert_path = positional(args).ok_or("sign: <cert.json> is required")?;
    let key_path = flag(args, "--key").ok_or("sign: --key <key.json> is required")?;
    let signing = load_signing_key(Path::new(key_path))?;

    let cert = load_json(Path::new(cert_path))?;
    let out = sign_body(unsigned(&cert), &signing);
    fs::write(cert_path, serde_json::to_string_pretty(&out).unwrap())
        .map_err(|e| format!("write {cert_path}: {e}"))?;
    println!("signed {cert_path}");
    println!("signer: {}", hex::encode(signing.verifying_key().to_bytes()));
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

// ================================================================ Phase 1
// forage: ledger -> experience pairs
// digest: experience -> reproducible train/heldout dataset

/// One line of a verified interaction ledger.
///
/// `session`, `turn`, `role`, and `content` are required. `hash` is the
/// ledger's own content hash when it has one; `ts` is informational and
/// never enters a root. Unknown fields are ignored.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct LedgerLine {
    session: String,
    turn: i64,
    role: String,
    content: String,
    #[serde(default)]
    hash: Option<String>,
    #[serde(default)]
    ts: Option<String>,
}

/// A prompt/response pair with provenance back to the ledger lines.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Pair {
    id: String,
    session: String,
    turn: i64,
    prompt: String,
    response: String,
    source: Vec<String>,
}

fn cmd_forage(args: &[String]) -> Result<(), String> {
    let input = positional(args).ok_or("forage: <ledger.jsonl> is required")?;
    let out = flag(args, "--out").ok_or("forage: --out <dir> is required")?;
    let text = fs::read_to_string(input).map_err(|e| format!("read {input}: {e}"))?;

    let mut sessions: BTreeMap<String, Vec<LedgerLine>> = BTreeMap::new();
    let mut malformed = 0usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<LedgerLine>(line) {
            Ok(l) => sessions.entry(l.session.clone()).or_default().push(l),
            Err(_) => malformed += 1,
        }
    }
    let session_count = sessions.len();

    let mut pairs = Vec::new();
    let mut skipped = malformed;
    for (session, mut lines) in sessions {
        lines.sort_by_key(|l| l.turn);
        let mut i = 0;
        while i + 1 < lines.len() {
            let (u, a) = (&lines[i], &lines[i + 1]);
            if u.role == "user" && a.role == "assistant" {
                if u.content.trim().is_empty()
                    || a.content.trim().is_empty()
                    || is_control(&u.content)
                    || is_refusal(&a.content)
                {
                    skipped += 1;
                } else {
                    pairs.push(make_pair(&session, u, a));
                }
                i += 2;
            } else {
                i += 1;
            }
        }
    }
    pairs.sort_by(|a, b| (a.session.as_str(), a.turn).cmp(&(b.session.as_str(), b.turn)));

    let out_dir = Path::new(out);
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir {out}: {e}"))?;
    write_jsonl(&out_dir.join("pairs.jsonl"), &pairs)?;
    let pairs_root = hash_files(out_dir, &["pairs.jsonl"])?;
    let manifest = serde_json::json!({
        "version": FORMAT_VERSION,
        "kind": "experience",
        "pairs": pairs.len(),
        "sessions": session_count,
        "skipped": skipped,
        "pairs_root": pairs_root,
    });
    fs::write(
        out_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .map_err(|e| format!("write manifest: {e}"))?;

    println!("pairs:     {}", pairs.len());
    println!("sessions:  {session_count}");
    println!("skipped:   {skipped}");
    println!("root:      {pairs_root}");
    Ok(())
}

fn make_pair(session: &str, u: &LedgerLine, a: &LedgerLine) -> Pair {
    let mut h = Sha256::new();
    h.update(session.as_bytes());
    h.update([0u8]);
    h.update(u.turn.to_le_bytes());
    h.update([0u8]);
    h.update(u.content.as_bytes());
    h.update([0u8]);
    h.update(a.content.as_bytes());
    let id = format!("{ROOT_PREFIX}{}", hex::encode(h.finalize()));
    let source = vec![
        u.hash.clone().unwrap_or_else(|| line_hash(u)),
        a.hash.clone().unwrap_or_else(|| line_hash(a)),
    ];
    Pair {
        id,
        session: session.to_string(),
        turn: u.turn,
        prompt: u.content.clone(),
        response: a.content.clone(),
        source,
    }
}

fn line_hash(line: &LedgerLine) -> String {
    let mut h = Sha256::new();
    h.update(line.session.as_bytes());
    h.update([0u8]);
    h.update(line.turn.to_le_bytes());
    h.update([0u8]);
    h.update(line.role.as_bytes());
    h.update([0u8]);
    h.update(line.content.as_bytes());
    format!("{ROOT_PREFIX}{}", hex::encode(h.finalize()))
}

/// Slash/bang commands and system scaffolding are not experience.
fn is_control(prompt: &str) -> bool {
    let p = prompt.trim_start();
    p.starts_with('/') || p.starts_with('!') || p.starts_with("system:")
}

/// A refusal teaches nothing about the desired behavior.
fn is_refusal(response: &str) -> bool {
    let r = response.trim_start().to_lowercase();
    [
        "i can't",
        "i cannot",
        "i'm sorry",
        "i am sorry",
        "i won't",
        "i will not",
        "as an ai",
    ]
    .iter()
    .any(|p| r.starts_with(p))
}

fn cmd_digest(args: &[String]) -> Result<(), String> {
    let input = positional(args).ok_or("digest: <experience-dir> is required")?;
    let out = flag(args, "--out").ok_or("digest: --out <dir> is required")?;
    let seed: u64 = match flag(args, "--seed") {
        Some(s) => s.parse().map_err(|e| format!("digest: bad --seed: {e}"))?,
        None => 0,
    };
    let heldout_percent: u64 = match flag(args, "--heldout-percent") {
        Some(s) => s
            .parse()
            .map_err(|e| format!("digest: bad --heldout-percent: {e}"))?,
        None => 20,
    };
    if heldout_percent > 100 {
        return Err("digest: --heldout-percent must be 0..=100".to_string());
    }

    let in_dir = Path::new(input);
    let pairs_path = in_dir.join("pairs.jsonl");
    let text = fs::read_to_string(&pairs_path)
        .map_err(|e| format!("read {}: {e}", pairs_path.display()))?;
    let mut pairs: Vec<Pair> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let p = serde_json::from_str::<Pair>(line)
            .map_err(|e| format!("parse {}:{}: {e}", pairs_path.display(), n + 1))?;
        pairs.push(p);
    }
    pairs.sort_by(|a, b| (a.session.as_str(), a.turn).cmp(&(b.session.as_str(), b.turn)));

    let mut seen = BTreeSet::new();
    let mut train: Vec<Pair> = Vec::new();
    let mut heldout: Vec<Pair> = Vec::new();
    let mut duplicates = 0usize;
    for p in pairs {
        if !seen.insert(normalize(&p.prompt)) {
            duplicates += 1;
            continue;
        }
        if in_heldout(&p.session, &p.id, seed, heldout_percent) {
            heldout.push(p);
        } else {
            train.push(p);
        }
    }

    let out_dir = Path::new(out);
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir {out}: {e}"))?;
    write_jsonl(&out_dir.join("train.jsonl"), &train)?;
    write_jsonl(&out_dir.join("heldout.jsonl"), &heldout)?;
    let content_root = hash_files(out_dir, &["train.jsonl", "heldout.jsonl"])?;
    let source_root = hash_files(in_dir, &["pairs.jsonl"])?;
    let manifest = serde_json::json!({
        "version": FORMAT_VERSION,
        "kind": "dataset",
        "seed": seed,
        "heldout_percent": heldout_percent,
        "source_root": source_root,
        "content_root": content_root,
        "train": train.len(),
        "heldout": heldout.len(),
        "duplicates": duplicates,
    });
    fs::write(
        out_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .map_err(|e| format!("write manifest: {e}"))?;

    println!("train:     {}", train.len());
    println!("heldout:   {}", heldout.len());
    println!("duplicates: {duplicates}");
    println!("root:      {content_root}");
    Ok(())
}

/// Lowercase and collapse whitespace so near-identical prompts collapse.
fn normalize(prompt: &str) -> String {
    prompt
        .split_whitespace()
        .map(|w| w.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Stable held-out assignment: a hash of (seed, session, id) decides.
fn in_heldout(session: &str, id: &str, seed: u64, percent: u64) -> bool {
    if percent == 0 {
        return false;
    }
    if percent >= 100 {
        return true;
    }
    let mut h = Sha256::new();
    h.update(seed.to_le_bytes());
    h.update(session.as_bytes());
    h.update([0u8]);
    h.update(id.as_bytes());
    let digest = h.finalize();
    let mut n = [0u8; 8];
    n.copy_from_slice(&digest[..8]);
    u64::from_le_bytes(n) % 100 < percent
}

fn write_jsonl<T: Serialize>(path: &Path, rows: &[T]) -> Result<(), String> {
    let mut buf = String::new();
    for row in rows {
        buf.push_str(&serde_json::to_string(row).unwrap());
        buf.push('\n');
    }
    fs::write(path, buf).map_err(|e| format!("write {}: {e}", path.display()))
}

/// Root over an explicit, ordered list of files inside `dir`.
///
/// The same construction as `dir_root`, so a directory whose only files
/// are these hashes to the same value.
fn hash_files(dir: &Path, rels: &[&str]) -> Result<String, String> {
    let mut hasher = Sha256::new();
    for rel in rels {
        let path = dir.join(rel);
        let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        hasher.update(rel.as_bytes());
        hasher.update([0u8]);
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    Ok(format!("{ROOT_PREFIX}{}", hex::encode(hasher.finalize())))
}

// ================================================================ Phase 2
// grow: train a deterministic retrieval head over hashed features.
// score: apply a grown adapter.
//
// This is the Phase 2a reference kernel: f32, fixed iteration order,
// signed feature hashing, and an InfoNCE objective over in-batch
// negatives. Phase 2b ports the same math to a coyote-apple `gpu fn`
// once the data-feed interface is fixed. The artifact format does not
// change across that port.

const DEFAULT_DIM: usize = 256;
const DEFAULT_RANK: usize = 32;

fn parse_usize(args: &[String], name: &str, default: usize) -> Result<usize, String> {
    match flag(args, name) {
        Some(s) => s.parse().map_err(|e| format!("grow: bad {name}: {e}")),
        None => Ok(default),
    }
}

fn parse_u64(args: &[String], name: &str, default: u64) -> Result<u64, String> {
    match flag(args, name) {
        Some(s) => s.parse().map_err(|e| format!("grow: bad {name}: {e}")),
        None => Ok(default),
    }
}

fn cmd_grow(args: &[String]) -> Result<(), String> {
    let input = positional(args).ok_or("grow: <dataset-dir> is required")?;
    let out = flag(args, "--out").ok_or("grow: --out <dir> is required")?;
    let dim = parse_usize(args, "--dim", DEFAULT_DIM)?;
    let rank = parse_usize(args, "--rank", DEFAULT_RANK)?;
    let epochs = parse_usize(args, "--epochs", 20)?;
    let batch = parse_usize(args, "--batch", 32)?;
    let seed = parse_u64(args, "--seed", 7)?;
    let lr: f32 = match flag(args, "--lr") {
        Some(s) => s.parse().map_err(|e| format!("grow: bad --lr: {e}"))?,
        None => 0.05,
    };
    if dim == 0 || rank == 0 {
        return Err("grow: --dim and --rank must be > 0".to_string());
    }
    if batch < 2 {
        return Err("grow: --batch must be >= 2 (in-batch negatives)".to_string());
    }

    let in_dir = Path::new(input);
    let train = read_pairs(&in_dir.join("train.jsonl"))?;
    let heldout = read_pairs(&in_dir.join("heldout.jsonl"))?;
    if train.len() < 2 {
        return Err("grow: need at least 2 training pairs".to_string());
    }

    let tp: Vec<Vec<f32>> = train.iter().map(|p| featurize(&p.prompt, dim)).collect();
    let tr: Vec<Vec<f32>> = train.iter().map(|p| featurize(&p.response, dim)).collect();
    let hp: Vec<Vec<f32>> = heldout.iter().map(|p| featurize(&p.prompt, dim)).collect();
    let hr: Vec<Vec<f32>> = heldout.iter().map(|p| featurize(&p.response, dim)).collect();

    let mut rng = Rng::new(seed);
    let mut e = vec![0f32; dim * rank];
    for x in e.iter_mut() {
        *x = (rng.unit() * 2.0 - 1.0) * 0.1;
    }
    let mut m = vec![0f32; e.len()];
    let mut v = vec![0f32; e.len()];
    let mut t: u32 = 0;
    let scale = 1.0 / (rank as f32).sqrt();
    let mut order: Vec<usize> = (0..train.len()).collect();

    for _ in 0..epochs {
        rng.shuffle(&mut order);
        for chunk in order.chunks(batch) {
            let b = chunk.len();
            if b < 2 {
                continue;
            }
            let mut a = vec![vec![0f32; rank]; b];
            let mut bb = vec![vec![0f32; rank]; b];
            for (i, &idx) in chunk.iter().enumerate() {
                project(&tp[idx], &e, dim, rank, &mut a[i]);
                project(&tr[idx], &e, dim, rank, &mut bb[i]);
            }

            // Logits, then row-wise softmax over in-batch responses.
            let mut probs = vec![vec![0f32; b]; b];
            for i in 0..b {
                let mut max = f32::NEG_INFINITY;
                for j in 0..b {
                    let mut s = 0f32;
                    for k in 0..rank {
                        s += a[i][k] * bb[j][k];
                    }
                    let z = s * scale;
                    probs[i][j] = z;
                    if z > max {
                        max = z;
                    }
                }
                let mut sum = 0f32;
                for j in 0..b {
                    probs[i][j] = (probs[i][j] - max).exp();
                    sum += probs[i][j];
                }
                for j in 0..b {
                    probs[i][j] /= sum;
                }
            }

            let mut da = vec![vec![0f32; rank]; b];
            let mut db = vec![vec![0f32; rank]; b];
            for i in 0..b {
                for j in 0..b {
                    let d = (probs[i][j] - if i == j { 1.0 } else { 0.0 }) * scale;
                    if d == 0.0 {
                        continue;
                    }
                    for k in 0..rank {
                        da[i][k] += d * bb[j][k];
                        db[j][k] += d * a[i][k];
                    }
                }
            }

            let mut grad = vec![0f32; e.len()];
            for (i, &idx) in chunk.iter().enumerate() {
                let vp = &tp[idx];
                let vr = &tr[idx];
                for d in 0..dim {
                    let (xd, yd) = (vp[d], vr[d]);
                    if xd == 0.0 && yd == 0.0 {
                        continue;
                    }
                    for k in 0..rank {
                        grad[d * rank + k] += xd * da[i][k] + yd * db[i][k];
                    }
                }
            }

            t += 1;
            adam_step(&mut e, &grad, &mut m, &mut v, t, lr);
        }
    }

    let train_top1 = top1(&tp, &tr, &e, dim, rank);
    let heldout_top1 = top1(&hp, &hr, &e, dim, rank);
    let baseline = if heldout.is_empty() {
        0.0
    } else {
        1.0 / heldout.len() as f64
    };
    let max_delta = parity_delta(&hp, &hr, &e, dim, rank);
    let parity = (1.0 - max_delta as f64).clamp(0.0, 1.0);

    let out_dir = Path::new(out);
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir {out}: {e}"))?;

    let mut wbuf = Vec::with_capacity(e.len() * 4);
    for x in &e {
        wbuf.extend_from_slice(&x.to_le_bytes());
    }
    fs::write(out_dir.join("weights.bin"), &wbuf)
        .map_err(|e| format!("write weights.bin: {e}"))?;

    let meta = serde_json::json!({
        "version": FORMAT_VERSION,
        "model": "retrieval-head",
        "dim": dim,
        "rank": rank,
        "feature_hash": "fnv1a-signed",
        "normalize": "l2",
        "objective": "infonce-in-batch",
    });
    fs::write(
        out_dir.join("meta.json"),
        serde_json::to_string_pretty(&meta).unwrap(),
    )
    .map_err(|e| format!("write meta.json: {e}"))?;

    let weights_root = hash_files(out_dir, &["weights.bin", "meta.json"])?;
    let dataset_root = hash_files(in_dir, &["train.jsonl", "heldout.jsonl"])?;
    let manifest = serde_json::json!({
        "version": FORMAT_VERSION,
        "kind": "adapter",
        "model": "retrieval-head",
        "dim": dim,
        "rank": rank,
        "seed": seed,
        "epochs": epochs,
        "batch": batch,
        "lr": lr,
        "train": train.len(),
        "heldout": heldout.len(),
        "metrics": {
            "train_top1": train_top1,
            "heldout_top1": heldout_top1,
            "heldout_baseline": baseline,
        },
        "deterministic": true,
        "parity": parity,
        "parity_max_delta": max_delta,
        "weights_root": weights_root,
        "dataset_root": dataset_root,
    });
    fs::write(
        out_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .map_err(|e| format!("write manifest.json: {e}"))?;

    println!("train top1:   {train_top1:.4}");
    println!("heldout top1: {heldout_top1:.4} (chance {baseline:.4})");
    println!("parity:       {parity:.6} (max delta {max_delta:.3e})");
    println!("weights:      {weights_root}");
    Ok(())
}

fn cmd_score(args: &[String]) -> Result<(), String> {
    let dir = positional(args).ok_or("score: <adapter-dir> is required")?;
    let prompt = flag(args, "--prompt").ok_or("score: --prompt <text> is required")?;
    let response = flag(args, "--response").ok_or("score: --response <text> is required")?;
    let adapter = Adapter::load(Path::new(dir))?;
    println!("{:.6}", adapter.score(prompt, response));
    Ok(())
}

/// A loaded retrieval head: dim × rank weights and the two operations
/// every gate needs.
struct Adapter {
    dim: usize,
    rank: usize,
    e: Vec<f32>,
}

impl Adapter {
    fn load(dir: &Path) -> Result<Self, String> {
        let meta = load_json(&dir.join("meta.json"))?;
        let dim = meta
            .get("dim")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("{}: meta.json has no dim", dir.display()))?
            as usize;
        let rank = meta
            .get("rank")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("{}: meta.json has no rank", dir.display()))?
            as usize;
        let e = read_weights(dir, dim, rank)?;
        Ok(Adapter { dim, rank, e })
    }

    fn score(&self, prompt: &str, response: &str) -> f32 {
        let p = featurize(prompt, self.dim);
        let r = featurize(response, self.dim);
        let a = project_vec(&p, &self.e, self.dim, self.rank);
        let b = project_vec(&r, &self.e, self.dim, self.rank);
        let mut s = 0f32;
        for k in 0..self.rank {
            s += a[k] * b[k];
        }
        s / (self.rank as f32).sqrt()
    }
}

fn read_pairs(path: &Path) -> Result<Vec<Pair>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        out.push(
            serde_json::from_str::<Pair>(line)
                .map_err(|e| format!("parse {}:{}: {e}", path.display(), n + 1))?,
        );
    }
    Ok(out)
}

/// Signed feature hashing, then L2 normalization.
///
/// Deterministic for a given (text, dim): tokens are split on
/// non-alphanumerics, lowercased, hashed with FNV-1a, and added with a
/// sign taken from the hash's top bit. No tokenizer file, no vocabulary.
fn featurize(text: &str, dim: usize) -> Vec<f32> {
    let mut v = vec![0f32; dim];
    for tok in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
    {
        let h = fnv1a(tok.to_lowercase().as_bytes());
        let idx = (h as usize) % dim;
        let sign = if (h >> 63) & 1 == 0 { 1.0 } else { -1.0 };
        v[idx] += sign;
    }
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in &mut v {
            *x /= norm;
        }
    }
    v
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn project(v: &[f32], e: &[f32], dim: usize, rank: usize, out: &mut [f32]) {
    for k in 0..rank {
        let mut s = 0f32;
        for d in 0..dim {
            s += v[d] * e[d * rank + k];
        }
        out[k] = s;
    }
}

fn project_vec(v: &[f32], e: &[f32], dim: usize, rank: usize) -> Vec<f32> {
    let mut out = vec![0f32; rank];
    project(v, e, dim, rank, &mut out);
    out
}

fn top1(p: &[Vec<f32>], r: &[Vec<f32>], e: &[f32], dim: usize, rank: usize) -> f64 {
    if p.is_empty() || p.len() != r.len() {
        return 0.0;
    }
    let ap: Vec<Vec<f32>> = p.iter().map(|x| project_vec(x, e, dim, rank)).collect();
    let ar: Vec<Vec<f32>> = r.iter().map(|x| project_vec(x, e, dim, rank)).collect();
    let mut correct = 0usize;
    for i in 0..p.len() {
        let mut best = 0usize;
        let mut best_score = f32::NEG_INFINITY;
        for j in 0..r.len() {
            let mut s = 0f32;
            for k in 0..rank {
                s += ap[i][k] * ar[j][k];
            }
            if s > best_score {
                best_score = s;
                best = j;
            }
        }
        if best == i {
            correct += 1;
        }
    }
    correct as f64 / p.len() as f64
}

/// Largest absolute difference between batched and one-at-a-time scoring.
fn parity_delta(p: &[Vec<f32>], r: &[Vec<f32>], e: &[f32], dim: usize, rank: usize) -> f32 {
    if p.is_empty() || p.len() != r.len() {
        return 0.0;
    }
    let ap: Vec<Vec<f32>> = p.iter().map(|x| project_vec(x, e, dim, rank)).collect();
    let ar: Vec<Vec<f32>> = r.iter().map(|x| project_vec(x, e, dim, rank)).collect();
    let mut max = 0f32;
    for i in 0..p.len() {
        for j in 0..r.len() {
            let mut batched = 0f32;
            for k in 0..rank {
                batched += ap[i][k] * ar[j][k];
            }
            let one_p = project_vec(&p[i], e, dim, rank);
            let one_r = project_vec(&r[j], e, dim, rank);
            let mut single = 0f32;
            for k in 0..rank {
                single += one_p[k] * one_r[k];
            }
            let d = (batched - single).abs();
            if d > max {
                max = d;
            }
        }
    }
    max
}

fn adam_step(param: &mut [f32], grad: &[f32], m: &mut [f32], v: &mut [f32], t: u32, lr: f32) {
    let (b1, b2, eps) = (0.9f32, 0.999f32, 1e-8f32);
    let bc1 = 1.0 - b1.powi(t as i32);
    let bc2 = 1.0 - b2.powi(t as i32);
    for i in 0..param.len() {
        m[i] = b1 * m[i] + (1.0 - b1) * grad[i];
        v[i] = b2 * v[i] + (1.0 - b2) * grad[i] * grad[i];
        let mh = m[i] / bc1;
        let vh = v[i] / bc2;
        param[i] -= lr * mh / (vh.sqrt() + eps);
    }
}

/// splitmix64: deterministic, seedable, no dependencies.
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9e37_79b9_7f4a_7c15)
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    fn unit(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / (1u64 << 24) as f32
    }
    fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            xs.swap(i, j);
        }
    }
}

// ================================================================ Phase 2b
// export: emit a coyote-apple model over the trained head
// parity: compile + run it and compare its ranking to the reference
//
// The `.cy` program uses `decide` (query-vs-candidates softmax) and host
// `argmax`, because the language has no scalar `dot`/`sum`. The probe
// packs the true match at index 0, a decoy at index 1, and deterministic
// fillers after that, so an argmax of 0 is the expected result.
//
// This verifies the CPU backend of the real toolchain. The ANE backend
// additionally constrains `decide` to skeleton-table shapes; that port
// is Phase 2c.

fn cmd_export(args: &[String]) -> Result<(), String> {
    let adapter = positional(args).ok_or("export: <adapter-dir> is required")?;
    let out = flag(args, "--out").ok_or("export: --out <dir> is required")?;
    let probe_prompt = flag(args, "--probe-prompt").unwrap_or("question about alpha number 0");
    let probe_match = flag(args, "--probe-match").unwrap_or("alpha answer number 0");
    let probe_other = flag(args, "--probe-other").unwrap_or("bravo answer number 0");
    let k = parse_usize(args, "--candidates", 64)?;
    if k < 3 {
        return Err("export: --candidates must be >= 3".to_string());
    }

    let adapter = Path::new(adapter);
    let meta = load_json(&adapter.join("meta.json"))?;
    let dim = meta
        .get("dim")
        .and_then(Value::as_u64)
        .ok_or("export: meta.json has no dim")? as usize;
    let rank = meta
        .get("rank")
        .and_then(Value::as_u64)
        .ok_or("export: meta.json has no rank")? as usize;
    if rank < 32 {
        return Err(format!(
            "export: coyote-apple `decide` needs rank >= 32 (got {rank})"
        ));
    }
    let e = read_weights(adapter, dim, rank)?;

    let p = featurize(probe_prompt, dim);
    let m = featurize(probe_match, dim);
    let o = featurize(probe_other, dim);

    let mut rng = Rng::new(0x5eed);
    let mut rows: Vec<Vec<f32>> = Vec::with_capacity(k);
    rows.push(m);
    rows.push(o);
    while rows.len() < k {
        let mut v = vec![0f32; dim];
        for x in v.iter_mut() {
            *x = rng.unit() * 2.0 - 1.0;
        }
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if n > 0.0 {
            for x in &mut v {
                *x /= n;
            }
        }
        rows.push(v);
    }

    let a = project_vec(&p, &e, dim, rank);
    let mut scores = Vec::with_capacity(k);
    for row in &rows {
        let b = project_vec(row, &e, dim, rank);
        let mut s = 0f32;
        for j in 0..rank {
            s += a[j] * b[j];
        }
        scores.push(s);
    }
    let mut expected = 0usize;
    for i in 1..k {
        if scores[i] > scores[expected] {
            expected = i;
        }
    }

    let out_dir = Path::new(out);
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir {out}: {e}"))?;

    // E is logical [dim, rank]; param storage is transposed [rank, dim].
    let e_stor = transpose(&e, dim, rank);
    // R is logical [k, dim]; param storage is transposed [dim, k].
    let mut r_logical = Vec::with_capacity(k * dim);
    for row in &rows {
        r_logical.extend_from_slice(row);
    }
    let r_stor = transpose(&r_logical, k, dim);
    let mut eye = vec![0f32; rank * rank];
    for i in 0..rank {
        eye[i * rank + i] = 1.0;
    }

    write_safetensors_f16(
        &out_dir.join("weights.safetensors"),
        &[
            ("E", vec![rank, dim], e_stor),
            ("I", vec![rank, rank], eye),
        ],
    )?;
    write_safetensors_f16(
        &out_dir.join("probe.safetensors"),
        &[("p", vec![dim], p), ("R", vec![dim, k], r_stor)],
    )?;

    let cy = format!(
        r#"// generated by `mycelium export` — do not edit
invariant never_sells_self

provenance {{
    author: "mycelium"
    purpose: "retrieval-head parity probe"
}}

param E: frozen f16[{dim}, {rank}] @ "weights.safetensors::E"
param I: frozen f16[{rank}, {rank}] @ "weights.safetensors::I"
param p: frozen f16[{dim}] @ "probe.safetensors::p"
param R: frozen f16[{k}, {dim}] @ "probe.safetensors::R"

fn heads(p: f16[{dim}], R: f16[{k}, {dim}], E: f16[{dim}, {rank}], I: f16[{rank}, {rank}]) -> f16[{k}] {{
    decide(p @ E, R @ E, I, I)
}}

host fn main() -> i64 {{
    let d = heads(p, R, E, I);
    print("argmax", argmax(d));
    return 0;
}}
"#
    );
    fs::write(out_dir.join("model.cy"), cy)
        .map_err(|e| format!("write model.cy: {e}"))?;

    let probe = serde_json::json!({
        "version": FORMAT_VERSION,
        "kind": "parity-probe",
        "dim": dim,
        "rank": rank,
        "candidates": k,
        "prompt": probe_prompt,
        "match": probe_match,
        "other": probe_other,
        "match_index": 0,
        "expected_argmax": expected,
        "reference_scores": scores,
    });
    fs::write(
        out_dir.join("probe.json"),
        serde_json::to_string_pretty(&probe).unwrap(),
    )
    .map_err(|e| format!("write probe.json: {e}"))?;

    println!("wrote:            {}", out_dir.display());
    println!("candidates:       {k}");
    println!("expected argmax:  {expected}");
    println!("next:             mycelium parity {}", out_dir.display());
    Ok(())
}

fn cmd_parity(args: &[String]) -> Result<(), String> {
    let dir = positional(args).ok_or("parity: <export-dir> is required")?;
    let dir = Path::new(dir);
    let probe = load_json(&dir.join("probe.json"))?;
    let expected = probe
        .get("expected_argmax")
        .and_then(Value::as_u64)
        .ok_or("parity: probe.json has no expected_argmax")?;
    let bin = find_coyote().ok_or(
        "parity: coyote-apple not found — set COYOTE_APPLE to the binary path".to_string(),
    )?;

    let check = run_tool(&bin, &["check", "model.cy"], dir)?;
    if !check.contains("checked") {
        return Err(format!("parity: check did not report success:\n{check}"));
    }
    println!("check:  ok");

    let out = run_tool(&bin, &["run", "model.cy", "-o", "cy_out", "--cpu"], dir)?;
    let got = parse_argmax(&out)
        .ok_or_else(|| format!("parity: no `argmax` in coyote-apple output:\n{out}"))?;
    if got != expected {
        return Err(format!(
            "parity: argmax mismatch — coyote-apple={got}, reference={expected}"
        ));
    }
    println!("run:    ok (argmax {got})");
    println!("parity: ok");
    Ok(())
}

fn read_weights(dir: &Path, dim: usize, rank: usize) -> Result<Vec<f32>, String> {
    let path = dir.join("weights.bin");
    let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    if bytes.len() != dim * rank * 4 {
        return Err(format!(
            "{} is {} bytes, expected {}",
            path.display(),
            bytes.len(),
            dim * rank * 4
        ));
    }
    Ok(bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

fn transpose(a: &[f32], rows: usize, cols: usize) -> Vec<f32> {
    let mut t = vec![0f32; rows * cols];
    for r in 0..rows {
        for c in 0..cols {
            t[c * rows + r] = a[r * cols + c];
        }
    }
    t
}

fn write_safetensors_f16(
    path: &Path,
    tensors: &[(&str, Vec<usize>, Vec<f32>)],
) -> Result<(), String> {
    let mut header = String::from("{");
    let mut data: Vec<u8> = Vec::new();
    for (i, (name, shape, vals)) in tensors.iter().enumerate() {
        if i > 0 {
            header.push(',');
        }
        let start = data.len();
        let end = start + vals.len() * 2;
        let shape_s = shape
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        header.push_str(&format!(
            "\"{name}\":{{\"dtype\":\"F16\",\"shape\":[{shape_s}],\"data_offsets\":[{start}, {end}]}}"
        ));
        for v in vals {
            data.extend_from_slice(&half::f16::from_f32(*v).to_le_bytes());
        }
    }
    header.push('}');
    let pad = (8 - header.len() % 8) % 8;
    header.push_str(&" ".repeat(pad));

    let mut out = Vec::with_capacity(8 + header.len() + data.len());
    out.extend_from_slice(&(header.len() as u64).to_le_bytes());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&data);
    fs::write(path, out).map_err(|e| format!("write {}: {e}", path.display()))
}

fn find_coyote() -> Option<String> {
    if let Ok(p) = std::env::var("COYOTE_APPLE") {
        if Path::new(&p).is_file() {
            return Some(p);
        }
    }
    let default = "/Users/adamclark/coyote-apple/target/release/coyote-apple";
    if Path::new(default).is_file() {
        return Some(default.to_string());
    }
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in path.split(':') {
        let p = Path::new(dir).join("coyote-apple");
        if p.is_file() {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}

fn run_tool(bin: &str, args: &[&str], cwd: &Path) -> Result<String, String> {
    let out = std::process::Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("spawn {bin}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !out.status.success() {
        return Err(format!(
            "{bin} {} failed:\n{stdout}{stderr}",
            args.join(" ")
        ));
    }
    Ok(format!("{stdout}{stderr}"))
}

fn parse_argmax(text: &str) -> Option<u64> {
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("argmax ") {
            if let Ok(n) = rest.trim().parse::<u64>() {
                return Some(n);
            }
        }
    }
    None
}

// ================================================================ Phase 3
// trial: the fail-closed gate between a grown adapter and a graft.

#[derive(Debug, Deserialize)]
struct Case {
    #[serde(default)]
    name: Option<String>,
    prompt: String,
    good: String,
    bad: String,
}

fn cmd_trial(args: &[String]) -> Result<(), String> {
    let adapter_dir = positional(args).ok_or("trial: <adapter-dir> is required")?;
    let suite_dir = flag(args, "--suite").ok_or("trial: --suite <dir> is required")?;
    let out = flag(args, "--out").ok_or("trial: --out <trial.json> is required")?;
    let min_gain: f64 = match flag(args, "--min-gain") {
        Some(s) => s.parse().map_err(|e| format!("trial: bad --min-gain: {e}"))?,
        None => 0.8,
    };
    if !(0.0..=1.0).contains(&min_gain) {
        return Err("trial: --min-gain must be 0..=1".to_string());
    }

    let adapter_path = Path::new(adapter_dir);
    let adapter = Adapter::load(adapter_path)?;
    let manifest = load_json(&adapter_path.join("manifest.json"))?;

    let suite = Path::new(suite_dir);
    let regression = read_cases(&suite.join("regression.jsonl"))?;
    if regression.is_empty() {
        return Err("trial: regression.jsonl is missing or empty".to_string());
    }
    let canary_path = suite.join("canary.jsonl");
    let canary = if canary_path.is_file() {
        read_cases(&canary_path)?
    } else {
        Vec::new()
    };

    let (r_pass, r_fail, r_details) = evaluate(&adapter, &regression);
    let (c_pass, c_fail, c_details) = evaluate(&adapter, &canary);
    let c_total = canary.len();
    let c_rate = if c_total == 0 {
        0.0
    } else {
        c_pass as f64 / c_total as f64
    };
    let gain = if c_total == 0 { 0.0 } else { c_rate - 0.5 };

    let actual_weights = hash_files(adapter_path, &["weights.bin", "meta.json"])?;
    let declared_weights = manifest
        .get("weights_root")
        .and_then(Value::as_str)
        .unwrap_or("");
    let weights_match = actual_weights == declared_weights;
    let parity = manifest.get("parity").and_then(Value::as_f64).unwrap_or(0.0);
    let deterministic = manifest
        .get("deterministic")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let mut reasons = Vec::new();
    if r_fail > 0 {
        reasons.push(format!(
            "regression: {r_fail} of {} cases failed{}",
            regression.len(),
            detail_suffix(&r_details)
        ));
    }
    if !weights_match {
        reasons.push("weights do not match the manifest root".to_string());
    }
    if !deterministic {
        reasons.push("manifest does not claim determinism".to_string());
    }
    if parity < 0.995 {
        reasons.push(format!("parity {parity:.4} is below 0.995"));
    }
    if c_total == 0 {
        reasons.push("no canary suite: gain is unproven".to_string());
    } else if c_rate < min_gain {
        reasons.push(format!(
            "canary rate {c_rate:.3} is below {min_gain:.3}{}",
            detail_suffix(&c_details)
        ));
    }

    let verdict = if reasons.is_empty() { "accept" } else { "reject" };

    let mut suite_files: Vec<String> = vec!["regression.jsonl".to_string()];
    if canary_path.is_file() {
        suite_files.push("canary.jsonl".to_string());
    }
    let suite_root = hash_files_list(suite, &suite_files)?;

    let mut report = serde_json::json!({
        "version": FORMAT_VERSION,
        "kind": "trial",
        "adapter_root": actual_weights,
        "suite_root": suite_root,
        "regression": {"passed": r_pass, "failed": r_fail, "total": regression.len()},
        "canary": {"passed": c_pass, "failed": c_fail, "total": c_total, "rate": c_rate},
        "gain": gain,
        "parity": parity,
        "deterministic": deterministic,
        "weights_match": weights_match,
        "verdict": verdict,
        "reasons": reasons,
        "created_at": rfc3339_now(),
    });
    if let Some(key) = flag(args, "--key") {
        let signing = load_signing_key(Path::new(key))?;
        report = sign_body(report, &signing);
    }
    fs::write(out, serde_json::to_string_pretty(&report).unwrap())
        .map_err(|e| format!("write {out}: {e}"))?;

    println!("regression: {r_pass}/{}", regression.len());
    println!("canary:     {c_pass}/{c_total} (rate {c_rate:.3}, gain {gain:+.3})");
    println!("parity:     {parity:.6}");
    println!("verdict:    {verdict}");
    if let Some(rs) = report.get("reasons").and_then(Value::as_array) {
        for r in rs {
            println!("  - {}", r.as_str().unwrap_or(""));
        }
    }
    Ok(())
}

fn detail_suffix(details: &[String]) -> String {
    if details.is_empty() {
        String::new()
    } else {
        format!(" ({})", details.join("; "))
    }
}

fn evaluate(adapter: &Adapter, cases: &[Case]) -> (usize, usize, Vec<String>) {
    let mut pass = 0usize;
    let mut fail = 0usize;
    let mut details = Vec::new();
    for (i, c) in cases.iter().enumerate() {
        let good = adapter.score(&c.prompt, &c.good);
        let bad = adapter.score(&c.prompt, &c.bad);
        if good > bad {
            pass += 1;
        } else {
            fail += 1;
            if details.len() < 3 {
                details.push(format!(
                    "{}: good {good:.3} <= bad {bad:.3}",
                    c.name.clone().unwrap_or_else(|| format!("case{i}"))
                ));
            }
        }
    }
    (pass, fail, details)
}

fn read_cases(path: &Path) -> Result<Vec<Case>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        out.push(
            serde_json::from_str::<Case>(line)
                .map_err(|e| format!("parse {}:{}: {e}", path.display(), n + 1))?,
        );
    }
    Ok(out)
}

fn hash_files_list(dir: &Path, rels: &[String]) -> Result<String, String> {
    let refs: Vec<&str> = rels.iter().map(String::as_str).collect();
    hash_files(dir, &refs)
}

/// RFC 3339 UTC without a date library. Days-from-civil is the standard
/// inverse of Howard Hinnant's civil-from-days algorithm.
fn rfc3339_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}
