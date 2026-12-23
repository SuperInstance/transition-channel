//! End-to-end verification: the composed crates reproduce the relam
//! reference numbers. These tests run real simulations (~4 min total);
//! they are `#[ignore]`d so plain `cargo test` stays fast. CI runs them
//! explicitly (`cargo test -- --ignored`), keeping the verification honest
//! on every push.

use transition_channel::{capacity_sweep, payoff_rct};

#[test]
#[ignore = "runs the full 4-seed reference simulation (~2 min)"]
fn capacity_sweep_matches_reference_band() {
    let out = capacity_sweep(4, 400.0, 250, 100.0);
    eprintln!("capacity: {}", out.capacity);
    assert!(
        out.within_band,
        "C = {:.4} outside 0.83 ± 0.10 (support prior {:.2})",
        out.capacity, out.support.prior_fraction
    );
    // the ladder's death was prior-mass inflation; the reproduction must
    // not silently inherit a mostly-prior tensor.
    assert!(
        out.support.prior_fraction < 0.5,
        "prior fraction {:.2} — the band check would be meaningless",
        out.support.prior_fraction
    );
}

#[test]
#[ignore = "runs a full 128-epoch KS branch experiment (~1 min)"]
fn payoff_rct_reproduces_direction() {
    let out = payoff_rct(8, 16, 3000.0, 4000.0, 78.0, 400.0);
    eprintln!(
        "OR = {:.4}, p = {:.4}, successes {}/{}",
        out.or_mh, out.fisher_p, out.successes, out.n_epochs
    );
    assert_eq!(out.n_epochs, 128);
    assert!(
        out.direction_matches_reference,
        "OR = {:.4} — curvature-bit direction did not reproduce",
        out.or_mh
    );
    // the reference effect is large (8x); a direction-only band would pass
    // on noise, so require the pooled OR to be materially below 1.
    assert!(
        out.or_mh < 0.6,
        "OR = {:.4} too weak to be the same effect",
        out.or_mh
    );
}
