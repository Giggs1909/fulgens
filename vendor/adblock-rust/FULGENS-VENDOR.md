# Vendored `adblock-rust` (Brave)

This directory contains the unmodified source of Brave's Rust adblock engine,
vendored so Fulgens can audit, patch, and ship it with the browser.

- Upstream: <https://github.com/brave/adblock-rust/>
- Crate: `adblock` 0.14.0 (crates.io, published 2026-12-22)
- Upstream commit: `c69c8156e8eaa3bdf66545127e3c1915fe7dd7a9`
  (from `.cargo_vcs_info.json` in the crate tarball)
- License: MPL-2.0 (see `LICENSE`)
- Downloaded: 2026-12-27

Only packaging artifacts were removed (`rust-toolchain.toml`, `Cargo.lock`,
`Cargo.toml.orig`); `Cargo.toml` is the crates.io-normalized manifest and the
Rust source under `src/` is byte-for-byte from the crate. The crate is excluded
from the Fulgens cargo workspace and linked by path from
`crates/fulgens-shields/Cargo.toml`.

The crates.io package omits upstream `tests/` and `benches/` assets, which
makes `cargo fmt --all` fail while resolving their `#[path = "../tests/..."]`
declarations. Fulgens adds comment-only placeholder files (all starting with
`// Placeholder:`) at those referenced paths; they are never compiled and do
not change the library build. No library source was modified.

To update: replace this directory with the new upstream `adblock` crate
tarball, update this file with the new commit/version, then run
`cargo +stable-x86_64-pc-windows-gnu test --workspace`.
