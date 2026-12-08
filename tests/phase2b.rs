use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_mycelium")
}

fn coyote() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("COYOTE_APPLE") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let default = PathBuf::from("/Users/adamclark/coyote-apple/target/release/coyote-apple");
    if default.is_file() {
        return Some(default);
    }
    None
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

fn grow(data: &Path, out: &Path, rank: &str) {
    ok(&[
        "grow",
        data.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--dim",
        "256",
        "--rank",
        rank,
        "--epochs",
        "80",
        "--batch",
        "8",
        "--seed",
        "7",
    ]);
}

fn export(adapter: &Path, out: &Path) {
    ok(&[
        "export",
        adapter.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--probe-prompt",
        "question about alpha number 0",
        "--probe-match",
        "alpha answer number 0",
        "--probe-other",
        "bravo answer number 0",
    ]);
}

#[test]
fn export_emits_a_checkable_coyote_model() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    dataset(&data);
    let adapter = tmp.path().join("adapter");
    grow(&data, &adapter, "32");

    let ex = tmp.path().join("export");
    export(&adapter, &ex);

    for f in [
        "model.cy",
        "weights.safetensors",
        "probe.safetensors",
        "probe.json",
    ] {
        assert!(ex.join(f).is_file(), "missing {f}");
    }

    let probe: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(ex.join("probe.json")).unwrap()).unwrap();
    assert_eq!(probe["expected_argmax"], 0, "the true match must rank first");
    assert_eq!(probe["candidates"], 64);

    let cy = fs::read_to_string(ex.join("model.cy")).unwrap();
    assert!(cy.contains("decide("));
    assert!(cy.contains("argmax"));
    assert!(cy.contains("f16[256, 32]"));

    // If the toolchain is present, the real gate must pass.
    if coyote().is_none() {
        eprintln!("skipping coyote-apple run: binary not found");
        return;
    }
    let out = ok(&["parity", ex.to_str().unwrap()]);
    assert!(out.contains("check:  ok"), "{out}");
    assert!(out.contains("parity: ok"), "{out}");
}

#[test]
fn parity_rejects_a_wrong_expectation() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    dataset(&data);
    let adapter = tmp.path().join("adapter");
    grow(&data, &adapter, "32");
    let ex = tmp.path().join("export");
    export(&adapter, &ex);

    if coyote().is_none() {
        eprintln!("skipping coyote-apple run: binary not found");
        return;
    }

    // Rewrite the expectation; the toolchain still says 0, so the gate
    // must fail rather than rubber-stamp the file.
    let mut probe: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(ex.join("probe.json")).unwrap()).unwrap();
    probe["expected_argmax"] = json!(1);
    fs::write(
        ex.join("probe.json"),
        serde_json::to_string_pretty(&probe).unwrap(),
    )
    .unwrap();
    fails(&["parity", ex.to_str().unwrap()]);
}

#[test]
fn export_refuses_a_rank_the_language_cannot_express() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("dataset");
    dataset(&data);
    let adapter = tmp.path().join("adapter");
    grow(&data, &adapter, "16");
    fails(&[
        "export",
        adapter.to_str().unwrap(),
        "--out",
        tmp.path().join("export").to_str().unwrap(),
    ]);
}
