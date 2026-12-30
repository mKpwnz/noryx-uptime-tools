# Local Cargo builds and storage

Use PowerShell 7 from the primary Tools checkout. No step requires Steam, a game profile or real saves.

- For the local edit loop run `./build-support/quick-dev.ps1`. It builds the workspace with the test feature set and verifies the DEV badge, diagnostics, version and embedded icon. Use `target/debug/noryx-uptime-tools.exe` for functional checks. This unoptimized binary is unsuitable for performance measurements or distribution.
- For full validation run `./build.ps1 -VerifyOnly`. This still runs formatting, Clippy, tests, public and local release builds, Component Lab, both asset checks and the updater helper. It leaves dev, dist and the delivery manifest untouched. Public and DEV Windows release builds can relink when switching features at the shared output path even if the libraries are warm.
- Use the existing full packaging process for delivery. Public build settings and the public-only workflow are unchanged.
- Development and test profiles keep Cargo's default incremental compilation with debug info disabled. For interactive debugging set `CARGO_PROFILE_DEV_DEBUG=2` or `CARGO_PROFILE_TEST_DEBUG=2` for just that process. This can rebuild dependencies and create large symbol files. A small PDB can still be emitted by the Windows linker.

## Maintenance

Check storage after each handoff and every two weeks during active development. Record available disk space and cache size before and after maintenance. Do not count hardlinks twice. Measure a repeat quick build and `cargo test --workspace --all-features --locked --no-run` after cleanup.

Run `./build-support/prune-test-cache.ps1` while idle to report candidates. Use `-Apply` only after review. This targets hashed Windows Tools and Component Lab test products from earlier workspace versions with Cargo test fingerprints, after 14 days. The two newest builds per target stay. Linked files, active compilers and missing version evidence prevent cleanup. This is never part of normal builds or startup.

Review old incremental directories and debug dependencies separately after any profile change. Build the new profile first. Preserve active fingerprints, build scripts and the latest dependency graph. The Linux debug cache can be retired only when unused and reproducible. Leave Linux release builds and the performance worktree alone. Never run a blanket Cargo clean in this checkout. See the storage rules in AGENTS.md.
