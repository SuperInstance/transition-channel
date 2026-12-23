//! CLI: run one verification experiment and print JSON.
//!
//!   transition-channel capacity-sweep [--seeds 4] [--uses 250] [--dwell 100]
//!   transition-channel payoff-rct [--seeds 8] [--epochs 16]
//!
//! Exit code 0 iff the outcome lands in the pre-registered band.

use transition_channel::{capacity_sweep, payoff_rct, to_json};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("help");
    let opt = |name: &str, default: usize| -> usize {
        args.windows(2)
            .find(|w| w[0] == name)
            .and_then(|w| w[1].parse().ok())
            .unwrap_or(default)
    };
    let optf = |name: &str, default: f64| -> f64 {
        args.windows(2)
            .find(|w| w[0] == name)
            .and_then(|w| w[1].parse().ok())
            .unwrap_or(default)
    };
    match cmd {
        "capacity-sweep" => {
            let out = capacity_sweep(opt("--seeds", 4), 400.0, opt("--uses", 250), optf("--dwell", 100.0));
            println!("{}", to_json(&out));
            std::process::exit(if out.within_band { 0 } else { 1 });
        }
        "payoff-rct" => {
            let out = payoff_rct(opt("--seeds", 8), opt("--epochs", 16), 3000.0, 4000.0, 78.0, 400.0);
            println!("{}", to_json(&out));
            std::process::exit(if out.direction_matches_reference { 0 } else { 1 });
        }
        _ => {
            eprintln!("usage: transition-channel <capacity-sweep|payoff-rct> [opts]");
            std::process::exit(2);
        }
    }
}
