# MYCELIUM — Threat Model

Status: Phase 0 (verifier). This document grows with the code.

---

## 1. What MYCELIUM is

A growth layer: it turns an organism's verified interaction ledger into
small, certified adapters, trials them, grafts them atomically, and can
roll them back or share them without sharing data.

Phase 0 ships only the **offline verifier**: given a certificate, an
artifact directory, and a public key, it checks that the bytes and the
signature match.

---

## 2. Assets

| Asset | Why it matters |
|---|---|
| Base model weights | the organism's existing capability |
| Adapter weights | the new capability being grafted |
| Training data / lineage root | privacy and provenance |
| Certificates and trial reports | the proof a stranger checks |
| Signing keys | the root of every trust decision |
| The organism's ledger | the source of experience |
| The graft state | which adapter is live, and whether it can roll back |

---

## 3. Adversaries

| Adversary | Goal | Phase 0 answer | Later answer |
|---|---|---|---|
| Artifact tamperer | change weights after certification | root mismatch fails | same |
| Certificate forger | sign a false claim | signature fails without the key | same |
| Key thief | sign as the producer | out of scope for the verifier; key custody is a deployment problem | Secure Enclave / Ed25519 custody |
| Poisoned experience | inject a backdoor | not checked in Phase 0 | curated split + adversarial suite + canary |
| Malicious adapter | escalate capability | not checked in Phase 0 | trial gate + caps + treaty scope |
| Data exfiltrator | recover training data from an adapter | not checked in Phase 0 | lineage roots, `flow`, DP option |
| Operator | hide a regression | not checked in Phase 0 | witnessed trial + signed report |
| Peer | poison a shared adapter | not checked in Phase 0 | mutual witnessing + local trial before graft |
| Rollback abuser | restore a vulnerable version | not checked in Phase 0 | signed rollback + policy pin |
| Overfitting | memorize a user | not checked in Phase 0 | held-out + canary + DP option |

---

## 4. Trust boundaries

```
producer ──signs──▶ certificate ──verify──▶ consumer
    │                                         │
    └──artifact dir──hash─────────────────────┘
```

- The **producer** controls the artifact and the certificate.
- The **consumer** trusts only the public key and the verifier.
- The **verifier** must be small, reproducible, and independently built.
- The **key** is the root of trust. If the key is compromised, every
  certificate from that producer is suspect.

Phase 0 deliberately does not trust the certificate's `signer` field when
`--pubkey` is supplied. Passing `--pubkey` pins the expected producer.

---

## 5. What the certificate proves

Phase 0:

1. The canonical bytes of the certificate match the signature.
2. The artifact directory hashes to the declared `weights_root`.
3. A flipped byte, an extra file, a missing shard, or a swapped key
   fails.

Later phases add:

4. The training data root matches the recorded dataset.
5. The training run was deterministic and reproducible.
6. The trial suite passed, with zero regressions.
7. The graft is reversible.
8. The adapter can be exactly unlearned (or the receipt says
   approximate).

---

## 6. What the certificate does not prove

- That the adapter is good.
- That it generalizes beyond the trial suite.
- That the training data was representative.
- That the base model is safe.
- That a shared adapter is free of a poisoned contribution.
- That the producer's key was not stolen.

Every certificate must state these limits. A proof that overclaims is
worse than no proof.

---

## 7. Exact vs approximate

| Claim | Meaning | Required evidence |
|---|---|---|
| `exact` | the adapter is bit-identical to one trained without the example | reversible chain + replay root |
| `certified` | the data was crypto-shredded and decryption fails | key destruction + decrypt-failure proof |
| `approximate` | influence was reduced, not eliminated | DP budget + empirical canary |
| `none` | no deletion claim | — |

The verifier must never upgrade a claim. If the evidence is missing, the
claim is `none`.

---

## 8. Residual risks (Phase 0)

- **Key custody.** A dev keypair on disk is not a security boundary.
  Production must use hardware-backed keys or an external signer.
- **Verifier supply chain.** The verifier itself must be built
  reproducibly and distributed with a signed release.
- **Canonicalization drift.** Signatures are over canonical JSON. Any
  change to the canonicalizer is a breaking change and must be versioned.
- **Path handling.** Symlinks are refused; future phases must also
  defend against hardlinks, case-folding collisions, and Unicode path
  tricks.
- **Large artifacts.** Phase 0 reads whole files; later phases must
  stream and bound memory.

---

## 9. Non-goals

- Proving the absence of all side channels.
- Protecting against a compromised OS or hypervisor.
- Protecting against coercion of the operator.
- Deleting data outside the training pipeline (backups, logs, caches).
