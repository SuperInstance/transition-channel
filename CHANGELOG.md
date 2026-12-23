# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-24

### Added

- Initial release.
- Verification harness composing ksim + ba-capacity + branch-rct to
  reproduce the relam transition-channel results in pure Rust.
- `capacity_sweep`: exp09b rung A verification (C = 0.8343 vs 0.8307
  reference, 996 transitions exact).
- `payoff_rct`: exp10a curvature-bit payoff RCT verification
  (OR direction confirmed, bit-1 0/69 vs bit-0 2/59).
- CLI entry point mirroring the library API.

[0.1.0]: https://github.com/SuperInstance/transition-channel/releases/tag/v0.1.0
