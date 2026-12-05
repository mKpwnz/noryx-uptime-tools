# NORYX | Uptime Tools v0.1.4

> **EXPERIMENTAL: macOS Apple Silicon (ARM64) and Intel (x64).** Both require macOS 14+ and a Metal GPU. Not notarized; native GUI/game integration remains unverified. Manual updates only.

Startup or rendering may fail.

## Update fixes

- Fixed update downloads stopping early with **Download is incomplete** on affected connections.
- Failed update attempts now keep a separate, readable error message on the update page and in Settings. Use **Copy details** for support or **Open downloads** to install manually.
- Added clearer manual-download guidance when a release cannot be recognized by the update check.
- Added support for versioned download filenames while retaining compatible download links for older Windows/Linux clients.

## macOS detection and development builds

- Fixed game-tool detection for Steam installations inside the Uptime app bundle, choosing the matching Apple Silicon or Intel runner.
- Development versions show a clear **DEV BUILD** badge. Final release downloads do not show it.

## Downloads and licenses

- Main download filenames now include the application version, making downloaded copies easier to identify.
- Reduced the Windows download size. Complete open-source license texts are now a separate, version-matched release download; **Settings → About → View licenses** opens that file on GitHub. Essential local attributions remain available in the app.
- Internal improvements.

## Updating from an older version

If an older client still cannot complete its update, download the matching platform file below, close the old application and replace it manually. Your savegames are not changed by updating the application. Older Windows/Linux updaters retain their existing download links as compatibility aliases of the versioned files.

## Downloads

- [Windows x64](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.4/noryx-uptime-tools-v0.1.4-windows-x64.exe)
- [Linux x86-64 AppImage](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.4/noryx-uptime-tools-v0.1.4-linux-x64.AppImage)
- [macOS Apple Silicon ARM64 — EXPERIMENTAL](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.4/noryx-uptime-tools-v0.1.4-macos-arm64.dmg)
- [macOS Intel x64 — EXPERIMENTAL](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.4/noryx-uptime-tools-v0.1.4-macos-x64.dmg)
- [Complete open-source license texts](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.4/noryx-uptime-tools-v0.1.4-licenses.txt)

Linux requires glibc 2.39+, Vulkan and X11/Wayland. Enable **Executable as Program** once after downloading the AppImage. Native Linux game integration remains unverified. Existing BETA editor limitations remain unchanged; keep backups and verify edited copies in Uptime.
