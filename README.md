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
| 2+ — grow, trial, graft, share | planned | — |

Nothing here trains a model yet. The verifier and the data path come
first because a growth layer that cannot be checked, or that cannot
reproduce its own dataset, is worse than no growth layer at all.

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

## What the proofs cover

**Phase 0 proves:** the certificate's canonical bytes match its Ed25519
signature; the artifact directory hashes to the declared `weights_root`;
a pinned key must match the certificate's declared signer; a flipped
byte, an extra file, a missing shard, or a swapped key fails.

**Phase 1 proves:** a dataset is reproducible from a ledger and a seed;
train and held-out never share an example; a changed ledger changes the
root.

**Neither proves:** that an adapter is good, safe, or generalizes; that
the base model is safe; that the data was representative. Later phases
add those claims, and every certificate must state what it does not
prove.

## Layout

```
spec/        JSON schemas: adapter, trial, graft, ledger, pairs, dataset
src/         verifier, canonical JSON, directory root, forage, digest
docs/        threat model
tests/       end-to-end verifier and data-path tests
receipts/    per-phase evidence
```

## License

Same terms as the rest of the sovereign stack: read, audit, modify, and
redistribute non-commercially; commercial use requires written consent.
