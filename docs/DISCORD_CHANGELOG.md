# 🛠️ NORYX | Uptime Tools — v0.1.4

## 🔄 Update fixes

- Fixed downloads stopping with **Download is incomplete** on affected connections.
- Update errors remain readable, with **Copy details** and **Open downloads** for support or manual installation.
- Clearer guidance when an update cannot be recognized.

## macOS detection and development builds

- Fixed game-tool detection for Steam installations inside the Uptime app bundle, choosing the matching Apple Silicon or Intel runner.
- Development versions show a clear **DEV BUILD** badge. Final release downloads do not show it.

## 📦 Downloads

- Download filenames now include the version.
- Smaller Windows download; complete license texts are a separate release file, available through **Settings → About → View licenses**.
- Compatible download links remain available for older Windows/Linux clients.
- Internal improvements.

If your older client still cannot update, download the matching file manually, close the old app and replace it. Updating the app does not change your savegames.

## ⚠️ Experimental Mac builds

**BOTH macOS builds — Apple Silicon (ARM64) AND Intel (x64) — are EXPERIMENTAL.** macOS 14+ and Metal required. Not notarized; desktop/game integration unverified. Startup/rendering may fail. Manual updates only.

Windows x64 and Linux AppImage remain available. Native Linux game integration is unverified. Keep backups when editing snapshots.

🔗 [Downloads & full release notes](https://github.com/mKpwnz/noryx-uptime-tools/releases/tag/v0.1.4)
