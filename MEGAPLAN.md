# MYCELIUM — Mega-Plan

**On-device continual learning for sovereign organisms.**
**Your AI grows on your silicon — and can prove it.**
Status: proposal · 2026-12-07
Built with: `coyote-apple` (core). Optional adapters: the published organs.

---

## 0. Executive summary

The stack has perception, memory, governance, audit, and federation.
It has **no growth**. Every brain is frozen at install time. Bad Apple
can remember a conversation, but it cannot get better at having one.
`dreamcatcher` curates experience into training data; nothing consumes
that data. `manitou` proves which weights are loaded; nothing produces
new ones. `respawn` rolls back state; nothing rolls forward skill.

**MYCELIUM is the growth layer.** It turns an organism's own verified
interaction ledger into small, certified adapters — trained on-device,
evaluated against a regression suite, grafted atomically, and reversible
if they regress. Adapters can be shared across a mesh as signed
artifacts, never as raw data.

The name is the mechanism: a mycelium forages, digests, grows, and
shares nutrients through a network without a center. So does this.

---

## 1. The gap, precisely

| Layer | Exists | Missing |
|---|---|---|
| Silicon | `mil_spec`, `coyote` | — |
| Language | `coyote-lang` | — |
| Organs | 26 crates | — |
| Conformance | `touchstone` | — |
| Organism | Bad Apple | — |
| **Growth** | **—** | **training, certification, grafting, sharing of new capability** |

What the stack can do today:

- record what happened (`sovereign_ledger`, `flight_tape`)
- prove which weights ran (`manitou`)
- curate experience into data (`dreamcatcher`)
- snapshot and roll back (`respawn`)
- verify conformance (`touchstone`)
- govern changes to *code* (`xipe`)

What it cannot do:

- turn experience into a better model
- prove that the new model is better and safe
- apply it atomically
- share the improvement without sharing the data
- unlearn a bad example

That is MYCELIUM.

---

## 2. Why not the other gaps

| Candidate | Why not |
|---|---|
| Private multi-party compute (`enc fn`) | real, but enterprise-first and far from the organism |
| Model foundry (train any model) | too broad; a 4B-from-scratch retrain is the CY4B failure mode |
| Policy compiler | useful, but governance is already the most built layer |
| Agent mesh | `orenda` + `wolakota` + `kola` already cover federation |
| Encrypted inference appliance | narrow; CKKS depth limits |
| **Continual learning** | **the one missing capability that makes the organism alive** |

Continual learning is the difference between a system that *remembers*
and one that *grows*. It is also the only layer that turns the existing
crates into a flywheel: ledger → data → adapter → proof → better agent →
more ledger.

---

## 3. The core insight

Do not retrain the brain. **Grow an adapter.**

A full-model update is expensive, risky, and hard to prove. A small
adapter (LoRA-style low-rank update, or a task head, or a calibrated
classifier) is:

- trainable on-device in minutes
- shippable as a signed artifact
- evaluable against a regression suite
- graftable atomically
- reversible
- shareable without the data

MYCELIUM is a **capability compiler**: experience in, certified adapter
out.

---

## 4. The product

### 4.1 Verbs

```
mycelium forage   --ledger <path> --out experience/
mycelium digest   experience/ --out dataset/        # curate, dedupe, split
mycelium grow     dataset/ --base <model> --out adapter/
mycelium prove    adapter/ --out adapter/cert.json
mycelium trial    adapter/ --suite regression/ --out trial.json
mycelium graft    adapter/ --organism <id>          # atomic, reversible
mycelium share    adapter/ --to <peer>              # consent-gated
mycelium forget   --example <handle>                # exact or certified
mycelium verify   adapter/cert.json
```

### 4.2 The adapter

```json
{
  "kind": "lora",
  "base_model": "sha256:…",
  "rank": 8,
  "targets": ["q_proj", "v_proj"],
  "weights_root": "sha256:…",
  "training": {
    "dataset_root": "sha256:…",
    "examples": 1240,
    "epochs": 3,
    "seed": 7,
    "deterministic": true
  },
  "claims": {
    "parity": 0.999,
    "regression": { "passed": 118, "failed": 0 },
    "noninterference": true,
    "reversible_training": true
  },
  "signature": "…"
}
```

### 4.3 The trial gate

An adapter is applied only if it passes:

1. **Held-out gain** — improves the target capability on unseen examples.
2. **No regression** — does not degrade the organism's existing suite.
3. **Safety** — no new false-allow on the adversarial suite; no secret
   leakage (`flow`).
4. **Parity** — CPU/accelerator agreement (`oracle`).
5. **Provenance** — base model and data roots match (`modelproof`).
6. **Reversibility** — the update can be undone (`respawn`, `revtrain`).

Fail any → the adapter is rejected, and the rejection is witnessed.

### 4.4 The graft

- Copy-on-write: the base model is untouched.
- The adapter is mounted alongside, not merged, until the trial passes.
- Apply atomically; keep the previous adapter for rollback.
- Record `{adapter_root, trial_root, base_root, timestamp}` on the chain.
- Canary: route a small fraction of traffic to the new adapter, watch
  for drift, then promote.

### 4.5 Sharing

- Adapters are signed artifacts, not data.
- A peer accepts an adapter only under a treaty (`wolakota`-style scope).
- The adapter carries its data lineage root, not the data.
- `kola`-style mutual witnessing for the exchange.
- Optional DP noise on the adapter weights for aggregate sharing.

---

## 5. Architecture

```
┌──────────────────────────────────────────────────────────────┐
│ mycelium CLI                                                 │
│  forage · digest · grow · prove · trial · graft · share      │
├──────────────────────────────────────────────────────────────┤
│ experience        ledger → pairs → curated dataset           │
│  dedupe · filter · split by family · provenance root          │
├──────────────────────────────────────────────────────────────┤
│ grow              on-device adapter training                 │
│  gpu fn (Metal) · grad/adam · deterministic seed              │
├──────────────────────────────────────────────────────────────┤
│ prove             modelproof · certify · oracle · flow · dp  │
├──────────────────────────────────────────────────────────────┤
│ trial             held-out gain · regression · adversarial   │
├──────────────────────────────────────────────────────────────┤
│ graft             atomic mount · canary · rollback           │
├──────────────────────────────────────────────────────────────┤
│ share             signed adapter · treaty scope · witness    │
├──────────────────────────────────────────────────────────────┤
│ substrate         CPU · Metal · ANE · reversible             │
└──────────────────────────────────────────────────────────────┘
```

### 5.1 Repo layout

```
mycelium/
  spec/
    adapter.schema.json
    trial.schema.json
    graft.schema.json
  src/
    forage.cy          # ledger → experience
    digest.cy          # curate, split, root
    grow.cy            # adapter training
    prove.cy           # certificate
    trial.cy           # gates
    graft.cy           # atomic apply / rollback
    share.cy           # treaty-scoped exchange
  suites/
    regression/        # must-not-break cases
    adversarial/       # safety cases
    canary/            # held-out gain cases
  models/
    base.json
  receipts/
  docs/
  MEGAPLAN.md
```

### 5.2 What is trained

Start narrow and honest:

- **v1:** a task head or a low-rank adapter on a small classifier/encoder
  (≤ 50M params). Trainable in minutes on a Mac.
- **v2:** LoRA on a 0.5B–4B decoder, trained on-device with Metal.
- **v3:** adapter composition (multiple capabilities), with conflict
  detection.

Do not start with a 4B full fine-tune. That is how CY4B died.

### 5.3 What is proven — and what is not

Proven:

- the adapter weights match the signed root
- the base model matches its root
- the training run was deterministic and used the recorded data root
- the trial suite passed
- the graft is reversible
- the adapter can be exactly unlearned (if reversible training is used)

Not proven:

- that the adapter generalizes beyond the trial suite
- that the data was representative
- that the base model is safe in absolute terms
- that a shared adapter is free of a poisoned contribution

State these plainly in every certificate. The product is trust through
honesty, not trust through adjectives.

---

## 6. Threat model

| Adversary | Goal | MYCELIUM answer |
|---|---|---|
| poisoned experience | inject a backdoor | curated split, adversarial suite, canary, rollback |
| data exfiltration | steal training data | adapter carries lineage root, not data; `flow` |
| malicious adapter | escalate capability | trial gate + treaty scope + capability caps |
| model swap | run different weights | `modelproof` root on base and adapter |
| operator | hide a regression | witnessed trial + signed certificate |
| peer | poison a shared adapter | mutual witnessing + local trial before graft |
| rollback abuse | restore a vulnerable version | signed rollback + policy pin (`wintercount`) |
| overfitting | memorize a user | held-out + canary + DP option |

---

## 7. Mega-plan phases

### Phase 0 — Foundations (1–2 weeks)

- Repo, schemas (`adapter`, `trial`, `graft`).
- Threat model and the exact/approximate boundary.
- Verifier skeleton: hash an adapter, check a root, check a certificate.

**Accept:** a hand-written adapter certificate verifies; a tampered byte fails.

### Phase 1 — Forage and digest (2–3 weeks)

- Ledger → query/response pairs; filter control-plane text and refusals.
- Dedupe; split by family; provenance root.
- Reproducible dataset generation from a seed.

**Accept:** the same ledger + seed produces the same dataset root.

### Phase 2 — Grow a task head (3–4 weeks)

- Train a small task head/adapter on-device with `gpu fn`.
- Deterministic seed; export safetensors.
- `modelproof` + `oracle` parity.

**Accept:** training converges; parity ≥ 99.5%; adapter root stable.

### Phase 3 — Trial gate (3–4 weeks)

- Held-out gain, regression suite, adversarial suite.
- Fail-closed: any regression rejects.
- Signed trial report.

**Accept:** a deliberately bad adapter is rejected 100% of the time.

### Phase 4 — Graft and rollback (2–3 weeks)

- Atomic mount, canary routing, promotion, rollback.
- Witness `{base, adapter, trial}` on the chain.
- Crash safety: power loss mid-graft leaves a valid state.

**Accept:** kill -9 during graft recovers to either old or new, never mixed.

### Phase 5 — Real organism (3–4 weeks)

- Integrate with a live ledger and a real small model.
- Learn one narrow capability (e.g., a house style, a tool-use pattern,
  a domain classifier).
- Measure gain, regression, latency, and rollback.

**Accept:** measurable held-out gain; zero regression; rollback works.

### Phase 6 — Sharing (3–4 weeks)

- Signed adapter exchange between two organisms.
- Treaty scope, consent, mutual witnessing.
- Local trial before graft; reject a poisoned adapter.

**Accept:** a clean adapter grafts on the peer; a poisoned one is rejected.

### Phase 7 — Unlearning (3–4 weeks)

- Exact unlearning for reversible adapters (`revtrain`).
- Certified erasure for non-reversible adapters (`camazotz`-style).
- Receipt distinguishes exact from approximate.

**Accept:** the removal proof verifies; a canary shows the influence is gone.

### Phase 8 — Product surface (3–4 weeks)

- CLI, docs, examples.
- `mycelium verify` offline.
- A demo: the organism learns a skill, proves it, grafts it, and rolls
  it back on demand.

**Accept:** a new user runs the demo from the docs in under 10 minutes.

---

## 8. Metrics / definition of done

1. **Growth:** held-out gain > 0 on the target capability.
2. **Safety:** 0 new false-allow on the adversarial suite.
3. **No regression:** 100% of the regression suite passes.
4. **Determinism:** same seed + data → same adapter root.
5. **Parity:** CPU/accelerator ≥ 99.5%.
6. **Graft safety:** crash-safe; rollback restores the prior state.
7. **Provenance:** base + data + adapter roots verify offline.
8. **Sharing:** a poisoned adapter is rejected; a clean one grafts.
9. **Unlearning:** exact proof verifies, or the receipt says approximate.
10. **Honesty:** every certificate states what is and is not proven.

---

## 9. The demo that sells it

A small organism answers support questions in a flat, generic voice.

1. `mycelium forage` — read 2,000 verified interactions.
2. `mycelium digest` — curate 1,240 pairs, split by family.
3. `mycelium grow` — train a rank-8 adapter on-device in 6 minutes.
4. `mycelium prove` — certificate: base root, data root, parity 0.999.
5. `mycelium trial` — held-out gain +12%, zero regressions.
6. `mycelium graft` — atomic; canary at 5%; promote.
7. Ask the same question — it now answers in the house voice.
8. `mycelium graft --rollback` — back to the old voice, instantly.
9. `mycelium share` — send the adapter to a second Mac; it trials and
   grafts locally; no data moved.

Then: inject a poisoned example, watch the trial reject the adapter.
Then: `mycelium forget` one example, verify the proof.

That is the product: **an AI that grows, proves it, and can take it back.**

---

## 10. Risks and mitigations

| Risk | Mitigation |
|---|---|
| Overfitting to the ledger | family-held-out split; canary; DP option |
| Catastrophic forgetting | regression suite; adapter isolation; rollback |
| Adapter poisoning | trial gate; treaty scope; mutual witnessing |
| Non-determinism | fixed seed/order; `oracle` parity; determinism claim |
| Scale creep | v1 small model; v2 LoRA; never a 4B full fine-tune |
| Data leakage | adapter carries roots, not data; `flow` |
| Evaluation theater | adversarial + held-out + canary; publish failures |
| Rollback abuse | signed rollback; policy pin; witness |
| Compute cost | minutes-scale adapters; measure and cap |

---

## 11. Non-goals

- Full-model pretraining.
- A general chatbot.
- Cloud training.
- Sharing raw data.
- Claiming generalization beyond the trial suite.
- Replacing governance; MYCELIUM feeds it.

---

## 12. Immediate next actions

1. Create `mycelium/` with the three schemas and the verifier skeleton.
2. Write the threat model and the exact/approximate boundary.
3. Build `forage` + `digest` on a sample ledger; prove dataset
   reproducibility.
4. Train a task head on a small model; pass `oracle` parity.
5. Build the trial gate; make it reject a deliberately bad adapter.
6. Demo: grow, prove, trial, graft, roll back.

**Decision requested:** approve MYCELIUM as the new project. If approved,
Phase 0 starts immediately.
