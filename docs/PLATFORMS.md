# Platforms

| Platform | Current development status |
| --- | --- |
| Windows x64 | [Uptime 0.2.1 and 0.2.2 native checks](RUNS_AND_COMPATIBILITY.md) cover CSIM 69 and 70, scenario creation, the catalog and custom sandboxes. Earlier checks are in VALIDATION.md. |
| Linux x86-64 | v0.1.4, v0.1.5 and v0.1.12 AppImages require glibc 2.43+, X11 or Wayland and Vulkan. Native Linux game/SDK integration remains unverified. |
| macOS Apple Silicon (ARM64) | **EXPERIMENTAL** package target. macOS 14+, Metal GPU, ad-hoc signed and not notarized. Native GUI/game/SDK integration unverified; startup/rendering may fail. Manual updates only. |
| macOS Intel (x64) | **EXPERIMENTAL** package target with the same requirements and limitations. Separate DMG containing NORYXUptimeTools.app, built on the existing Intel runner. |

Use the native game and matching SDK tools for the same operating system as the app. A Windows Uptime installation does not supply the Linux runner/validator.

## Linux AppImage compatibility

The official x86-64 AppImages for **v0.1.4, v0.1.5 and v0.1.12 require glibc 2.43 or newer**. The previously documented 2.39 minimum came from earlier builds. Run `getconf GNU_LIBC_VERSION` to check the host. A missing `GLIBC_2.43` in `libm.so.6` prevents startup even when the file is executable.

The AppImage prefers system desktop libraries and supplies fallback copies. The host supplies glibc (including libm) and GPU drivers. The package does not include game files or SDK executables.

### Published package audit

On 2026-12-13 both downloads matched the SHA-256 digests on GitHub. Static inspection of the extracted files with `readelf -W --version-info` and `readelf -W --dyn-syms` found six required imports from `libm.so.6` at `GLIBC_2.43` in each main executable — `acosf`, `acoshf`, `asinf`, `atan2f`, `coshf` and `sinhf`. The AppImage runtime has no dynamic interpreter. The 29 bundled libraries in each package require at most `GLIBC_2.38`. These checks establish a necessary minimum. They do not verify graphics or game integration.

| Linux x86-64 download | SHA-256 |
| --- | --- |
| [v0.1.5](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.5/noryx-uptime-tools-v0.1.5-linux-x64.AppImage) | `5035d68171d8ade82eb2db33c7dc51ef9976a34ef958b6049b5973e555dc42a6` |
| [v0.1.4](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.4/noryx-uptime-tools-v0.1.4-linux-x64.AppImage) | `18fa5ca1bf5853a1a8c244623c9fdfef7a011b39cfd67553b97775358235367f` |

The v0.1.12 Linux candidate from [run 52127703610](https://github.com/mKpwnz/noryx-uptime-tools/actions/runs/52127703610) matched its GitHub SHA-256 digest. The same six functions require `GLIBC_2.43`. None of the 29 bundled libraries require more than `GLIBC_2.38`. Recheck every final AppImage independently of the runner OS. Desktop startup on the oldest supported system remains unverified.

## Platform layer

Windows, Linux and macOS have separate definitions for save/cache directories, Steam locations and native game tools. Linux uses XDG directories and GPUI X11/Wayland window operations. The shared Unix window backend and macOS path definitions prepare the macOS port without treating Linux paths as macOS paths. macOS automatic updating and game-process identity remain unavailable. App packaging includes target-architecture and ad-hoc signature checks; native asset verification runs when the host matches the app architecture. GUI/game/SDK compatibility and Apple notarization remain unverified.

Public downloads are in [GitHub Releases](https://github.com/mKpwnz/noryx-uptime-tools/releases). Current local development builds are in `dev/` in the primary checkout; the platform build manifests include their checksums. No test binaries are tracked in the repository.

The raw developer ELF is not the public Linux download. Use noryx-uptime-tools-linux-x64.AppImage; enable **Properties → Permissions → Executable as Program** once after downloading, then double-click. Browsers do not preserve Linux execute permissions. If needed, start with `./noryx-uptime-tools-linux-x64.AppImage --appimage-extract-and-run`. The updater replaces the outer AppImage with an atomic verified sibling-file rename, not the mounted inner executable. Linux client surfaces are transparent with an 8 px corner clip only in normal window mode; native compositor appearance still requires VM review.

Startup briefly supplies a host-first library search path to the process loader, then restores the caller environment as the first application step before GUI executors or SDK children exist. The loader retains its initialized search paths. Linux folder selection uses the app's own directory browser rather than depending on a portal backend; Windows retains the native chooser with explicit error handling.

Mac desktop rendering requires an available Metal GPU in the interactive app session. Installing Xcode's Metal compiler alone does not provide a GPU. Separate ARM64 and Intel packaging jobs are available again for the requested experimental v0.1.12 packages. Native CLI/asset and signing checks remain separate from GUI/game compatibility. An Intel runner can cross-compile ARM64 but cannot validate that app by running it natively.

Planned v0.1.12 filenames include noryx-uptime-tools-v0.1.12-windows-x64.exe, noryx-uptime-tools-v0.1.12-linux-x64.AppImage and the macos-arm64/macos-x64 DMGs with the same version prefix. Fixed Windows/Linux filenames remain byte-identical compatibility aliases for older updaters. Local dev paths remain fixed. Complete notices are a separate versioned release file opened through Settings/About/View licenses.

macOS native runner lookup includes `Uptime.app/Contents/MacOS/bin/aarch64-apple-darwin/sim-runner` and the Intel `x86_64-apple-darwin` counterpart, starting from the Steam game installation directory. Selecting a bundle root also supports `Contents/MacOS/bin/<target>/sim-runner`; legacy `bin/<target>/sim-runner` and unqualified bundle runner layouts remain recognized. Only the matching target architecture is selected. Synthetic path tests cover both architectures and paths containing spaces without launching any game process; the reported user installation still requires native testing.
