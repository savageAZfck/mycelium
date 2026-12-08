# Phase 3 — Receipt

Status: **complete** · 2026-12-07

## Deliverable

`trial`: the fail-closed gate between a grown adapter and a graft. It
evaluates a pairwise suite, re-hashes the artifact, checks the
manifest's claims, writes a report, and signs it when given a key.

## What was built

| Path | Purpose |
|---|---|
| `src/main.rs` | `trial`, `Adapter`, case evaluation, RFC 3339 time, signing helpers |
| `spec/trial.schema.json` | revised to match what the model can prove |
| `tests/phase3.rs` | accept, fail-closed, no-signal, tamper, missing suite |

## Gates

| Gate | Rule |
|---|---|
| regression | 100% of `regression.jsonl`; one failure rejects |
| canary | pairwise rate ≥ `--min-gain` (default 0.8) |
| gain | canary rate − 0.5 (pairwise chance) |
| parity | manifest parity ≥ 0.995 |
| determinism | manifest must claim it |
| weights | recomputed `weights.bin` + `meta.json` root must match the manifest |
| signature | optional Ed25519 over the canonical unsigned body |

A case passes when `score(prompt, good) > score(prompt, bad)`.

## Acceptance evidence

Command:

```sh
cargo test --release
```

Result: **18 passed, 0 failed** (3 + 3 + 4 + 3 + 5)

Phase 3 tests:

1. `trial_accepts_a_good_adapter_and_signs_it`
   - verdict `accept`, zero regression failures, canary ≥ 0.8
   - `weights_match` and `deterministic` true
   - signed report verifies with `mycelium verify --pubkey`
2. `trial_fails_closed_on_a_single_regression`
   - one swapped good/bad case rejects the whole adapter
3. `trial_rejects_a_model_with_no_signal`
   - a model trained on unrelated tokens is rejected
4. `trial_detects_tampered_weights`
   - one flipped byte sets `weights_match: false` and rejects
5. `trial_requires_a_regression_suite`
   - a missing suite is an error, not a silent pass

## What Phase 3 proves

- An adapter is accepted only when every gate passes.
- One regression failure is sufficient to reject.
- A tampered artifact cannot pass, even if its scores are unchanged.
- The verdict and its reasons are signed and independently checkable.

## What it does not prove

- that the suite is complete or representative
- that passing the suite implies safety in the world
- that the adapter cannot leak training data
- that the graft is reversible (Phase 4)

## Known gaps carried into Phase 4

- The suite is hand-authored; no suite generator yet.
- Pairwise cases only; no multi-class or generative evaluation.
- No adversarial/backdoor suite yet.
- The report is signed but not yet chained into a witness log.

## Next

Phase 4 — certificate and verifier: bind the adapter, dataset, trial,
and toolchain into one signed certificate that `verify` re-derives
offline. Then Phase 5 — graft and rollback.
