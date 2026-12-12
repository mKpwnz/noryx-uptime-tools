# NORYX | Uptime Tools roadmap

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
