# MYCELIUM

**On-device continual learning for sovereign organisms.**
Your AI grows on your silicon — and can prove it.

MYCELIUM turns an organism's own verified interaction ledger into small,
certified adapters: trained on-device, evaluated against a regression
suite, grafted atomically, and reversible if they regress. Adapters can
be shared across a mesh as signed artifacts, never as raw data.

Full plan: [MEGAPLAN.md](MEGAPLAN.md).

## What works today

| Phase | Status | Command |
|---|---|---|
| 0 — offline verifier | done | `keygen`, `root`, `sign`, `verify` |
| 1 — forage + digest | done | `forage`, `digest` |
| 2a — reference trainer | done | `grow`, `score` |
| 2b — coyote-apple export | done | `export`, `parity` |
| 2c — ANE backend | planned | — |
| 3 — trial gate | done | `trial` |
| 4+ — certificate, graft, share | planned | — |

The verifier and the data path came first because a growth layer that
cannot be checked, or that cannot reproduce its own dataset, is worse
than no growth layer at all.

### Build

```sh
cargo build --release
```

### Verify an adapter offline

```sh
./target/release/mycelium keygen --out key.json
./target/release/mycelium root adapter/
./target/release/mycelium sign adapter/cert.json --key key.json
./target/release/mycelium verify adapter/cert.json \
  --artifact adapter/ --pubkey <hex-public-key>
```

Exit code is `0` only when every check passes.

### Turn a ledger into a reproducible dataset

```sh
# ledger.jsonl: one JSON object per line (see spec/ledger.schema.json)
./target/release/mycelium forage ledger.jsonl --out experience/
./target/release/mycelium digest experience/ --out dataset/ \
  --seed 7 --heldout-percent 20
```

`forage` pairs each user turn with the next assistant turn, drops
slash/bang commands and refusals, and records provenance back to the two
ledger lines. `digest` normalizes and dedupes prompts, assigns a stable
held-out split by hash, and writes a manifest with `content_root`.

The same ledger and seed always produce the same `content_root`.

### Grow and score an adapter

```sh
./target/release/mycelium grow dataset/ --out adapter/ \
  --dim 256 --rank 32 --epochs 20 --batch 32 --seed 7
./target/release/mycelium score adapter/ \
  --prompt "how do I reset my password?" \
  --response "open settings, then security"
```

`grow` trains a low-rank retrieval head over hashed token features with
an InfoNCE objective, then writes `weights.bin`, `meta.json`, and a
manifest with `weights_root`, `dataset_root`, held-out top-1, and a
parity check. Same data + seed + hyperparameters → same root.

This is the Phase 2a reference kernel. Phase 2b emits the same head as a
real `coyote-apple` program; the artifact format stays the same.

### Export to coyote-apple and check parity

```sh
./target/release/mycelium export adapter/ --out port/ \
  --probe-prompt "how do I reset my password?" \
  --probe-match  "open settings, then security" \
  --probe-other  "the warranty is one year"

./target/release/mycelium parity port/
```

`export` writes:

- `weights.safetensors` — the trained head (`E`) plus an identity (`I`)
- `probe.safetensors` — the prompt, the true match, a decoy, and fillers
- `model.cy` — a `coyote-apple` program using `decide` + `argmax`
- `probe.json` — the reference ranking

`parity` runs `coyote-apple check` and `coyote-apple run --cpu`, then
requires the toolchain's `argmax` to equal the reference `argmax`. A
wrong expectation fails; it does not rubber-stamp the file.

Set `COYOTE_APPLE` to the binary path if it is not on `PATH` or at the
default checkout location.

### Trial gate

```sh
./target/release/mycelium trial adapter/ --suite suite/ --out trial.json \
  --min-gain 0.8 --key key.json
```

A suite is two JSONL files of `{name, prompt, good, bad}` cases:

- `regression.jsonl` — must pass **100%**; one failure rejects.
- `canary.jsonl` — held-out cases; pass rate must reach `--min-gain`.

`trial` also re-hashes the adapter, checks the manifest's parity and
determinism claims, and writes a signed `trial.json` with a verdict and
the reasons for it. Fail closed: any failed gate means `reject`.

## What the proofs cover

**Phase 0 proves:** the certificate's canonical bytes match its Ed25519
signature; the artifact directory hashes to the declared `weights_root`;
a pinned key must match the certificate's declared signer; a flipped
byte, an extra file, a missing shard, or a swapped key fails.

**Phase 1 proves:** a dataset is reproducible from a ledger and a seed;
train and held-out never share an example; a changed ledger changes the
root.

**Phase 2a proves:** training is deterministic and content-addressed;
the head learns a real signal on held-out data and stays near chance
when there is no signal; batched and single-example scoring agree.

**Phase 2b proves:** the trained head compiles as a `coyote-apple`
program and its ranking on the probe matches the Rust reference exactly.
It does not prove ANE execution; that is Phase 2c.

**Phase 3 proves:** an adapter either clears every gate — 100% of the
regression suite, the canary gain threshold, parity, determinism, and a
matching weights root — or it is rejected with reasons. A single
regression failure is enough to reject.

**None of these prove:** that an adapter is good, safe, or generalizes
beyond its split; that the base model is safe; that the data was
representative. Later phases add those claims, and every certificate
must state what it does not prove.

## Layout

```
spec/        JSON schemas: adapter, trial, graft, ledger, pairs, dataset, grow, probe
src/         verifier, roots, forage, digest, grow, export, parity, trial
docs/        threat model
tests/       verifier, data path, trainer, toolchain parity, trial gate
receipts/    per-phase evidence
```

## License

MIT. See [LICENSE](LICENSE). The `coyote-apple` toolchain this crate
targets keeps its own source-available license; this crate is
independent tooling.
