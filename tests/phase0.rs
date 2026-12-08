use serde_json::json;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_mycelium")
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("spawn mycelium")
}

fn ok(args: &[&str]) -> String {
    let out = run(args);
    assert!(
        out.status.success(),
        "command failed: {:?}\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn fails(args: &[&str]) {
    let out = run(args);
    assert!(
        !out.status.success(),
        "command unexpectedly passed: {:?}\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn write_cert(path: &Path, weights_root: &str) {
    let cert = json!({
        "kind": "lora",
        "version": "0.1.0",
        "base_model": format!("sha256:{}", "0".repeat(64)),
        "targets": ["q_proj", "v_proj"],
        "weights_root": weights_root,
        "training": {
            "dataset_root": format!("sha256:{}", "1".repeat(64)),
            "examples": 1240,
            "epochs": 3,
            "seed": 7,
            "deterministic": true
        },
        "claims": {
            "parity": 0.999,
            "regression": { "passed": 118, "failed": 0 },
            "noninterference": true,
            "reversible_training": true
        },
        "created_at": "2026-12-07T00:00:00Z"
    });
    fs::write(path, serde_json::to_string_pretty(&cert).unwrap()).unwrap();
}

#[test]
fn phase0_verifies_and_detects_tampering() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let art = root.join("adapter");
    fs::create_dir_all(&art).unwrap();
    fs::write(art.join("weights.bin"), b"the adapter weights").unwrap();
    fs::write(art.join("meta.json"), br#"{"rank":8}"#).unwrap();

    let art_s = art.to_str().unwrap();
    let artifact_root = ok(&["root", art_s]).trim().to_string();
    assert!(artifact_root.starts_with("sha256:"));

    let cert = root.join("cert.json");
    write_cert(&cert, &artifact_root);
    let cert_s = cert.to_str().unwrap();

    let key = root.join("key.json");
    let key_s = key.to_str().unwrap();
    ok(&["keygen", "--out", key_s]);

    let key_doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&key).unwrap()).unwrap();
    let pubkey = key_doc["public"].as_str().unwrap().to_string();

    ok(&["sign", cert_s, "--key", key_s]);
    ok(&["verify", cert_s, "--artifact", art_s, "--pubkey", &pubkey]);

    // A flipped byte in the artifact must fail.
    fs::write(art.join("weights.bin"), b"the adapter weightz").unwrap();
    fails(&["verify", cert_s, "--artifact", art_s, "--pubkey", &pubkey]);

    // Restore, then tamper the certificate body.
    fs::write(art.join("weights.bin"), b"the adapter weights").unwrap();
    ok(&["verify", cert_s, "--artifact", art_s, "--pubkey", &pubkey]);
    let mut doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&cert).unwrap()).unwrap();
    doc["claims"]["parity"] = json!(0.5);
    fs::write(&cert, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
    fails(&["verify", cert_s, "--artifact", art_s, "--pubkey", &pubkey]);

    // A different public key must fail.
    let key2 = root.join("key2.json");
    let key2_s = key2.to_str().unwrap();
    ok(&["keygen", "--out", key2_s]);
    let key2_doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&key2).unwrap()).unwrap();
    let pubkey2 = key2_doc["public"].as_str().unwrap().to_string();
    fails(&["verify", cert_s, "--artifact", art_s, "--pubkey", &pubkey2]);
}

#[test]
fn pinned_pubkey_must_match_declared_signer() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let art = root.join("adapter");
    fs::create_dir_all(&art).unwrap();
    fs::write(art.join("w.bin"), b"weights").unwrap();
    let art_s = art.to_str().unwrap();
    let artifact_root = ok(&["root", art_s]).trim().to_string();

    let cert = root.join("cert.json");
    write_cert(&cert, &artifact_root);
    let cert_s = cert.to_str().unwrap();

    let key1 = root.join("key1.json");
    let key2 = root.join("key2.json");
    ok(&["keygen", "--out", key1.to_str().unwrap()]);
    ok(&["keygen", "--out", key2.to_str().unwrap()]);
    let pub1: String = serde_json::from_str::<serde_json::Value>(
        &fs::read_to_string(&key1).unwrap(),
    )
    .unwrap()["public"]
        .as_str()
        .unwrap()
        .to_string();
    let pub2: String = serde_json::from_str::<serde_json::Value>(
        &fs::read_to_string(&key2).unwrap(),
    )
    .unwrap()["public"]
        .as_str()
        .unwrap()
        .to_string();

    // Sign with key2, then rewrite the `signer` label to key1. The
    // signature is still valid under key2 because `signer` is outside
    // the signed body; pinning must catch the mismatch.
    ok(&["sign", cert_s, "--key", key2.to_str().unwrap()]);
    let mut doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&cert).unwrap()).unwrap();
    doc["signer"] = json!(pub1);
    fs::write(&cert, serde_json::to_string_pretty(&doc).unwrap()).unwrap();

    // Pinning key2: declared signer (key1) disagrees.
    fails(&["verify", cert_s, "--artifact", art_s, "--pubkey", &pub2]);
    // Pinning key1: label agrees but the signature was made by key2.
    fails(&["verify", cert_s, "--artifact", art_s, "--pubkey", &pub1]);
}

#[test]
fn root_is_order_independent_and_content_sensitive() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a");
    let b = tmp.path().join("b");
    fs::create_dir_all(&a).unwrap();
    fs::create_dir_all(&b).unwrap();
    fs::write(a.join("x"), b"1").unwrap();
    fs::write(a.join("y"), b"2").unwrap();
    fs::write(b.join("y"), b"2").unwrap();
    fs::write(b.join("x"), b"1").unwrap();
    let ra = ok(&["root", a.to_str().unwrap()]).trim().to_string();
    let rb = ok(&["root", b.to_str().unwrap()]).trim().to_string();
    assert_eq!(ra, rb);
    fs::write(b.join("x"), b"3").unwrap();
    let rb2 = ok(&["root", b.to_str().unwrap()]).trim().to_string();
    assert_ne!(ra, rb2);
}
