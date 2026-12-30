# NORYX | Uptime Tools roadmap

## Rack Studio backlog
- [ ] Interactive 3D designer. Place, move and remove hardware in the 3D rack with the same slot targeting, collision checks, fixed presets and undo as the front layout. Keep both views synchronized.

## v0.1.12 release checklist
- [x] Support standalone Lua mods in New run. Check both Auto LACP sources and verify a local synthetic world on reload.
- [x] Choose a scenario by pack and source, then review required and optional mods in the shared selector.
- [x] Share an asynchronous startup index, invalidate stale results and measure list rendering.
- [x] Extend automatic Vanilla previews beyond servers and switches. See [coverage, gaps and Tools acceptance](MOD_EXPLORER.md#windows-model-coverage).
- [x] Preserve technical information when a SKU has no unique supported static model.
- [x] Read installed scenario declarations before selecting mods. Resolve required sources and clear extras on scenario change.
- [x] Render supported Vanilla servers and switches directly in memory. Confirm equivalent behavior on other game versions during platform acceptance.
- [x] [Check CSIM 69 and 70, new runs and the Vanilla catalog](RUNS_AND_COMPATIBILITY.md) with the installed Windows runner and isolated fixtures.
- [x] Created and reloaded Small-DC Extreme with local and Workshop versions and Sandbox Collection with Workshop packages at simulation time zero.
- [ ] Verify first simulation events and subsequent play in the game client.
- [ ] Review the new navigation, long package names and the technical previews in the desktop app.

- [ ] **Linux compatibility** — The published v0.1.4 and v0.1.5 AppImages require glibc 2.43. Target glibc 2.39 again by building and packaging against a pinned Ubuntu 24.04 environment or equivalent sysroot. [See the release audit](PLATFORMS.md#linux-appimage-compatibility).
- [ ] Check the final AppImage on a clean glibc 2.39 system and inspect all ELF version requirements. Record the actual minimum in the README, player release notes and Discord copy before publication. If the check fails, keep the higher requirement visible.

## v0.1.5

- [Browse installed mods and preview hardware in 3D](MOD_EXPLORER.md).
- Follow saved workloads across customers and servers in the [Savegame editor](SAVEGAME_EDITOR.md).
- Trace snapshot incidents and inspect shared service placements.

## TODO for a future release

- [ ] Review the entire update process from release packaging through restart and recovery. Reconcile the 32 MiB release check for older clients with the 128 MiB download limit in v0.1.4 and later. Decide how to support older clients as packages grow. Test larger Windows and Linux downloads over slow connections, interrupted transfers, retries, integrity checks and recovery after a failed restart. Keep a clear manual download option when automatic updates fail.

## Earlier milestones

### v0.1.2

- Compatibility with Uptime 0.1.88 saves, retaining older-save support.
- Live Savegames search.
- Shared controls and a cleaned-up project structure.
- Diagnostics hidden in the public and final-test client.

### Follow-up at the time

Complete and verify the hybrid build pipeline before using the release branch for automated builds. This version uses manually uploaded local builds. Native Linux game integration remains outstanding. macOS compatibility and runner work are deferred. Diagnostic work and a new verified RAM profile remain development follow-ups.

### v0.1.3 UI catalog

Keep GPUI and the integrated custom titlebar. Expand `noryx-ui` with an optional advanced-control catalog, consumed by the independent Component Lab. Both clients use NORYX Blue. Current build/compatibility work targets Windows and Linux; macOS follows later. Production Tools adopts individual catalog controls only when intentionally integrated and reviewed.


### v0.1.3 savegame preview

- One Savegame editor entry: select a snapshot, then use grouped General / Mods / World & progress navigation.
- Exact balance editing and a title for a separately saved, backed-up copy; scenario/equipment data remain untouched.
- Shared notifications for independent license-export/editor feedback.
- Research complete for a Workshop browser; direct installation needs a supported standalone Steam integration. See SAVEGAME_EDITOR.md and WORKSHOP_BROWSER_FEASIBILITY.md.
- Career-to-Sandbox conversion is deferred pending complete migration rules and native verification.
