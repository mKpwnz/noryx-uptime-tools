# Mod Explorer and snapshot analysis · v0.1.5

## Browse local hardware

1. Open **Mod Explorer**. The app scans the local and Workshop folders configured under **Settings**. Refresh the catalogue with the circular arrow or Ctrl+R.
2. Select an installed mod to open its hardware list. **Back to mods** restores your package search. The hardware filter only searches the selected mod. Search across the package name, identifier, hardware ID, description and specifications. Try `arm64 10g` or `qsfp28`.
3. Drag with the left or middle mouse button to orbit through a full revolution. Hold **Shift** while dragging to pan. Use the wheel or **Ctrl** + drag to zoom. **Fit** recenters the current angle. Double-click to reset the camera. **Markers** shows saved indicator locations, independent of live device state.
4. **Mod details** lists its source, declared requirements and local conflicts. With a snapshot selected, it also compares saved versions and shows reverse dependencies that can be resolved from matching installed manifests. Installation alone does not mean a mod is active in the save.

**Browse Steam Workshop** opens the official Uptime Workshop with the current search terms. An individual item link appears when its ID can be resolved. Subscriptions remain in Steam. Use **Savegame editor → Mods** to prepare a change to a specific snapshot. The editor still performs its own strict validation.

## Preview format and limits

The local reader supports `hardware/hosts.json` and `hardware/switches.json`. It looks for `art/models/<id>_render.glb`, then a matching proxy when the render file is absent. The preview supports GLB 2.0 with one baked mesh, float vertices and normals, indexed triangles and optional embedded PNG base colors. It uses simplified studio lighting. External files, transformed scene graphs and animated models are outside this preview. A model failure leaves the package data accessible.

The scanner bounds the number of roots, directories, models and file sizes. A bad manifest is reported separately. The GPU path uploads geometry and mipmapped textures once per model. The same 4× MSAA and contact shading apply during navigation and at rest. For viewports up to 1.4 megapixels and 3072 pixels per axis it also renders at twice the physical size per axis before resolving the frame. The output is capped at six megapixels and 4096 pixels per axis. The software fallback is identified below the model. A single background worker renders the selected model, coalesces camera updates and discards results for old selections.

## Inspect a snapshot

- **Overview** lists inventory counts and recorded open incidents. Confirmed causes exclude cleared and ruled-out entries. A direct customer link comes from a saved ID. An empty list of affected customers does not by itself rule out an incident.
- **Services** show the original host, rack and availability zone when a complete mapping is present. A replica target is a configuration value. A shared rack or zone indicates exposure to the same outage, without proving an outage occurred.
- **Hardware & parts** shows the lowest recorded condition among linked parts. The saved status can still say Healthy. **Network** distinguishes power cables from other links and reports saved endpoint indices. WAN capacity sums subscribed lines. **Customers** shows service targets, rates and outage time. Rate filters use Gb/s.
- **Business → Workloads** lists saved units and customer service requests. Use the filter icons for **Type**, **Customer** and **Server** to search and select multiple saved values. The unit product identifies the service. Saved placements link to servers, and the resource footprint supplies allocated vCPU, RAM, disk, IOPS and GPU information when recorded. A backing VM allocation is counted only once. Open a customer to see a full-page workload table with independent filters. Switch to **Settings & contract** for editable fields, service targets and saved terms. The back button restores the originating list. Open a workload for its resource panels and links to the recorded server and customer. A server has its own Workloads table with customer filters. Follow the back buttons to retrace the path without closing the editor. Device pages keep part badges and editable settings under Overview and list saved properties under Details. Large workload IDs are preserved as text. These are reservations, not instantaneous utilization. Customer details link back to the same entries. An unmatched request does not prove that the service is offline. Missing data stays unknown. The view is read-only and limited to 4,096 units and 4,096 requests.
- **Snapshot diagnostics** lists warnings first and pages through affected records. Missing measurements stay unavailable. Analysis uses the loaded snapshot and does not simulate changes or infer live health.

Where an existing staff policy supports it, **Automatically evacuate stranded workloads** is available on Overview. **Edit** unlocks a field, **Apply** stages it and **Restore original value** reverts it. **Review changes** and **Save snapshot** remain the shared path to a separate copy. The native synthetic round trip verifies persistence. It does not evaluate how the policy performs over time.

## Developer checks

Build the local Windows preview with `cargo build --locked --release -p noryx-uptime-tools --features dev-build` after preparing the notices file. Run the shared table tests with `cargo test --locked -p noryx-ui --features catalog --lib`. The optional ignored test `explorer::preview_packs` reads an explicitly supplied `NORYX_PREVIEW_PACKS` root and writes example frames only under the local target directory. Do not commit generated models, screenshots of private paths or save data.
