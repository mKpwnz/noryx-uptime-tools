# Mod Explorer and snapshot analysis · v0.2.0-rc3

**Mod Explorer** now computes face normals for GLB parts that omit them. Modular Collection previews such as MC-B11 retain the original textures and colours.

## Browse local hardware

1. Open **Mod Explorer**. Tools reads the shared local and Workshop catalog in the background at startup. Use **Source update → Mods** or Ctrl+R after changing packs. This also resets the New run selection.
2. Expand **Sources**, choose **Vanilla** or a specific local or Steam source and expand a category such as **Blanking panel**. Tools reads specification metadata automatically, prioritizing expanded sources. A pending count shows an ellipsis. Only selecting a product loads its mesh. Try `arm64 10g` or `qsfp28`. Clear search to return to the previous tree.
3. Drag with the left or middle mouse button to orbit through a full revolution. Hold **Shift** while dragging to pan. Use the wheel or **Ctrl** + drag to zoom. **Fit** recenters the current angle. Double-click to reset the camera. Click the cube for a top view. The dotted background stays visible. Use the image control to change rendering resolution. **Properties → Markers** shows saved indicator locations, independent of live device state.
4. **Properties → Details** lists its source, declared requirements and local conflicts. With a snapshot selected, it also compares saved versions and shows reverse dependencies that can be resolved from matching installed manifests. Installation alone does not mean a mod is active in the save.

An individual Steam Workshop link appears in Details when its ID can be resolved. Subscriptions remain in Steam. Use **Savegame editor → Mods** to prepare a change to a specific snapshot. The editor still performs its own strict validation.

## Vanilla models

Choose **Vanilla**, expand a category and select a product. For rack hardware, **Properties** reuses the catalog image from Rack Studio. The 3D viewer resolves original Vanilla material textures at rack quality. **Uptime model** means the viewer is showing the installed game’s original static geometry. Studio lighting and the appearance of materials such as perforated metal may differ from the game. **SDK sketch** uses the dimensions and connector counts supplied by the SDK. It illustrates the layout. Items without a verified shape have a technical preview.

Tools checks product identifiers and hardware details before opening the matching static model. For example, SIEM and a Security Gateway share a port layout, so the appliance type and rack height must also match. Cables show a labeled end where the connector can be identified. The cart and its kits appear separately.

Tools reads supported, unprotected game resources in memory on demand. It uses static geometry, placement, palette colors and supported material properties. Unsupported geometry, conflicting matches or a protected package leave the sketch or specifications available. Tools runs no game scripts, scenes or shaders. It provides no asset export, disk cache, download or file URL. The application ships without game art.

If you have your own reference GLBs, open a chassis and use **Details → Choose model folder**. Select a folder containing `hosts` and `switches`, or either folder directly. **External reference** identifies the session-only override. **Clear** restores automatic previews. Reference models may differ from the installed game.

### Windows model coverage

The v0.1.10 test used the installed Windows version of Uptime 0.2.1. **93 of 120 catalog entries** rendered from game data. Several products share an enclosure or a connector. These counts describe products, not distinct meshes. Other installations may return a different catalog.

| Category | Direct 3D previews | What you see |
| --- | ---: | --- |
| Servers | 24/24 | Installed chassis |
| Switches | 17/18 | The 4-Slot Aggregation Chassis retains its SDK sketch |
| Appliances and gateways | 6/6 and 5/5 | Includes SIEM and Security Gateways |
| Starting EDDs | 5/5 | Matched by WAN port count and speed |
| Patch panels | 4/4 | RJ45 and LC in both sizes |
| Cable managers and blanking panels | 4/4 and 3/3 | Includes the brush panel |
| Racks | 2/2 | 24U and 42U |
| NIC modules and cable routing | 2/2 and 1/1 | Shared two-port SFP housing and J-Hook |
| Mobile equipment and kits | 1/1 and 2/2 | Bare Crash Cart, Field Diagnostics and UPS Bridge separately |
| Cables | 17/21 | Two copper ends, six DAC, six AOC, one IEC C13 and two LC duplex variants. Generic OM3, OM5, OS2 400G and Console lack a confirmed end in this catalog |
| Spares | 0/14 | No unique SKU geometry for CPUs, DIMMs, disks, power supplies or individual fans |
| Uplinks and peering | 0/6 and 0/2 | Service specifications |

The 4U wall rack, 48U rack, two shelves, tray sections, breakout assemblies and Operations Center props have no distinct matching product in this catalog. A visible fan blade does not identify a complete replacement fan. Only catalog entries with a matching product or a clearly identified end are eligible. An unavailable preview leaves the specifications accessible.

### Uptime Tools acceptance

Use the Windows candidate with **Mod Explorer → Sources → Vanilla**. No save, installed mod or model folder is needed.

1. Open a server and an MLAG switch. Rotate, zoom and use **Fit**. Switch to the 4-Slot Aggregation Chassis and check the sketch label.
2. Compare SIEM and the 1U Security Gateway with the same ports. Check a 4×200G EDD, a gateway, a brush panel, a blank, an LC patch panel and both racks. Check front and rear colors.
3. Open the Crash Cart, then each kit. The cart should omit both kits. Each kit should appear on its own. Check a NIC module and the J-Hook.
4. Inspect a DAC, an AOC, Power and OM4. Check the connector, IEC C13 and LC duplex captions. Select Console and a spare fan. Check that the previous image disappears and the specifications remain readable.
5. Quickly alternate products while a model loads. Confirm the final title, caption and model agree. Return to Sources and reopen Vanilla. No folder prompt or export action should appear.

## Preview format and limits

The Vanilla catalog reads product families from Uptime, additional chassis from the SDK and starter EDD specifications from private templates. A listed item may be unavailable to buy on a given map. SDK-only chassis are marked in their description. Packed game art stays in the game. When no local model is available, the technical preview shows specifications directly.

The local reader supports `hardware/hosts.json`, `hardware/switches.json` and `hardware/cable_managers.json`. It looks for `art/models/<id>_render.glb`, then a matching proxy when the render file is absent. The preview supports GLB 2.0 with one baked mesh, float positions, optional float normals, indexed triangles and optional embedded PNG base colors. The viewer uses vertex colors, base color and metallic/roughness factors, with GGX lighting on the GPU. External texture files, transformed scene graphs and animated models are outside this preview. A model failure leaves the package data accessible.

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
