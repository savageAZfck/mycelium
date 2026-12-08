# Phase 1 — Receipt

Status: **complete** · 2026-12-07

## Deliverable

`forage` and `digest`: a verified interaction ledger becomes a
reproducible train/held-out dataset with a stable content root.

## What was built

| Path | Purpose |
|---|---|
| `src/main.rs` | `forage`, `digest`, stable split, canonical roots |
| `spec/ledger.schema.json` | one turn of an interaction ledger |
| `spec/pairs.schema.json` | prompt/response pair with provenance |
| `spec/dataset.schema.json` | dataset manifest |
| `tests/phase1.rs` | filtering, determinism, dedupe, split, extremes |

## Behaviour

**forage**

- groups turns by session, sorts by `turn`
- pairs each `user` turn with the next `assistant` turn
- drops empty turns, slash/bang/system control prompts, and refusals
- writes `pairs.jsonl` (sorted by session, turn) and `manifest.json`
- records each pair's two source hashes
- `pairs_root` hashes `pairs.jsonl`

**digest**

- normalizes prompts (lowercase, collapse whitespace) and dedupes
- assigns held-out by `hash(seed, session, id) % 100 < percent`
- writes `train.jsonl`, `heldout.jsonl`, `manifest.json`
- `content_root` hashes `train.jsonl` then `heldout.jsonl`
- `source_root` hashes the input `pairs.jsonl`
- refuses `--heldout-percent > 100` rather than clamping silently

## Acceptance evidence

Command:

```sh
cargo test --release
```

Result: **6 passed, 0 failed** (3 Phase 0, 3 Phase 1)

Phase 1 tests:

1. `forage_pairs_and_filters`
   - 12 ledger lines → 4 pairs
   - one control pair and one refusal dropped
   - output sorted by (session, turn)
   - every pair has a `sha256:` id and two source hashes
2. `digest_is_deterministic_and_dedupes`
   - two runs produce identical `content_root`, `source_root`, and
     byte-identical files
   - near-duplicate prompt collapses (4 pairs → 3 examples)
   - train and held-out share no id
3. `digest_roots_react_to_change_and_extremes`
   - changing one response changes the root
   - `--heldout-percent 0` puts everything in train
   - `--heldout-percent 100` puts everything in held-out
   - `--heldout-percent 101` fails

## What Phase 1 proves

- A dataset is reproducible from a ledger and a seed.
- Train and held-out are disjoint.
- A changed ledger changes the root.
- Provenance from every example back to two ledger lines is recorded.

## What it does not prove

- that the ledger itself is authentic (that is the witness layer)
- that the filters kept the right examples
- that the dataset is representative or unbiased
- that an adapter trained on it will be good

## Known gaps carried into Phase 2

- No ledger signature check yet; `forage` trusts the file it is given.
- Dedupe is exact after normalization, not semantic.
- Refusal detection is a prefix heuristic and will need a real suite.
- Split is by session hash; family-level split arrives with the trial
  gate.
- Large ledgers are read whole; streaming comes with scale.

## Next

Phase 2 — grow: train a small task head or adapter on-device, export
safetensors, and bind the result to a `modelproof` root.
