# Savegame editor and snapshot diagnostics — BETA

See the [v0.1.12 compatibility checks](RUNS_AND_COMPATIBILITY.md). General and Mods remain the stable editor routes; each additional route is explicitly marked BETA. This document distinguishes supported edits from saved information and deferred simulation features.

## Available pages and edits

| Page | Available now | Boundaries |
| --- | --- | --- |
| General | Snapshot title and exact integer-backed balance | Per-field confirmation; one reviewed new snapshot. |
| Mods | Validated additions and unused removals; immediate Required by protection for active/pending manifest dependencies | Installed but inactive packs do not block removal. SDK version/hash/content validation remains authoritative at Review. |
| Overview — BETA | Actual inventory counts, balance and evidence-based findings | Snapshot data, not live monitoring or a universal health score. |
| Services — BETA | Service unlocks, control-plane replica targets, DB failover/retention, VM anti-affinity, CDN compression/TTL, LB algorithm/health interval, Functions distribution, Kubernetes pod density | Only recognized saved fields/types. Scenario minimums remain; existing unlock removal is guarded. Targets do not create capacity or prove healthy placement. |
| Hardware & parts — BETA | Searchable devices and linked parts; supported names, condition, wear, server headroom and CPU overcommit | No device creation/deletion, topology rebuilding or automatic repair. Condition and stored component status are separate. |
| Network — BETA | Saved switches/gateways/EDDs/cables/link groups and linked devices; supported names, firewall and automatic Layer 3 setting | No speculative rewiring, routes or fabric repair. |
| Customers — BETA | Customer/workload records, supported customer names/pricing multiplier and growth-approval policy | No creation/deletion of contracts or workloads, financial-history rewriting or invented availability. |
| Snapshot diagnostics — BETA | Duplicate/dangling references, unsupported layouts, saved condition/power findings, service configuration and known placements | Missing/unknown data remains unknown; no game process access. |

Every editable field starts locked. Edit opens one draft; Reset cancels it; Save validates and stages its value; Restore original value removes a staged change. None of these buttons writes the player source. All pages feed the same Review changes / Save snapshot pipeline. An open draft blocks review/save; changing a field invalidates the previously reviewed plan.

The writer rebuilds its field catalogue from the source, validates IDs/types/ranges/options and changes only recognized paths. Numeric map keys and unknown nested values are preserved. Untouched root values retain their original bytes; modified roots are encoded semantically. The combined plan preserves active registrations except explicit validated mod changes, sets the durable modded marker, rechecks source/metadata and publishes only a unique copy, verified backup and receipt. New metadata carries the actual save time/version.

## Evidence and limits

The parser reads bounded named MessagePack sections and resolves saved entity IDs. It counts pool.hosts, not the number of properties in pool. Compact records without a verified field layout are reported, never guessed. Native tests generate a private populated scenario with servers, switch, gateway, EDD, rack, customers and lifecycle components. Every exposed edit is written, loaded again by the installed original runner from an owned profile and compared to its planned value. Source fixtures remain unchanged. This validates native serialization/reload, not extended gameplay balance or all future save versions.

Legacy conversion is an explicit Create compatible copy action. Recognized old CSIM envelopes, including the verified versions 51 (byte 0x33) and 58 (byte 0x3A), enter the native runner only as owned copies. The initial route accepts unmodded built-in scenarios, verifies the resulting CSIM version and structure and unchanged money/scenario/time/site, and keeps player files untouched. Unsupported or failed selection never enters the editor. A converted copy records its actual new save time/version.

The selected savegame and snapshot header show Last saved using metadata saved_at when available, with filesystem time only as a fallback. It is not inferred from the screenshot/copy date.

Career-to-Sandbox, map/day/chapter changes, hardware generation/removal, repairs, network topology mutation, customer contract/workload reconstruction, engine capacity projections and full fault-domain/SLA diagnosis remain deferred. They need coordinated engine rules beyond changing a raw scalar.

Private evidence lives under review/beta-editor-2026-12-04 and review/csim3-2026-12-04 and is not committed with player data. Public developer Diagnostics remains disabled; Snapshot diagnostics is a separate pure-save BETA feature.

## Historical assessment before this implementation


Assessment for the local v0.1.3 workspace. Evidence: a read-only structural survey of an owned native CSIM version 68 sandbox, the installed SDK snapshot/command contracts and official Uptime documentation. The surveyed fixture has 252 named root fields; this is not a fixed schema guarantee for every save/version. No additional player worlds were opened. Proposed features below are not implemented or certified by finding their fields.

## Data present and useful product features

| Area | Observed save data | Useful interface | Editing recommendation |
| --- | --- | --- | --- |
| General and finance | Cash, revenues/costs, financing/debt, financial history, scenario/thread/site identity | Balance editor and financial summary | Title/cash already supported. Debt and cumulative accounting need coordinated rules. |
| Service access | unlocked_services, config.service_investment, progression | Per-service enabled state, prerequisites and available service lines | Good next editor feature. Validate class IDs and scenario gates; do not disable services with existing workloads. |
| Service settings | service_settings: functions, vms, lb, db, cdn, k8s; business_policy | Grouped service controls with valid options/ranges | Strong near-term candidates after native round-trip tests. |
| Service resilience | service_control_planes and service_control_plane_replica_overrides, service control-plane configuration, units/workload placements | Configured versus achieved resilience, host/AZ placement and capacity | Change supported configuration, never fake healthy replica instances. Respect scenario/SLA minimums. |
| Hardware | pool.hosts, switches, racks, gateways, EDDs, appliances, modules, ports, cables and power-related state | Searchable inventory with model, placement, owner pack and per-device detail | Read-only first. Creating/removing hardware changes IDs, wiring, allocation and ownership. |
| Parts and maintenance | components, spares, pending orders, work orders, incidents and lifecycle configuration | Per-part age/condition, failures, repair/replacement state and expected completion | Diagnose first. A health reset alone is not a validated repair. |
| Network and facility | Regions/AZs, host pools, VRFs, subnets, LAGs, switch pairs, ports, patch panels, peering and uplinks | Topology, isolation, single points of failure, missing paths, power/feed relationships | Display and diagnose first; topology mutations require coordinated references. |
| Customers/workloads | Customers/prospects, units, VM allocations, service dependencies, growth requests and histories | Affected customers, requested/provisioned capacity, blocked placements and commercial impact | Individual raw edits risk orphaned workloads/contracts/accounting. |
| Progress and scenario | Quest/catalog/progress, chapters, event flags, game_rules, game_status, progression and simulation clock | Explain scenario restrictions and current progress | Map/time/chapter edits and Career-to-Sandbox remain deferred. |
| Mods/integrity | Registry, durable modded flag, mod runtime, referenced content and versioned layout | Existing Mods editor plus missing-pack/unknown-content checks | Preserve validated add/unused-removal workflow and unknown fields. |

## Parsing and detection design

The existing save decoder already scans every named MessagePack root field, rejects duplicate root keys/trailing data and records the exact byte span of every value. It currently retains only a small summary in the UI. Reuse these spans to decode requested sections on demand into bounded, version-aware domain models; do not make a whole-save JSON rewrite the basis of the editor.

1. Detect the envelope, enforce byte/depth/count bounds and match each supported section's shape. CSIMC/CSIMD identify formats, not a complete game build. Use metadata when available and actual required-field/type fingerprints; unknown shapes stay explicitly unsupported.
2. Define separate readers for pool.hosts, components, unlocked_services, service_settings, service_control_planes/replica overrides, workloads, topology and finance. Preserve numeric map keys, exact integer money/time, unknown enum values and distinctions between absent/null/empty/zero. Compact sequence records require an explicit verified layout; never guess their field order.
3. Build bounded ID indexes for hosts, components, racks, zones, services, workload units and customers, then resolve their references. Report dangling/duplicate IDs as findings; do not silently discard them. Example: the sampled pool is a map with eleven properties, not eleven servers; the host inventory is its hosts array.
4. Identify model/SKU specifications and units from the exact game/mod catalogs associated with the save. An unresolved model is unknown capacity, not zero capacity. Keep saved IDs/state distinct from derived SDK display views.
5. Run explicit read-only diagnostic rules over the joined graph. Examples: fewer known replica placements than the configured target; all known replicas sharing a fault domain; a saved failed part; a missing host reference. Differentiate a configured target from realized placement and a stored event from a current live event. Do not equate configuration counts with proven health.
6. Cross-check typed readers and derived rules against native snapshot outputs from the same authorized owned fixture/build, without advancing simulation time. A native helper can supply engine-calculated projections on an isolated copy when available; the original must not be loaded and pack identity/version must be validated. Unsupported sections should degrade individually and visibly.

A useful analysis result model includes snapshot hash, parser/profile version, per-section support status, typed inventory, configuration, findings and evidence references. Every finding should name the relevant entity/field, severity and whether its value is stored, derived or unresolved. Keep the read-only analysis layer independent of the reviewed write plan. Test CSIMC/CSIMD, converted legacy copies, named/known compact records, missing optional fields, new enum values, unresolved packs/SKUs, bad IDs, bounds and stale-result rejection. Native parity tests need populated synthetic fixtures, not only an empty sandbox.

## Concrete service controls worth implementing next

The synthetic save directly contains these service-setting groups. The SDK also documents corresponding native commands, providing a better validation path than guessing save internals:

- Service investment/unlocks: InvestInService; the save contains unlocked_services and configured investment rules. Native investment is not the same as a free editor unlock: pricing/progression effects must be specified and tested separately.
- Per-service control-plane replica configuration: SetServiceControlPlaneReplicas. Show current target, minimum and realized placement separately. Examples in the official HA guide are one replica versus two/three; do not treat these examples as a universal validated allowed range.
- Database: automatic failover and default backup retention.
- Virtual machines: anti-affinity and reserved headroom where supported. The sampled raw save contains anti-affinity; reserved headroom is exposed by the SDK view and must be mapped/version-gated rather than assumed to have the same raw field.
- CDN: default cache TTL and compression.
- Load balancers: algorithm and health-check interval.
- Functions: distribution/load-balancing strategy.
- Kubernetes: pod density limit.
- Business policy: automatic approval of customer growth.

These are candidates for bounded controls, per-field locking, an explicit combined review and a new protected snapshot. Validate supported enum values, limits, original layout, scenario minimums and native reload behavior before enabling writes. Warn about increased resource demand instead of promising that a configuration change creates capacity.

## A useful snapshot diagnosis experience

A proposed Overview page should answer what needs attention and why, with severity, affected entities and a drill-down. It should not be a list of raw root fields or a universal green health score.

1. Overview: snapshot identity/date/day, service access, hardware counts, major capacity constraints and highest-impact findings.
2. Services: enabled state, control-plane target/minimum/placements, host/AZ distribution, capacity and affected workloads. Explain configured redundancy separately from working redundancy.
3. Hardware: sortable/filterable device inventory by location, model, component condition, power/maintenance and owning mod. Open a device to its actual parts and repair/replacement state.
4. Network and power: trace saved dependencies and identify provable single points of failure, disconnected equipment, unavailable feeds and shared fault domains.
5. Customers and capacity: connect a finding to affected customer/workload IDs, requested versus provisioned resources and available historical metrics.
6. Save integrity: duplicate/missing IDs, orphaned references, unavailable mods/SKUs, unsupported schema sections and inconsistent configuration. Report evidence; do not automatically repair.

Every result needs provenance: **stored in this snapshot**, **derived from known data**, or **not determinable**. Snapshot diagnosis is not live monitoring. The raw save and SDK snapshot view are different representations: health percentages, capacity/headroom and reachability may be calculated by the engine from saved state plus the matching catalogs. Missing data must not silently become zero/healthy. An optional native analysis should use only an isolated working copy and record that Load can upgrade it; never run the simulation on the player source merely to display diagnostics.

## Delivery order

The current correction keeps General and Mods, removes the non-editable World & progress placeholder and shares one Review changes / Save snapshot footer. Next proposed increments: read-only Overview and Hardware/Parts, then Service access/settings, then service/topology diagnosis. Keep edit plans and analysis modules separate, with one common snapshot identity and one protected write pipeline.

## References

- Installed SDK: generated commands.rs and snapshot.rs, plus schemas/snapshot.v1alpha1.schema.json. Snapshot views are evidence for engine-facing data, not proof of an identical serialized save field.
- [Services and customers](https://wiki.playuptime.com/companion/views/services-and-customers)
- [Control-plane HA](https://wiki.playuptime.com/core-concepts/services/control-plane-ha)
- Private structural survey: target/save-structure.json; do not commit generated worlds or player data.
