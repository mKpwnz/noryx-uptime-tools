# Release workflow

1. Developers merge reviewed feature work into `main`.
2. Open a PR from `main` to `release`, select the release PR template and write the release description in its body. The version comes from Cargo.toml, never from the PR title.
3. Merging this PR triggers all four Tools platform packages on the configured self-hosted runners.
4. Only when Windows, Linux, macOS ARM64 and macOS x64 succeed does the final job create the GitHub release draft and attach the four versioned platform packages, eligible legacy-updater aliases and the combined full license-text file from that exact workflow run.
5. Review the ready draft and publish manually. The workflow never publishes automatically.

There are no release builds on `main`. `build-test` retains build-only validation; it never creates a release draft. Partial manual platform dispatches also never create drafts. A full dispatch on `release` can retry preparation for its existing merged main→release PR.

## Release description

The merged PR body is the source. It is read as data through the GitHub API, never inserted into executable shell/script text. Formatting and literal text are retained. The renderer replaces only supported placeholders and legacy Mac ZIP filenames with their DMG equivalents. The shared experimental Mac notice is retained/appended.

| Placeholder | Result |
| --- | --- |
| `{{version}}` / `{{tag}}` | Cargo version / version tag |
| `{{windows_file}}` / `{{windows_url}}` | Windows filename / final download link |
| `{{linux_file}}` / `{{linux_url}}` | AppImage filename / final download link |
| `{{macos_arm64_file}}` / `{{macos_arm64_url}}` | Apple Silicon DMG filename / link |
| `{{macos_x64_file}}` / `{{macos_x64_url}}` | Intel DMG filename / link |
| `{{licenses_file}}` / `{{licenses_url}}` | Versioned complete license texts / link |

Use `.github/PULL_REQUEST_TEMPLATE/release.md`. An empty PR description, unknown placeholder or ambiguous/non-main source stops preparation. The actual merged PR is resolved by its merge commit; later work on main does not change the candidate's source or notes association.

## Platform packages

| Output | Runner | Entry |
| --- | --- | --- |
| Windows x64 EXE | `[self-hosted, windows, mk-runner]` | `./build.ps1 -PublicOnly` |
| Linux x64 AppImage | `[self-hosted, linux, mk-runner]` | `bash ./build.sh --public-only` |
| macOS ARM64 DMG — **EXPERIMENTAL** | `[self-hosted, macOS, X64, mk-runner]` | `bash ./build-macos.sh arm64` |
| macOS Intel DMG — **EXPERIMENTAL** | `[self-hosted, macOS, X64, mk-runner]` | `bash ./build-macos.sh x64` |

The Mac jobs remain separate. Both set DEVELOPER_DIR to `/Applications/Xcode.app/Contents/Developer`, use independent target caches and require full Xcode/Metal tools. Host tests run on Intel; ARM64 execution is not claimed. DMGs contain `NORYXUptimeTools.app` and an Applications shortcut. Packaging verifies the image checksum, mounts it read-only without Finder, and rechecks executable permissions, Mach-O architecture, version and ad-hoc signature. GUI/game integration and notarization remain unverified. macOS 14 and a Metal GPU are required.

Main downloads use `noryx-uptime-tools-v<version>-windows-x64.exe`, `-linux-x64.AppImage`, `-macos-arm64.dmg` and `-macos-x64.dmg`. Local dev executable paths stay fixed. All package downloads are direct files, with no ZIP wrapper. Each platform job also uploads its complete notice text, including font/map/icon attributions. The draft job accepts exactly those eight input files from its current run, merges the four notice texts into `noryx-uptime-tools-v<version>-licenses.txt`, and verifies every uploaded SHA-256 digest. The app keeps compact attributions and opens this version-pinned file through View licenses; full dependency texts are no longer embedded. No Component Lab or separate UI library is delivered. Failed or skipped platform jobs cannot create a draft. An interrupted asset upload leaves a visibly incomplete draft rather than publishing anything. A same-source rerun verifies existing files and preserves human edits to an already completed draft.

## Versions and retries

Bump the workspace patch version for the next release before merging main→release. Existing published releases/tags are never changed. Another commit under an existing version tag or an unrelated/manual draft causes an explicit error. Retire obsolete unpublished candidates explicitly, or choose the next version; the workflow never silently moves tags or adopts old files.

Only the final draft job receives contents-write permission. Builds retain read-only contents access. PR text and artifact names are not evaluated as commands. Third-party actions are pinned. Drafts remain drafts until the user publishes them.

Rust 1.96.1, rustfmt and strict Clippy are used. Windows needs PowerShell 7, full Git for Windows and the MSVC/Windows SDK toolchain. Linux needs Ubuntu 24.04 or an equivalent verified environment and the library list in packaging/linux/build-appimage.sh. No job silently installs system packages. All runners are self-hosted; no paid larger hosted runner is selected.

Local validation: `node --test build-support/release/release.test.cjs`, actionlint and Bash syntax checks. Ordinary UI development continues to use the Windows build only; full cross-platform builds belong to the release transition.

## Build performance and measurement

The dedicated self-hosted checkouts preserve only their project-local `target/` directory during source cleanup, including the Mac graphics preflight. Cargo reuses valid fingerprints across `build-test` and `release`; changed sources, features, profiles and toolchains still invalidate affected units. There is no remote Rust-cache archive to download, prune, compress or upload. Cache reuse requires scheduling on the same runner checkout with its disk intact; a replacement/clean runner still needs a cold build. Runner operators should monitor disk space and perform deliberate cache maintenance outside active jobs.

Every public release compilation uses `cargo build --timings`. Its HTML report is available as a separate `build-timings-*` Actions artifact (a ZIP containing the report) after a successful build. The draft job selects only `noryx-uptime-tools*` package artifacts; timing reports never enter the release delivery. Local reports are under `target/cargo-timings`, `target/cargo-linux/cargo-timings` or `target/cargo-macos-<arch>/cargo-timings`.

The release profile explicitly uses `debug = 0` (already Cargo's default), fat LTO and one codegen unit. This change does not reduce release optimization or change linkers. The workflow disables dev/test debug symbols through `CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_PROFILE_TEST_DEBUG=0`; local development defaults retain their symbols. Debug assertions and overflow checks remain enabled for tests. The first job after this profile change rebuilds affected artifacts once. The selected Rust-toolchain action sets `CARGO_INCREMENTAL=0` when the caller leaves it unset. The measured CI runs therefore use Cargo fingerprint/dependency reuse on persistent disk, not compiler-incremental state; release also remains non-incremental. Any change to compiler-incremental behavior should be measured separately. Test execution currently takes less than a second, so nextest is not added as a compile-time optimization. Existing formatting, strict Clippy, tests and packaging verification remain mandatory. Rust 1.96 already defaults to LLD for Linux x86_64 GNU; Windows/macOS linker or LTO experiments require separate measured comparisons and platform validation.

Measured baseline: Windows release run `47545389366`, job `145752789775`, took 26:03 overall: release compilation 7:33, Clippy 3:04, test compilation 3:15, and post-job remote-cache processing 10:13. Cache restore reported a miss. Follow-up measurements on the actual self-hosted runners completed on 2026-12-05 using stable 0.1.3 source: complete measurement jobs (including an extra unchanged repeat) took Windows 12:34, Linux 3:34, Intel Mac 12:55 and ARM Mac 7:53. Unchanged build entries took 12–14 seconds. A separate application-source change on Linux took 3:08 for the full build entry, including 2:49 release compilation. These are warm-disk measurements, not cold-build guarantees. Evidence runs: 47557964474, corrected Windows retry 47558062816 and Linux source-change run 47558853936. No release optimization or linker changes were made.


## Compatibility with existing updaters

Clients through 0.1.3 request fixed Windows/Linux names. The draft attaches a byte-identical alias for each platform whose package fits the legacy limit of 32 MiB. For larger packages, users of those clients must download the versioned file manually. Windows and Linux clients from 0.1.4 onward prefer the versioned asset and validate the repository, version, path, size and digest. Packaging fails above their 128 MiB limit. Never replace a published package to change its name or size.

The legacy download loop assumed every read filled a 64-KiB buffer and stopped after 2,049 reads. With 16-KiB HTTP/2 frames, the 33.3-MiB Windows 0.1.3 file reproducibly fails with Download is incomplete. Version 0.1.4 counts bytes instead and has regression coverage for one-byte, three-byte and 16-KiB fragments.

The final draft job creates/verifies the canonical version tag at the exact built commit before draft creation, passes that tag explicitly when finishing the description and verifies it again before reporting ready. It never moves an existing tag. This prevents a ready draft being associated with a generated `untagged-*` name that deployed clients cannot parse. A draft stays unpublished until the user publishes it.


Self-hosted persistence policy: never delete installed system libraries, Xcode/Metal, Rust toolchains or Cargo dependency caches as routine job preparation. Ensure only missing pinned toolchain components/targets and intentionally update versions. Only the dedicated source checkout is cleaned, preserving its complete target tree, including both Mac target caches. Keep future cache/disk maintenance explicit and separate from normal builds.
