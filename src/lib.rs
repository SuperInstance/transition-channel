//! transition-channel — end-to-end verification that the three production
//! crates reproduce the relam transition-channel results when composed.
//!
//! This crate is a **verification harness, not new science**. Each function
//! re-implements one published experiment (Python reference in
//! SuperInstance/relam) on the Rust toolchain and checks the outcome lands
//! in the pre-registered band:
//!
//! - [`capacity_sweep`] ↔ relam exp09b v2 rung A (Blahut–Arimoto capacity
//!   at dwell 100t, 6 E-bin states, 4 seeds; reference C = 0.83 bits/use).
//! - [`payoff_rct`] ↔ relam exp10a (curvature-bit payoff RCT; reference
//!   OR_MH = 0.117 with p = 0.027, successes 8/128).
//!
//! Independent draws: the Rust simulator's RNG (xorshift128+) is not the
//! Python PCG64, so trajectories are statistically equivalent but not
//! bitwise identical — matching the fixtures' statistical parity standard.
//! Bands were calibrated from python reference replicates (see README).

use ba_capacity::{ba_conditional, Observation, StreamingEstimator};
use branch_rct::{fisher_exact_two_sided, mantel_haenszel, tabulate, EpochRecord, StratumTable};
use ksim::KsSim;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const L: f64 = 16.0 * std::f64::consts::PI;
pub const N: usize = 256;
pub const H: f64 = 0.1;

/// ν-ladder from exp09_memory_channel.py (7 command levels).
pub const NU_LADDER: [f64; 7] = [1.0, 2.0, 5.0, 10.0, 20.0, 40.0, 80.0];
/// Rung-A state: 6 E-bins (exp09b rung A uses E-bin only).
pub const E_EDGES: [f64; 5] = [1e-4, 1e-2, 0.1, 0.5, 1.5];

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SupportDiag {
    pub filled_cells: usize,
    pub total_cells: usize,
    pub prior_fraction: f64,
    pub n_samples: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SweepOutcome {
    pub capacity: f64,
    pub support: SupportDiag,
    pub n_transitions: usize,
    pub reference_capacity: f64,
    pub within_band: bool,
}

/// Reproduce exp09b rung A at the 100t dwell in Rust.
///
/// Protocol (exp09_memory_channel.collect, the validated reference): per
/// seed, spin 400t at ν = 1 (default IC), then `uses` epochs of dwell
/// `dwell_t` TIME units (steps = dwell_t/h) under uniformly-drawn ladder
/// commands; rung-A state = E-bin of the energy at the PREVIOUS epoch
/// boundary (6 bins); the first two uses are not recorded (the reference
/// skips until three energy samples exist), giving uses-1 transitions per
/// seed. BA: 400 iterations (matching the reference), Laplace eps = 0.5.
pub fn capacity_sweep(n_seeds: usize, spin_t: f64, uses: usize, dwell_t: f64) -> SweepOutcome {
    let n_states = E_EDGES.len() + 1; // 6 E-bins
    let steps = (dwell_t / H) as usize;
    let spin_steps = (spin_t / H) as usize;
    let mut est = StreamingEstimator::new(n_states, NU_LADDER.len(), n_states, 0.5)
        .expect("dims valid");
    for seed in 0..n_seeds {
        let mut ks = KsSim::new(L, N, H, 1.0, seed as u64).unwrap();
        ks.advance(spin_steps);
        let mut e_hist: Vec<f64> = vec![ks.energy()];
        let mut sm = seed as u64 ^ 0x9E37_79B9_7F4A_7C15;
        for _ in 0..uses {
            sm ^= sm << 13;
            sm ^= sm >> 7;
            sm ^= sm << 17;
            let cmd = (sm % NU_LADDER.len() as u64) as usize;
            ks.set_nu(NU_LADDER[cmd]);
            ks.advance(steps);
            e_hist.push(ks.energy());
            if e_hist.len() < 3 {
                continue; // reference: first two uses unrecorded
            }
            let s_prev = bin_of(&E_EDGES, e_hist[e_hist.len() - 2]);
            let s_now = bin_of(&E_EDGES, e_hist[e_hist.len() - 1]);
            est.observe(Observation { state: s_prev, input: cmd, output: s_now })
                .expect("in range");
        }
    }
    let diag = est.support();
    let ch = est.channel().expect("non-empty");
    let res = ba_conditional(&ch, 400, 0);
    SweepOutcome {
        capacity: res.capacity,
        support: SupportDiag {
            filled_cells: diag.filled_cells,
            total_cells: diag.total_cells,
            prior_fraction: diag.prior_fraction,
            n_samples: diag.n_samples,
        },
        n_transitions: est.n_samples(),
        reference_capacity: 0.83,
        within_band: (res.capacity - 0.83).abs() <= 0.10,
    }
}

fn bin_of(edges: &[f64], v: f64) -> usize {
    edges.iter().filter(|&&x| x < v).count()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RctOutcome {
    pub or_mh: f64,
    pub fisher_p: f64,
    pub decision_value_bits: f64,
    pub n_epochs: usize,
    pub successes: u64,
    /// (n_instrument_1, n_instrument_0) — a degenerate instrument shows
    /// up here before it poisons the table.
    pub bit_census: (u64, u64),
    pub tables: Vec<(String, StratumTable)>,
    pub direction_matches_reference: bool,
    /// Nominal dwell from the reference script's DWELL constant (400t).
    pub nominal_dwell_t: f64,
    /// DISCLOSURE: the reference script chunks the dwell as
    /// `for _ in range(int(dwell/100.0)): ks.step(100)` — and ks.step(n)
    /// is n internal steps (h = 0.1), so the as-run dwell is 40t, not
    /// 400t. This harness mirrors the AS-RUN semantics to verify the
    /// published numbers; the 10x shortfall is a latent unit bug in the
    /// reference script (relam#exp10a), relayed to the relam maintainers.
    pub effective_dwell_t: f64,
}

/// Reproduce exp10a's curvature-bit payoff RCT in Rust.
///
/// Protocol (exp10a_payoff_rct.py, the validated reference): per seed,
/// ambient ν = 1 for `warmup_t` TIME units, then `ep_every_t`-spaced
/// samples until `epochs_per_seed` epochs with E ≥ 0.1 are collected
/// (sub-0.1 samples are stepped over, not counted). Each counted epoch:
/// snapshot, quench to `quench_nu` for `dwell_t` TIME units in 100t
/// chunks, success = E EVER < 1e-3 during the dwell (latched crossing);
/// restore. NO kick — the reference branch applies none. Instrument =
/// curvature bit 1[dE_now > dE_prev] on consecutive `ep_every_t` samples.
/// Stratum = (E-bin, dE-bin). Time arguments are TIME UNITS, BUT the
/// dwell chunking mirrors the reference's AS-RUN code path
/// (`range(int(dwell/100))` chunks of `ks.step(100)` = 100 steps = 10t
/// each — a latent 10x unit bug in the reference script, disclosed in
/// [`RctOutcome::effective_dwell_t`]). Warmup and epoch spacing convert
/// normally (steps = t/h). Reference: seeds 0–7, 128 epochs, OR_MH =
/// 0.117, Fisher p = 0.027, 8/128 success at effective dwell 40t.
pub fn payoff_rct(
    n_seeds: usize,
    epochs_per_seed: usize,
    warmup_t: f64,
    ep_every_t: f64,
    quench_nu: f64,
    dwell_t: f64,
) -> RctOutcome {
    let mut records = Vec::new();
    let mut successes = 0u64;
    let warm_steps = (warmup_t / H) as usize;
    let ep_steps = (ep_every_t / H) as usize;
    // AS-RUN reference semantics: dwell chunked as int(dwell/100) chunks
    // of ks.step(100) — i.e. 100 INTERNAL STEPS per chunk (h = 0.1),
    // NOT 100t. Effective dwell = 10% of the nominal constant.
    let n_chunks = (dwell_t / 100.0) as usize;
    let chunk_steps = 100usize; // ks.step(100): 100 steps = 10t
    let effective_dwell_t = n_chunks as f64 * chunk_steps as f64 * H;
    let e_edges = [1e-4f64, 1e-2, 0.1, 0.5, 1.5];
    let d_edges = [-1e-3f64, 1e-3];
    let de_of = |d: f64| d_edges.iter().filter(|&&x| x < d).count();
    for seed in 0..n_seeds {
        let mut ks = KsSim::new(L, N, H, 1.0, seed as u64).unwrap();
        ks.set_nu(1.0);
        ks.advance(warm_steps);
        let mut e_hist: Vec<f64> = vec![ks.energy()];
        let mut kept = 0usize;
        while kept < epochs_per_seed {
            ks.advance(ep_steps);
            e_hist.push(ks.energy());
            if e_hist.len() > 4 {
                e_hist.remove(0);
            }
            if e_hist.len() < 4 {
                continue;
            }
            let e_now = e_hist[3];
            if e_now < 0.1 {
                continue; // stepped over, not counted (reference protocol)
            }
            let (em2, em1) = (e_hist[1], e_hist[2]);
            let d_now = (e_now - em1) / ep_every_t;
            let d_prev = (em1 - em2) / ep_every_t;
            let curv = if d_now > d_prev { 1u32 } else { 0 };
            let stratum = format!(
                "({},{})",
                e_edges.iter().position(|&x| e_now < x).unwrap_or(5),
                de_of(d_now)
            );
            let snap = ks.snapshot();
            ks.set_nu(quench_nu);
            let mut crossed = false;
            let mut e_end = f64::NAN;
            for _ in 0..n_chunks {
                ks.advance(chunk_steps);
                e_end = ks.energy();
                if e_end < 1e-3 {
                    crossed = true; // latched; rest of the dwell is inert
                }
            }
            successes += crossed as u64;
            records.push(EpochRecord {
                stratum,
                instrument: curv,
                success: crossed,
                severity: Some(e_end),
            });
            // resume ambient from the pre-quench snapshot (ν restored with it)
            ks.restore(&snap);
            kept += 1;
        }
    }
    let tables = tabulate(&records, 1);
    let bit1 = records.iter().filter(|r| r.instrument == 1).count() as u64;
    let or = mantel_haenszel(&tables.iter().map(|(_, t)| *t).collect::<Vec<_>>())
        .expect("non-empty tables");
    let (a, b, c, d) = sum_tables(&tables);
    let p = fisher_exact_two_sided(a, b, c, d);
    RctOutcome {
        or_mh: or,
        fisher_p: p,
        decision_value_bits: or.log2(),
        n_epochs: records.len(),
        successes,
        bit_census: (bit1, records.len() as u64 - bit1),
        tables: tables.clone(),
        direction_matches_reference: or < 1.0,
        nominal_dwell_t: dwell_t,
        effective_dwell_t,
    }
}

fn sum_tables(tables: &[(String, StratumTable)]) -> (u64, u64, u64, u64) {
    let mut s = (0, 0, 0, 0);
    for (_, t) in tables {
        s.0 += t.a;
        s.1 += t.b;
        s.2 += t.c;
        s.3 += t.d;
    }
    s
}

/// Convenience: dump an outcome as JSON.
pub fn to_json<T: Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).expect("serializable")
}

/// Stratum census (for logs): stratum -> count.
pub fn census(records: &[EpochRecord]) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    for r in records {
        *m.entry(r.stratum.clone()).or_default() += 1;
    }
    m
}
