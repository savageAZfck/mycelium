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

fn pair(session: &str, turn: i64, prompt: &str, response: &str) -> serde_json::Value {
    let id = format!("sha256:{}", format!("{session}{turn}").repeat(8).chars().take(64).collect::<String>());
    json!({
        "id": id,
        "session": session,
        "turn": turn,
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

/// Eight topics, four training examples each, one held-out example each.
fn learnable_dataset(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    let topics = [
        "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel",
    ];
    let mut train = Vec::new();
    let mut held = Vec::new();
    for topic in topics {
        for i in 0..4 {
            train.push(pair(
                &format!("{topic}-{i}"),
                0,
                &format!("question about {topic} number {i}"),
                &format!("{topic} answer number {i}"),
            ));
        }
        held.push(pair(
            &format!("{topic}-held"),
            0,
            &format!("question about {topic} number 9"),
            &format!("{topic} answer number 9"),
        ));
    }
    write_jsonl(&dir.join("train.jsonl"), &train);
    write_jsonl(&dir.join("heldout.jsonl"), &held);
}

/// Prompts and responses share no token, so nothing is learnable.
fn no_signal_dataset(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    let mut train = Vec::new();
    let mut held = Vec::new();
    for i in 0..32 {
        train.push(pair(
            &format!("n{i}"),
            0,
            &format!("prompt{i} uniquetoken{i}"),
            &format!("reply{i} otherword{i}"),
        ));
    }
    for i in 0..8 {
        held.push(pair(
            &format!("h{i}"),
            0,
            &format!("heldprompt{i} unseen{i}"),
            &format!("heldreply{i} never{i}"),
        ));
    }
    write_jsonl(&dir.join("train.jsonl"), &train);
    write_jsonl(&dir.join("heldout.jsonl"), &held);
}

fn manifest(dir: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(dir.join("manifest.json")).unwrap()).unwrap()
}

fn grow(data: &Path, out: &Path, extra: &[&str]) {
    let mut args = vec![
        "grow",
        data.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--dim",
        "128",
        "--rank",
        "16",
        "--epochs",
        "80",
        "--batch",
        "8",
        "--seed",
        "7",
    ];
    args.extend_from_slice(extra);
    ok(&args);
}

#[test]
fn grow_learns_and_is_deterministic() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    learnable_dataset(&data);

    let a = tmp.path().join("a");
    let b = tmp.path().join("b");
    grow(&data, &a, &[]);
    grow(&data, &b, &[]);

    let ma = manifest(&a);
    let mb = manifest(&b);
    assert_eq!(ma["weights_root"], mb["weights_root"]);
    assert_eq!(
        fs::read(a.join("weights.bin")).unwrap(),
        fs::read(b.join("weights.bin")).unwrap()
    );

    let held = ma["metrics"]["heldout_top1"].as_f64().unwrap();
    let train = ma["metrics"]["train_top1"].as_f64().unwrap();
    let chance = ma["metrics"]["heldout_baseline"].as_f64().unwrap();
    assert!(train >= 0.9, "train top1 {train} too low");
    assert!(
        held >= 0.75,
        "heldout top1 {held} not above chance {chance}"
    );
    assert!(ma["parity"].as_f64().unwrap() >= 0.999);
    assert!(ma["weights_root"].as_str().unwrap().starts_with("sha256:"));
}

#[test]
fn grow_without_signal_stays_near_chance() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    no_signal_dataset(&data);
    let out = tmp.path().join("adapter");
    grow(&data, &out, &[]);

    let m = manifest(&out);
    let held = m["metrics"]["heldout_top1"].as_f64().unwrap();
    let chance = m["metrics"]["heldout_baseline"].as_f64().unwrap();
    assert!(
        held <= chance + 0.3,
        "no-signal heldout {held} vs chance {chance}: model is cheating"
    );
}

#[test]
fn score_follows_the_learned_match_and_roots_move_with_data() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    learnable_dataset(&data);
    let adapter = tmp.path().join("adapter");
    grow(&data, &adapter, &[]);

    let good = ok(&[
        "score",
        adapter.to_str().unwrap(),
        "--prompt",
        "question about alpha number 0",
        "--response",
        "alpha answer number 0",
    ]);
    let bad = ok(&[
        "score",
        adapter.to_str().unwrap(),
        "--prompt",
        "question about alpha number 0",
        "--response",
        "bravo answer number 0",
    ]);
    let good: f64 = good.trim().parse().unwrap();
    let bad: f64 = bad.trim().parse().unwrap();
    assert!(good > bad, "matching {good} did not beat mismatched {bad}");

    // Change one training response; the weights root must move.
    let before = manifest(&adapter)["weights_root"].as_str().unwrap().to_string();
    let mut rows: Vec<serde_json::Value> = fs::read_to_string(data.join("train.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    rows[0]["response"] = json!("alpha changed answer number 0");
    write_jsonl(&data.join("train.jsonl"), &rows);

    let adapter2 = tmp.path().join("adapter2");
    grow(&data, &adapter2, &[]);
    let after = manifest(&adapter2)["weights_root"].as_str().unwrap().to_string();
    assert_ne!(before, after);
}

#[test]
fn grow_rejects_bad_arguments() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    learnable_dataset(&data);
    fails(&[
        "grow",
        data.to_str().unwrap(),
        "--out",
        tmp.path().join("x").to_str().unwrap(),
        "--batch",
        "1",
    ]);
    fails(&[
        "grow",
        data.to_str().unwrap(),
        "--out",
        tmp.path().join("y").to_str().unwrap(),
        "--dim",
        "0",
    ]);
}
