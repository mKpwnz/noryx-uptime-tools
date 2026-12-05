# Platforms

| Platform | Current development status |
| --- | --- |
| Windows x64 | App build and isolated Uptime 0.1.88 workflows checked; CSIMC/CSIMD migration and native sandbox checks are recorded in VALIDATION.md. |
| Linux x86-64 | Single-file AppImage built on Ubuntu 24.04 with bundled desktop libraries; workspace tests and isolated minimal-system startup passed. Requires X11 or Wayland and Vulkan. AppImage startup was confirmed by the user in an Ubuntu VM. Native Linux game/SDK integration remains unverified. |
| macOS Apple Silicon (ARM64) | **EXPERIMENTAL** package target. macOS 14+, Metal GPU, ad-hoc signed and not notarized. Native GUI/game/SDK integration unverified; startup/rendering may fail. Manual updates only. |
| macOS Intel (x64) | **EXPERIMENTAL** package target with the same requirements and limitations. Separate DMG containing NORYXUptimeTools.app, built on the existing Intel runner. |

Use the native game and matching SDK tools for the same operating system as the app. A Windows Uptime installation does not supply the Linux runner/validator.

The Linux binary is built against Ubuntu 24.04 system libraries. The AppImage includes the app and non-base X11/Wayland/keyboard libraries; it prefers existing system libraries and falls back to bundled copies without modifying system files. glibc and GPU drivers remain host-provided. Game files and SDK executables are not redistributed. Runtime library details and validation scope are recorded in VALIDATION.md.

## Platform layer

Windows, Linux and macOS have separate definitions for save/cache directories, Steam locations and native game tools. Linux uses XDG directories and GPUI X11/Wayland window operations. The shared Unix window backend and macOS path definitions prepare the macOS port without treating Linux paths as macOS paths. macOS automatic updating and game-process identity remain unavailable. App packaging includes target-architecture and ad-hoc signature checks; native asset verification runs when the host matches the app architecture. GUI/game/SDK compatibility and Apple notarization remain unverified.

Public downloads are in [GitHub Releases](https://github.com/mKpwnz/noryx-uptime-tools/releases). Current local development builds are in `dev/` in the primary checkout; the platform build manifests include their checksums. No test binaries are tracked in the repository.

The raw developer ELF is not the public Linux download. Use noryx-uptime-tools-linux-x64.AppImage; enable **Properties → Permissions → Executable as Program** once after downloading, then double-click. Browsers do not preserve Linux execute permissions. If needed, start with `./noryx-uptime-tools-linux-x64.AppImage --appimage-extract-and-run`. The updater replaces the outer AppImage with an atomic verified sibling-file rename, not the mounted inner executable. Linux client surfaces are transparent with an 8 px corner clip only in normal window mode; native compositor appearance still requires VM review.

Startup briefly supplies a host-first library search path to the process loader, then restores the caller environment as the first application step before GUI executors or SDK children exist. The loader retains its initialized search paths. Linux folder selection uses the app's own directory browser rather than depending on a portal backend; Windows retains the native chooser with explicit error handling.

Mac desktop rendering requires an available Metal GPU in the interactive app session. Installing Xcode's Metal compiler alone does not provide a GPU. Separate ARM64 and Intel packaging jobs are available again for the requested experimental v0.1.4 packages. Native CLI/asset and signing checks remain separate from GUI/game compatibility. An Intel runner can cross-compile ARM64 but cannot validate that app by running it natively.

Release 0.1.4 main filenames include the version: noryx-uptime-tools-v0.1.4-windows-x64.exe, noryx-uptime-tools-v0.1.4-linux-x64.AppImage and the macos-arm64/macos-x64 DMGs with the same version prefix. Fixed Windows/Linux filenames remain byte-identical compatibility aliases for older updaters. Local dev paths remain fixed. Complete notices are a separate versioned release file opened through Settings/About/View licenses.

macOS native runner lookup includes `Uptime.app/Contents/MacOS/bin/aarch64-apple-darwin/sim-runner` and the Intel `x86_64-apple-darwin` counterpart, starting from the Steam game installation directory. Selecting a bundle root also supports `Contents/MacOS/bin/<target>/sim-runner`; legacy `bin/<target>/sim-runner` and unqualified bundle runner layouts remain recognized. Only the matching target architecture is selected. Synthetic path tests cover both architectures and paths containing spaces without launching any game process; the reported user installation still requires native testing.
