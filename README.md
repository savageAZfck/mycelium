# MYCELIUM

**On-device continual learning for sovereign organisms.**
Your AI grows on your silicon — and can prove it.

MYCELIUM turns an organism's own verified interaction ledger into small,
certified adapters: trained on-device, evaluated against a regression
suite, grafted atomically, and reversible if they regress. Adapters can
be shared across a mesh as signed artifacts, never as raw data.

Full plan: [MEGAPLAN.md](MEGAPLAN.md).

## Phase 0 (this crate)

The first deliverable is the **offline verifier** and the artifact
schemas. Nothing here trains a model yet. It answers one question:

> Given an adapter certificate, its artifact directory, and a public key,
> can a stranger verify it without trusting the producer?

### Build

```sh
cargo build --release
```

### Use

```sh
# make a dev keypair (do not use for production)
./target/release/mycelium keygen --out key.json

# compute the root of an artifact directory
./target/release/mycelium root adapter/

# sign a certificate (removes any existing signature first)
./target/release/mycelium sign adapter/cert.json --key key.json

# verify offline: signature + artifact root
./target/release/mycelium verify adapter/cert.json \
  --artifact adapter/ --pubkey <hex-public-key>
```

Exit code is `0` only when every check passes.

### What Phase 0 proves

- the certificate's canonical bytes match the signature
- the artifact directory hashes to the declared `weights_root`
- a flipped byte, an extra file, a missing shard, or a swapped key fails

### What Phase 0 does not prove

- that the adapter is good, safe, or generalizes
- that the base model is safe
- that the training data was representative

Those are later phases. The certificate must say so.

## Layout

```
spec/        JSON schemas for adapter, trial, graft
src/         verifier, canonical JSON, directory root
docs/        threat model
suites/      regression / adversarial / canary cases (Phase 3)
receipts/    certificates and proofs
```

## License

Same terms as the rest of the sovereign stack: read, audit, modify, and
redistribute non-commercially; commercial use requires written consent.
