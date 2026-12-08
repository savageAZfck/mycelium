# Phase 0 — Receipt

Status: **complete** · 2026-12-07

## Deliverable

The offline verifier and the three artifact schemas. No training yet.

## What was built

| Path | Purpose |
|---|---|
| `src/main.rs` | `keygen`, `root`, `sign`, `verify` |
| `spec/adapter.schema.json` | certified adapter certificate |
| `spec/trial.schema.json` | trial-gate report |
| `spec/graft.schema.json` | atomic graft / rollback record |
| `docs/THREAT_MODEL.md` | assets, adversaries, trust boundaries |
| `tests/phase0.rs` | end-to-end verifier tests |

## Acceptance evidence

Command:

```sh
cargo test --release
```

Result: **3 passed, 0 failed**

1. `phase0_verifies_and_detects_tampering`
   - clean certificate verifies
   - flipped artifact byte fails
   - tampered certificate body fails
   - wrong public key fails
2. `pinned_pubkey_must_match_declared_signer`
   - a certificate whose `signer` label disagrees with the pinned key
     fails, even when the signature itself is valid
3. `root_is_order_independent_and_content_sensitive`
   - the same files in a different creation order hash identically
   - changed content changes the root

Manual CLI run:

```
root      sha256:a269271555aec31e0387a437e10b896d3aea8daea1de116c18ceaee27c1310cc
sign      ok
verify    signature: ok / artifact: ok / verified
tamper    exit=1  artifact root mismatch
schemas   3/3 parse
```

## What Phase 0 proves

- The canonical bytes of a certificate match its Ed25519 signature.
- The artifact directory hashes to the declared `weights_root`.
- A pinned public key must agree with the certificate's declared signer.
- A flipped byte, an extra file, a missing shard, or a swapped key fails.

## What it does not prove

- that an adapter is good, safe, or generalizes
- that the base model is safe
- that the training data was representative
- that the producer's key was not stolen

## Known gaps carried into Phase 1

- The verifier reads whole files; large artifacts need streaming.
- Keys are dev keypairs on disk; production needs hardware-backed custody.
- Canonical JSON is version 0; any change is a breaking format change.
- Path handling refuses symlinks but not yet hardlinks or case-folding
  collisions.

## Next

Phase 1 — forage and digest: turn a ledger into a reproducible dataset
with a stable root.
