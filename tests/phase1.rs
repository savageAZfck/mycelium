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
        "command unexpectedly passed: {:?}",
        args
    );
}

fn line(session: &str, turn: i64, role: &str, content: &str) -> serde_json::Value {
    json!({
        "session": session,
        "turn": turn,
        "role": role,
        "content": content,
        "hash": format!("sha256:{}", format!("{session}{turn}{role}").repeat(8).chars().take(64).collect::<String>()),
        "ts": "2026-12-01T00:00:00Z"
    })
}

fn write_ledger(path: &Path, rows: &[serde_json::Value]) {
    let mut buf = String::new();
    for r in rows {
        buf.push_str(&serde_json::to_string(r).unwrap());
        buf.push('\n');
    }
    fs::write(path, buf).unwrap();
}

fn fixture(path: &Path) {
    write_ledger(
        path,
        &[
            line("s1", 0, "user", "How do I reset my password?"),
            line("s1", 1, "assistant", "Open Settings, then Security."),
            line("s1", 2, "user", "/help"),
            line("s1", 3, "assistant", "Commands: /help /quit"),
            line("s1", 4, "user", "What is the warranty?"),
            line("s1", 5, "assistant", "I can't help with that."),
            line("s2", 0, "user", "how do I   RESET my password?"),
            line("s2", 1, "assistant", "Open Settings, then Security."),
            line("s2", 2, "user", "Where is the serial number?"),
            line("s2", 3, "assistant", "On the bottom of the device."),
            line("s3", 0, "user", "Can I export my data?"),
            line("s3", 1, "assistant", "Yes, under Privacy."),
        ],
    );
}

fn read_jsonl(path: &Path) -> Vec<serde_json::Value> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn forage_pairs_and_filters() {
    let tmp = tempfile::tempdir().unwrap();
    let ledger = tmp.path().join("ledger.jsonl");
    fixture(&ledger);
    let exp = tmp.path().join("experience");
    ok(&[
        "forage",
        ledger.to_str().unwrap(),
        "--out",
        exp.to_str().unwrap(),
    ]);

    let pairs = read_jsonl(&exp.join("pairs.jsonl"));
    assert_eq!(pairs.len(), 4, "one control pair and one refusal dropped");

    // Sorted by (session, turn).
    let keys: Vec<(String, i64)> = pairs
        .iter()
        .map(|p| (p["session"].as_str().unwrap().to_string(), p["turn"].as_i64().unwrap()))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);

    // Every pair has a stable id and provenance back to two lines.
    for p in &pairs {
        assert!(p["id"].as_str().unwrap().starts_with("sha256:"));
        assert_eq!(p["source"].as_array().unwrap().len(), 2);
    }

    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(exp.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["pairs"], 4);
    assert_eq!(manifest["sessions"], 3);
    assert_eq!(manifest["skipped"], 2);
    assert!(manifest["pairs_root"].as_str().unwrap().starts_with("sha256:"));
}

#[test]
fn digest_is_deterministic_and_dedupes() {
    let tmp = tempfile::tempdir().unwrap();
    let ledger = tmp.path().join("ledger.jsonl");
    fixture(&ledger);
    let exp = tmp.path().join("experience");
    ok(&["forage", ledger.to_str().unwrap(), "--out", exp.to_str().unwrap()]);

    let d1 = tmp.path().join("d1");
    let d2 = tmp.path().join("d2");
    ok(&["digest", exp.to_str().unwrap(), "--out", d1.to_str().unwrap()]);
    ok(&["digest", exp.to_str().unwrap(), "--out", d2.to_str().unwrap()]);

    let m1: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(d1.join("manifest.json")).unwrap()).unwrap();
    let m2: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(d2.join("manifest.json")).unwrap()).unwrap();

    // Same input, same seed -> identical roots and byte-identical files.
    assert_eq!(m1["content_root"], m2["content_root"]);
    assert_eq!(m1["source_root"], m2["source_root"]);
    for f in ["train.jsonl", "heldout.jsonl"] {
        assert_eq!(fs::read(d1.join(f)).unwrap(), fs::read(d2.join(f)).unwrap());
    }

    // The near-duplicate prompt collapsed; 4 pairs -> 3 examples.
    assert_eq!(m1["duplicates"], 1);
    assert_eq!(
        m1["train"].as_u64().unwrap() + m1["heldout"].as_u64().unwrap(),
        3
    );

    // Train and heldout never share an id.
    let train = read_jsonl(&d1.join("train.jsonl"));
    let held = read_jsonl(&d1.join("heldout.jsonl"));
    let tids: std::collections::BTreeSet<_> =
        train.iter().map(|p| p["id"].as_str().unwrap()).collect();
    for p in &held {
        assert!(!tids.contains(p["id"].as_str().unwrap()));
    }
}

#[test]
fn digest_roots_react_to_change_and_extremes() {
    let tmp = tempfile::tempdir().unwrap();
    let ledger = tmp.path().join("ledger.jsonl");
    fixture(&ledger);
    let exp = tmp.path().join("experience");
    ok(&["forage", ledger.to_str().unwrap(), "--out", exp.to_str().unwrap()]);

    let base = tmp.path().join("base");
    ok(&["digest", exp.to_str().unwrap(), "--out", base.to_str().unwrap()]);
    let base_root = serde_json::from_str::<serde_json::Value>(
        &fs::read_to_string(base.join("manifest.json")).unwrap(),
    )
    .unwrap()["content_root"]
        .as_str()
        .unwrap()
        .to_string();

    // Change one response; forage + digest again; the root must move.
    let mut rows = Vec::new();
    for l in fs::read_to_string(&ledger).unwrap().lines() {
        let mut v: serde_json::Value = serde_json::from_str(l).unwrap();
        if v["session"] == "s3" && v["turn"] == 1 {
            v["content"] = json!("Yes, under Settings > Privacy.");
        }
        rows.push(v);
    }
    write_ledger(&ledger, &rows);
    let exp2 = tmp.path().join("experience2");
    ok(&["forage", ledger.to_str().unwrap(), "--out", exp2.to_str().unwrap()]);
    let changed = tmp.path().join("changed");
    ok(&["digest", exp2.to_str().unwrap(), "--out", changed.to_str().unwrap()]);
    let changed_root = serde_json::from_str::<serde_json::Value>(
        &fs::read_to_string(changed.join("manifest.json")).unwrap(),
    )
    .unwrap()["content_root"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(base_root, changed_root);

    // 0% heldout -> everything trains; 100% -> everything held out.
    let all_train = tmp.path().join("all_train");
    ok(&[
        "digest",
        exp2.to_str().unwrap(),
        "--out",
        all_train.to_str().unwrap(),
        "--heldout-percent",
        "0",
    ]);
    let m: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(all_train.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(m["heldout"], 0);

    let all_held = tmp.path().join("all_held");
    ok(&[
        "digest",
        exp2.to_str().unwrap(),
        "--out",
        all_held.to_str().unwrap(),
        "--heldout-percent",
        "100",
    ]);
    let m: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(all_held.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(m["train"], 0);

    // Bad percent is refused, not clamped silently.
    fails(&[
        "digest",
        exp2.to_str().unwrap(),
        "--out",
        tmp.path().join("bad").to_str().unwrap(),
        "--heldout-percent",
        "101",
    ]);
}
