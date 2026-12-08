# Phase 2a — Receipt

Status: **complete** · 2026-12-07

## Deliverable

`grow` and `score`: a deterministic retrieval head trained from the
digested dataset, with a held-out metric, a parity check, and a
content-addressed adapter artifact.

This is **Phase 2a**, the reference kernel. **Phase 2b** ports the same
math to a `coyote-apple` `gpu fn` once the data-feed interface is fixed.
The artifact format does not change across that port.

## What was built

| Path | Purpose |
|---|---|
| `src/main.rs` | `grow`, `score`, feature hashing, InfoNCE, Adam |
| `spec/grow.schema.json` | grown-adapter manifest |
| `tests/phase2.rs` | learning, no-signal control, determinism, scoring |

## The model

- **Features:** signed FNV-1a hashing of lowercased alphanumeric tokens,
  L2-normalized. No tokenizer file, no vocabulary, no pretrained
  embeddings.
- **Head:** a low-rank bilinear score `score(p, r) = (p·E)·(r·E) / √rank`,
  with `E` of shape `dim × rank` (default `256 × 32`).
- **Objective:** InfoNCE over in-batch negatives.
- **Optimizer:** Adam, fixed iteration order, deterministic seeded
  shuffle, f32 accumulation.
- **Artifact:** `weights.bin` (f32 LE, row-major), `meta.json`,
  `manifest.json` with `weights_root` and `dataset_root`.

## Acceptance evidence

Command:

```sh
cargo test --release
```

Result: **10 passed, 0 failed** (3 Phase 0, 3 Phase 1, 4 Phase 2)

Phase 2 tests:

1. `grow_learns_and_is_deterministic`
   - train top-1 ≥ 0.9
   - held-out top-1 ≥ 0.75 against a 0.125 chance baseline
   - two runs produce identical `weights_root` and byte-identical weights
   - parity ≥ 0.999
2. `grow_without_signal_stays_near_chance`
   - prompts and responses share no token; held-out stays near chance
   - a model that "learns" this would be cheating
3. `score_follows_the_learned_match_and_roots_move_with_data`
   - the matching response outscores a mismatched one
   - changing one training response changes `weights_root`
4. `grow_rejects_bad_arguments`
   - `--batch 1` and `--dim 0` fail

Manual run on the eight-topic fixture:

```
train top1:   1.0000
heldout top1: 1.0000 (chance 0.1250)
parity:       1.000000 (max delta 0.000e0)
weights:      sha256:a06a05a10dbf4dce0018701ac6cdedf52fd2e67ea97a8293d7def7c594db96c0

score(alpha prompt, alpha response) = 17.643759
score(alpha prompt, bravo response) =  7.631894
```

## What Phase 2a proves

- Training is deterministic: same data + seed + hyperparameters → same
  weights root.
- The head learns a real signal (held-out top-1 far above chance) and
  does not manufacture one when none exists.
- Batched and single-example scoring agree exactly (`parity = 1.0`).
- The artifact is content-addressed and bound to its dataset root.

## What it does not prove

- that the head generalizes beyond the held-out split
- that the dataset is representative or unbiased
- that the adapter is safe, or that it cannot leak training data
- that the update is reversible or exactly unlearnable
- CPU/accelerator parity (there is no accelerator path yet)

## Known gaps carried into Phase 2b / 3

- The kernel is a Rust reference, not a `gpu fn`.
- `dim × rank` must land on the ANE skeleton table before the port
  (256 × 32 does; 128 × 16 does not).
- No safetensors export yet; `weights.bin` is a plain f32 buffer.
- The adapter is not signed; Phase 4 signs it.
- The trial gate does not exist yet; Phase 3 builds it.

## Next

Phase 2b — emit a `.cy` model over the same weights, compile it with
`coyote-apple check`, and compare its scores to the reference. Then
Phase 3 — the trial gate.
