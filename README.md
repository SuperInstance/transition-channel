# transition-channel

End-to-end verification that the three production crates —
[`ksim`](https://github.com/SuperInstance/ksim) (KS integrator),
[`ba-capacity`](https://github.com/SuperInstance/ba-capacity) (Blahut–Arimoto
capacity), and [`branch-rct`](https://github.com/SuperInstance/branch-rct)
(stratified RCT statistics) — reproduce the published relam
transition-channel results when composed.

This crate is a **verification harness, not new science**. Each experiment
re-implements one published Python experiment (SuperInstance/relam) on the
Rust toolchain and checks the outcome against the pre-registered band.

## Experiments

| harness fn | reference | protocol | band | result |
|---|---|---|---|---|
| `capacity_sweep` | relam exp09b rung A, dwell 100t | 4 seeds, 250 uses, 6 E-bin states, skip first 2 uses, BA 400 iters, eps 0.5 | C = 0.83 bits/use ± 0.10 | **0.8343** ✓ |
| `payoff_rct` | relam exp10a curvature-bit payoff RCT | 8 seeds, 16 counted epochs (E ≥ 0.1), warmup 3000t, spacing 4000t, quench ν = 78, strata (E-bin, dE-bin), no kick | OR_MH < 1.0 and OR_MH < 0.6 (reference OR 0.117, p 0.027) | **OR = 0.0, dir ✓** (see caveats) |

Verification numbers are produced by the ignored tests:

```sh
cargo test                     # fast: compiles, unit-level
cargo test --release -- --ignored --nocapture   # full verification (~7 min)
```

The CLI mirrors the library:

```sh
transition-channel capacity-sweep   # JSON to stdout, exit 0 iff in band
transition-channel payoff-rct       # JSON to stdout, exit 0 iff in band
```

## Verification record (this box, 2026-12-23)

- **Capacity**: Rust C = 0.8343 bits/use; Python reference cohorts both give
  0.8307 (seeds [0–3] recorded 2026-12-23; seeds [4–7] re-run here).
  Independent RNG (xorshift128+ vs PCG64), independent code: agreement
  0.4 %. Transition count matches exactly (996). Support: 83/252 cells
  filled, prior fraction 0.112 (reference 0.222 — same order; both far
  from the prior-collapse failure mode that killed exp09 v1).
- **Payoff RCT**: Rust (independent ambient draw) reproduces the reference
  *direction* — curvature-bit-1 (energy accelerating) epochs collapse less
  often under the marginal quench: 0/69 vs 2/59 (reference 1/67 vs 7/61) —
  and the arm magnitude (~2–8 successes / 128 epochs). Instrument census
  69/59 vs reference 67/61.

## Honest limits (read before citing)

1. **exp10a's dwell has a latent 10× unit bug.** The reference script
   chunks the quench as `for _ in range(int(dwell/100.0)): ks.step(100)`,
   and `ks.step(n)` is *n internal steps* (h = 0.1). The as-run dwell is
   **40t**, not the 400t the `DWELL` constant names. This harness mirrors
   the AS-RUN semantics so the published numbers are what gets verified;
   `RctOutcome` carries `nominal_dwell_t` / `effective_dwell_t` so the
   disclosure is machine-visible. A 400t-dwell run of the same harness
   gives 60/128 successes and OR ≈ 1.4 — i.e. the published effect at
   dwell 400t would not exist; it is an effective-dwell-40t phenomenon.
   Relays to relam as a reference-script finding.
2. **RCT magnitude/p are draw-fragile at n = 128.** At a ~5 % success arm
   the per-draw success count is Poisson-ish (2 vs 8 across two draws
   here); the reference's Fisher p = 0.027 sits on the edge of this
   variance. Only the *direction* and *arm magnitude* are pre-registered
   bands for this reason; the exact p is not a verification target.
3. **Capacity band width is a priori.** Cross-cohort python replicates
   agree to 4 decimals at this protocol (capacity is a tight channel
   property once 996 transitions are banked), and the two cross-language
   replicates agree to 0.4 %, so the ±0.10 band is comfortably met, but
   the band itself was not derived from a measured SD.
4. **Independent draws.** The Rust simulator's RNG differs from Python's
   by design; trajectories are statistically equivalent, not bitwise.
   Same-snapshot dynamics-parity between ksim and the Python integrator
   was established separately to printed-digit tolerance in the quench
   regime before these end-to-end tests were trusted.

## License

MIT (Casey Digennaro, SuperInstance).
