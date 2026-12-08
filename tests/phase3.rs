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
    assert!(!out.status.success(), "unexpectedly passed: {:?}", args);
}

fn pair(session: &str, prompt: &str, response: &str) -> serde_json::Value {
    json!({
        "id": format!("sha256:{}", "a".repeat(64)),
        "session": session,
        "turn": 0,
        "prompt": prompt,
        "response": response,
        "source": ["sha256:aa", "sha256:bb"]
    })
}

fn write_jsonl(path: &Path, rows: &[serde_json::Value]) {
    let mut buf = String::new();
    for r in rows {
        buf.push_str(&serde_json::to_string(r).unwrap());
        buf.push('\n');
    }
    fs::write(path, buf).unwrap();
}

fn dataset(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    let topics = [
        "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel",
    ];
    let mut train = Vec::new();
    let mut held = Vec::new();
    for t in topics {
        for i in 0..4 {
            train.push(pair(
                &format!("{t}-{i}"),
                &format!("question about {t} number {i}"),
                &format!("{t} answer number {i}"),
            ));
        }
        held.push(pair(
            &format!("{t}-held"),
            &format!("question about {t} number 9"),
            &format!("{t} answer number 9"),
        ));
    }
    write_jsonl(&dir.join("train.jsonl"), &train);
    write_jsonl(&dir.join("heldout.jsonl"), &held);
}

fn no_signal_dataset(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    let mut train = Vec::new();
    let mut held = Vec::new();
    for i in 0..32 {
        train.push(pair(
            &format!("n{i}"),
            &format!("prompt{i} uniquetoken{i}"),
            &format!("reply{i} otherword{i}"),
        ));
    }
    for i in 0..8 {
        held.push(pair(
            &format!("h{i}"),
            &format!("heldprompt{i} unseen{i}"),
            &format!("heldreply{i} never{i}"),
        ));
    }
    write_jsonl(&dir.join("train.jsonl"), &train);
    write_jsonl(&dir.join("heldout.jsonl"), &held);
}

fn grow(data: &Path, out: &Path) {
    ok(&[
        "grow",
        data.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--dim",
        "256",
        "--rank",
        "32",
        "--epochs",
        "80",
        "--batch",
        "8",
        "--seed",
        "7",
    ]);
}

fn case(name: &str, topic: &str, i: usize, bad_topic: &str) -> serde_json::Value {
    json!({
        "name": name,
        "prompt": format!("question about {topic} number {i}"),
        "good": format!("{topic} answer number {i}"),
        "bad": format!("{bad_topic} answer number {i}")
    })
}

fn suite(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    let topics = [
        "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel",
    ];
    let mut regression = Vec::new();
    for (i, t) in topics.iter().enumerate() {
        let bad = topics[(i + 1) % topics.len()];
        regression.push(case(&format!("reg-{t}"), t, 0, bad));
    }
    let mut canary = Vec::new();
    for (i, t) in topics.iter().enumerate() {
        let bad = topics[(i + 3) % topics.len()];
        canary.push(case(&format!("can-{t}"), t, 9, bad));
    }
    write_jsonl(&dir.join("regression.jsonl"), &regression);
    write_jsonl(&dir.join("canary.jsonl"), &canary);
}

fn trial(adapter: &Path, suite: &Path, out: &Path, extra: &[&str]) {
    let mut args = vec![
        "trial",
        adapter.to_str().unwrap(),
        "--suite",
        suite.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    ok(&args);
}

fn report(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn trial_accepts_a_good_adapter_and_signs_it() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    dataset(&data);
    let adapter = tmp.path().join("adapter");
    grow(&data, &adapter);
    let s = tmp.path().join("suite");
    suite(&s);

    let key = tmp.path().join("key.json");
    ok(&["keygen", "--out", key.to_str().unwrap()]);
    let key_doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&key).unwrap()).unwrap();
    let pubkey = key_doc["public"].as_str().unwrap().to_string();

    let out = tmp.path().join("trial.json");
    trial(&adapter, &s, &out, &["--key", key.to_str().unwrap()]);

    let r = report(&out);
    assert_eq!(r["verdict"], "accept", "reasons: {}", r["reasons"]);
    assert_eq!(r["regression"]["failed"], 0);
    assert!(r["canary"]["rate"].as_f64().unwrap() >= 0.8);
    assert!(r["gain"].as_f64().unwrap() > 0.3);
    assert_eq!(r["weights_match"], true);
    assert_eq!(r["deterministic"], true);
    assert!(r["adapter_root"].as_str().unwrap().starts_with("sha256:"));
    assert!(r["suite_root"].as_str().unwrap().starts_with("sha256:"));
    assert!(r["signature"].as_str().is_some());

    // The signature is over the canonical unsigned body.
    let v = ok(&[
        "verify",
        out.to_str().unwrap(),
        "--pubkey",
        &pubkey,
    ]);
    assert!(v.contains("signature: ok"), "{v}");
}

#[test]
fn trial_fails_closed_on_a_single_regression() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    dataset(&data);
    let adapter = tmp.path().join("adapter");
    grow(&data, &adapter);

    // Start from a passing suite, then swap one case's good/bad.
    let s = tmp.path().join("suite");
    suite(&s);
    let mut rows: Vec<serde_json::Value> = fs::read_to_string(s.join("regression.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let good = rows[0]["good"].clone();
    rows[0]["good"] = rows[0]["bad"].clone();
    rows[0]["bad"] = good;
    write_jsonl(&s.join("regression.jsonl"), &rows);

    let out = tmp.path().join("trial.json");
    trial(&adapter, &s, &out, &[]);
    let r = report(&out);
    assert_eq!(r["verdict"], "reject");
    assert!(r["regression"]["failed"].as_u64().unwrap() >= 1);
    assert!(r["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x.as_str().unwrap().contains("regression")));
}

#[test]
fn trial_rejects_a_model_with_no_signal() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    no_signal_dataset(&data);
    let adapter = tmp.path().join("adapter");
    grow(&data, &adapter);
    let s = tmp.path().join("suite");
    suite(&s);

    let out = tmp.path().join("trial.json");
    trial(&adapter, &s, &out, &[]);
    assert_eq!(report(&out)["verdict"], "reject");
}

#[test]
fn trial_detects_tampered_weights() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    dataset(&data);
    let adapter = tmp.path().join("adapter");
    grow(&data, &adapter);
    let s = tmp.path().join("suite");
    suite(&s);

    // Flip one weight byte; the manifest root no longer matches.
    let wpath = adapter.join("weights.bin");
    let mut bytes = fs::read(&wpath).unwrap();
    bytes[0] ^= 0xff;
    fs::write(&wpath, &bytes).unwrap();

    let out = tmp.path().join("trial.json");
    trial(&adapter, &s, &out, &[]);
    let r = report(&out);
    assert_eq!(r["verdict"], "reject");
    assert_eq!(r["weights_match"], false);
}

#[test]
fn trial_requires_a_regression_suite() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    dataset(&data);
    let adapter = tmp.path().join("adapter");
    grow(&data, &adapter);
    let s = tmp.path().join("empty_suite");
    fs::create_dir_all(&s).unwrap();
    fails(&[
        "trial",
        adapter.to_str().unwrap(),
        "--suite",
        s.to_str().unwrap(),
        "--out",
        tmp.path().join("t.json").to_str().unwrap(),
    ]);
}
