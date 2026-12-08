# Phase 2b — Receipt

Status: **complete** · 2026-12-07

## Deliverable

`export` and `parity`: the trained retrieval head is emitted as a real
`coyote-apple` program, compiled with `coyote-apple check`, executed
with `coyote-apple run --cpu`, and required to reproduce the reference
ranking.

## What was built

| Path | Purpose |
|---|---|
| `src/main.rs` | `export`, `parity`, safetensors writer, toolchain runner |
| `spec/probe.schema.json` | parity probe manifest |
| `tests/phase2b.rs` | emission, real-toolchain parity, failure cases |

## Generated artifacts

```
port/
  model.cy             coyote-apple source
  weights.safetensors  E (head) + I (identity)
  probe.safetensors    p (prompt), R (candidates)
  probe.json           reference scores + expected argmax
```

The generated program:

```cy
param E: frozen f16[256, 32] @ "weights.safetensors::E"
param I: frozen f16[32, 32]  @ "weights.safetensors::I"
param p: frozen f16[256]     @ "probe.safetensors::p"
param R: frozen f16[64, 256] @ "probe.safetensors::R"

fn heads(p: f16[256], R: f16[64, 256], E: f16[256, 32], I: f16[32, 32]) -> f16[64] {
    decide(p @ E, R @ E, I, I)
}

host fn main() -> i64 {
    let d = heads(p, R, E, I);
    print("argmax", argmax(d));
    return 0;
}
```

## Two things the language forced

1. **No scalar `dot`/`sum`.** Tensor builtins are `relu sigmoid tanh silu
   gelu softmax rmsnorm concat gather embed mse outer decide`. `mse`
   only lowers as a `grad` target, so it cannot produce a host scalar.
   The port therefore uses `decide` (query-vs-candidates softmax) and
   host `argmax` — a ranking gate rather than a numeric score gate.
2. **Param storage is transposed.** A param declared `f16[256, 32]`
   must be written to safetensors as `[32, 256]`. The exporter
   transposes `E` and `R`; getting this wrong fails with
   `source E is [256, 32], storage wants [32, 256]`.

## Acceptance evidence

Command:

```sh
cargo test --release
```

Result: **13 passed, 0 failed** (3 + 3 + 4 + 3)

Phase 2b tests:

1. `export_emits_a_checkable_coyote_model`
   - all four artifacts exist
   - the true match is expected to rank first
   - `model.cy` contains `decide`, `argmax`, and the right shapes
   - real `parity` reports `check: ok` and `parity: ok`
2. `parity_rejects_a_wrong_expectation`
   - rewriting `expected_argmax` to 1 makes `parity` fail
3. `export_refuses_a_rank_the_language_cannot_express`
   - rank 16 is refused; `decide` needs rank ≥ 32

Manual end-to-end run:

```
grow     train top1 1.0000 · heldout top1 1.0000 (chance 0.1250)
export   candidates 64 · expected argmax 0
parity   check:  ok
         run:    ok (argmax 0)
         parity: ok
```

## What Phase 2b proves

- The trained head compiles as a `coyote-apple` program.
- The toolchain loads the exported safetensors and reproduces the
  reference ranking exactly on the probe.
- A wrong expectation fails the gate.

## What it does not prove

- ANE execution. `run --cpu` is the CPU backend; the ANE emitter
  rejected the `decide` graph (`add4d (64,32) off skeleton table`).
- Numeric score equality, only ranking equality.
- That the probe is representative of the whole adapter.
- That the adapter is good, safe, or leak-free.

## Known gaps carried into Phase 2c / 3

- ANE shape selection for `decide` (K ∈ {64, 256, 1024}, D/P ≥ 32, and
  whatever `add4d` actually wants).
- No `gpu fn` training kernel yet; the trainer is still the Rust
  reference.
- The export is a probe, not a serving model: it ranks one prompt
  against a fixed candidate set.

## Next

Phase 2c — find an ANE-legal `decide` shape and run `oracle` for CPU/ANE
parity. Then Phase 3 — the trial gate.
