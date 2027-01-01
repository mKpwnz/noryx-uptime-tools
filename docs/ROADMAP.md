# NORYX | Uptime Tools roadmap

## v0.2.1

- [x] Raise the maximum update package size from 128 MiB to **512 MiB (536,870,912 bytes)** per file. Apply the same inclusive limit in release packaging, metadata checks, streamed downloads, integrity verification and recovery. Remove the older 32 MiB alias requirement. Older clients do not constrain new packages.
- [ ] Test Windows and Linux at the limit and one byte over. Cover fragmented transfers, interruptions, retries, checksum failures and rollback after a failed restart. Keep manual downloads available. Clients running v0.2.0 still enforce 128 MiB until they install the new updater.

## Rack Studio backlog

### v0.2 · Islands redesign

- [ ] **Keep components visible after mod updates.** Reproduce the case where a mounted component disappears until its style is selected again. Verify that a catalog refresh and reopening the design both restore the matching model and style automatically after a compatible mod update. Preserve placement and labels. Flag missing or ambiguous variants without silently substituting another SKU.
- [ ] **Select hardware from the rear and open sides in 3D Design.** Left-click to select the visible component and right-click to open its context menu from the front, rear or either open side. Check multi-U devices and oblique views. Closed side panels must block clicks through them. Camera angle must not change the mounting side.

### v0.2 · Rear covers and clearance

- [ ] Give the flat designer and interactive 3D view one **Front / Rear** mounting selector. Keep U1 at the bottom, mirror the rear rail order, and keep the same selected unit when changing sides. A catalog image flip only changes the thumbnail. Orbiting the camera must never change where a click mounts hardware.
- [ ] Store the face per placement and key selection, movement, hit testing, group operations and undo by face and U. Read existing designs as Front. Version the portable formats before storing two devices at the same U. Preserve side and spacing through project, rack and template import, duplication and export.
- [ ] Use a single clearance calculation for both views. Reserve every U covered by a server on both sides. A shallow switch can share its U with an eligible rear cover if chassis depth, cover intrusion, rail spacing and connector clearance permit it. Reject deep switches and unknown fits with a reason. Check all units of multi-U items and both placement orders. Block overlaps on the same side.
- [ ] On hover and drag, mark unavailable U positions and obstructed ports. Show the blocking device, side, U range and reason. Use the actual connector locations where known. Preserve live ports and cables. Unknown geometry must not be presented as clear. Rotate the actual cover to the rear rail in 3D, including labels and selection.
- [ ] Verify which cover SKUs allow rear mounting in an isolated runner fixture. The installed SDK snapshot schema `CableManagerView.face` distinguishes Front and Rear for blanks. Other units report Front. A cable manager or guide does not qualify solely by name. The current Tools `RackItem` request in `plan/rack.rs` sends delivery, rack and start U without a face. Require proof of the face after purchase and reload before enabling save placement. Never silently relocate a rear design to the front.
- [ ] Test an eligible cover behind a short switch, a server, a deep switch, a blocked port, a missing depth, adjacent free units, a 2U overlap, drag, undo, old files and fresh reload. Compare occupancy and device identity between both designers. Verify placement price and unchanged existing equipment on synthetic snapshots.

- [ ] Validate the v0.2.0-rc1 **3D Design** experiment, including groups, templates, style families, batch replacement and multi-angle selections, with users before integration. Check rail targeting at different zoom levels, dragging multi-unit devices, collision hints, preset locks and undo across views.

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
