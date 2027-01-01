# Savegame editor — v0.2.0-rc3

The Savegame editor and Rack Studio share a disk cache of hardware previews in the application folder. Unchanged previews load again after a restart. Select hardware to see the front of the device in Properties. Column filters remain visible beside sorting controls.

Use the folder list on the left to choose a savegame. The magnifier opens a search field. Hover over a folder to see the balance, map and save details. The main panel shows the latest summary and a separate row for each snapshot. Select **Open** on the desired row. Hover over the row for its scenario, balance and mod status.

Drag the gap before **Properties** on Hardware & parts to change its width. Double-click the gap to restore automatic sizing. **General** shows the map, day, save format and time. Shortcuts open the overview, mods and hardware pages. The arrow beside the snapshot title returns to the list. Select the pencil to edit a field, then confirm or cancel the individual change.

Use **Source update → Savegames** from any main workspace to reload the configured save library. Tools checks whether the open snapshot has changed on disk. A changed snapshot with pending edits stays open with a warning. A refresh also clears any pending rack purchase review. **Mods** and **Sandbox options** have separate refresh commands.

The savegame list can show **All**, **Stable** or **Beta**. Tools reads Beta runs from `saves/branches/beta` with its own `threads.json`. Identical thread IDs on different branches stay separate. Edited variants stay beside their source snapshot. The selector does not change your installed Steam branch. Version and structure checks apply to both branches.

Choose a savegame and snapshot. Selection becomes active only after a successful read; unsupported/failed reads leave the snapshot list available. A successful selection starts on General. The selected sidebar header includes Last saved.

## Compatibility mode

Open a snapshot to see which fields are available. For newer formats, **General** flags compatibility mode. **Snapshot diagnostics** lists unavailable fields and can expand additional saved sections. A service page explains unavailable settings next to its working controls. An unfamiliar or out-of-range value stays untouched. If a core check or native version check fails, the snapshot list remains usable beside a read-only inspection when the named data can be decoded.

**Mods** matches saved IDs, versions and SDK hashes before resolving identical copies by source. If an exact match is missing, use the matching files before changing the registry. **Use this copy** selects between alternate installations for an addition. Unstage an addition before changing its source.

## Pages

- **General:** snapshot title and exact USD balance, with up to eight decimal places. Balance range is -1 to +1 billion USD.
- **Mods:** validated hardware-pack additions and unused removals. Dependencies from the effective active/pending manifest graph show Required by protection immediately. SDK version/hash/content validation remains part of Review.
- **Overview — BETA** shows open incidents, recorded causes and affected customers. You can change automatic evacuation of stranded workloads when the save supports it.
- **Services:** a navigation group containing independent BETA pages for CDN, Databases, Functions, Kubernetes, Load balancers, Object storage and Virtual machines. Each page shows only its own saved settings, unlock and replica configuration directly, without another disclosure.
- **Hardware & parts — BETA:** search by name, ID, model or linked owner, expand actual details and edit supported device names, component condition/wear and host policies. Components opens the linked parts of a device.
- **Network — BETA:** supported saved topology information, names, firewall and automatic Layer 3 settings.
- **Customers — BETA:** saved customer/workload information, supported names, pricing and growth policy.
- **Workloads — BETA** lists reservations, server placements and unmatched requests. Filter by type, customer and server. This page is read-only.
- **Snapshot diagnostics — BETA:** known references, unsupported layouts and saved-state findings. Unknown is never assumed healthy.

The editor sidebar groups routes under Snapshot, Services, Infrastructure, Business and Diagnostics. BETA marks individual experimental routes, never a generic BETA Tools group. General remains the initial route. Every new sidebar route is marked BETA. Snapshot diagnostics reads the selected file; it does not enable developer live-process Diagnostics.

## Editing and saving

Fields start locked. **Edit** opens a draft and **Reset** cancels it. **Apply** validates the value and stages it for review without writing a file. **Restore original value** removes the staged change.

All pages share one action bar. **Review changes** lists the source, the new snapshot title, the changes to each field and the mods being added or removed. Cancel keeps your staged edits. **Confirm review** validates the combined plan without writing a file. An open draft blocks review and saving. Any further edit invalidates the plan. **Save snapshot** creates one unique copy with a verified backup and receipt, then selects the new snapshot. The application rechecks the original before writing and keeps it unchanged.

Supported field paths/types/ranges/options are rebuilt from the source. Untouched root spans retain their bytes; edited roots retain unknown values semantically. Unknown or compact schemas without a verified mapping are not editable. Edited copies retain a durable modded marker. New metadata has its actual save time/version.

Choose another snapshot clears the selected snapshot and staged edits while preserving the run. Back to savegames clears both run and snapshot selection.

## Native compatibility copies

Recognized old envelopes, including the verified save versions 51 (byte 0x33) and 58 (byte 0x3A), offer Create compatible copy when Uptime is available. Only an owned copy enters the original private runner, because native Load can upgrade its input in place. The result must pass the [current CSIM and structure checks](RUNS_AND_COMPATIBILITY.md) and retain exact cash, scenario, simulation time and map. The original save and metadata remain unchanged.

The initial converter accepts unmodded built-in legacy scenarios. Registered/modded/custom scenarios require their proper game-side migration. No header is relabeled. CSIM 32 is a candidate for the native copy action only. A successful native migration of that historical version has not been verified. The isolated publication probe writes only beside its own source inside the project, never beside the player file.

## Limits and verification

A replica target does not create resources or prove achieved redundancy. Condition is independent of stored failure/repair state; changing it is not an automatic repair. Existing service unlock removal stays guarded. Career-to-Sandbox, progression/map/time, hardware generation/removal, topology rebuilding and contract/workload reconstruction remain deferred.

Populated synthetic native fixtures cover every exposed field through write/load/save comparison, alongside parser/preservation, UI input, shared-plan and dependency tests. This is native round-trip evidence, not certification of every world, future schema or long-running gameplay consequence. Windows is the local review target; Linux distribution validation remains a release step.

See [SAVEGAME_CAPABILITIES.md](SAVEGAME_CAPABILITIES.md) for field scope and evidence. Private fixtures/reports/captures remain under review and are not committed with player data.

## License export

View licenses opens the version-matched complete license-text file on GitHub. Its shared notification does not change App updates text. Essential local attributions remain available through --licenses.

## Snapshot overview and service access

Snapshot cards show their save date and customer count between the title/day
and status/balance rows. Missing counts remain unknown; a known zero is shown as
zero. Supported snapshot parsing can fill absent metadata in the background.

Each service page exposes its access/unlock and replica controls first. All edits
retain individual field locks and the combined review/new-snapshot flow. Sidebar
badges show decoded inventory/customer/network/finding counts where available.

## Compact service settings and inventory tables

Service access/unlock, control-plane targets and other service options use separate
settings islands. Boolean values use the same shared switch while locked and editable.
Use **Edit** to unlock one field, then **Reset** or **Apply**. Confirmed values feed the
single Review / Save snapshot pipeline. Scenario-enabled services remain enabled
by their scenario; supported explicit unlocks can be added to locked services.

Hardware & parts, Network and Customers use the shared typed DataTable. Name,
type, recorded status and details support
sorting/filtering; Type offers individual enum choices. Search narrows the rows.
Select **Open** or double-click a record to see its detail page. Each field
stays locked until you choose **Edit**. Use **Back** to return to the list.
See [Workloads and snapshot analysis](MOD_EXPLORER.md#inspect-a-snapshot)
for customer and server placement details.

Savegame cards now include the latest snapshot's date and customer count, just
like snapshot cards. Counts are never added across snapshots. Unknown remains a
dash; supported missing metadata can be decoded in the background.

## Snapshot Diagnostics: what triggers a check

These checks inspect saved data, not a running simulation or guaranteed SLA:

| Check | Trigger / evidence |
| --- | --- |
| Envelope | Supported numeric CSIM version and successful named decode |
| Inventory coverage | Recognized collections/records; unsupported or truncated previews are limitations |
| Condition | Recorded condition below 50%, including a real recorded zero |
| Lifetime | Recorded wear has reached a positive recorded rated lifetime |
| Device state | Recognized Failed/Faulted/Broken/Offline/Down/Dead enum text; maintenance is separate |
| Power | Explicit saved powered=false flag; may be intentional |
| Saturation | Explicit saved fabric_saturated=true flag |
| References | Stored links without decoded targets / duplicate identities; incomplete layouts limit coverage |
| Customers | Explicit saved breach/probation flags |
| Mod/capacity checks | Marked unavailable here; installed dependencies use Mods/Review, capacities/SLA need the engine |

Each check shows inspected count and Passed / Attention / Unavailable. Missing
measurements never count as a healthy zero. Findings retain record-specific
condition, power, identity and layout evidence. The view describes the original
selected snapshot; staging a value does not run a new simulation.

Checks retain the primitive value type: a text value resembling a number or a
Yes/No label is not accepted as a measured number/boolean. Affected condition,
lifetime, state, power, saturation and contract records link directly to the
corresponding detail pages. Page through the results for more affected records.
Filter and search state resets for a new snapshot.

## Devices and installed parts

The Hardware table contains devices, not individual PSU/fan/disk rows. Its sidebar
count matches those devices. The device page shows one shared semantic badge per
owned component/module, linked by saved entity identity. Click a badge to inspect or edit
that part. Field locks and the central Review/Save actions remain available.
Unassigned parts stay separately accessible. Actions in table rows use XS (24 px).

Colors describe saved data (and confirmed field drafts), not a live simulation:
green = condition at least 80% or a recognized healthy state; yellow = condition
above 0% and below 80%, recognized degradation or exhausted rated lifetime; red =
zero condition or an explicit broken/failed state. Failure takes precedence.
Missing/unsupported values stay neutral grey. Tooltips show the state/condition.
These presentation thresholds do not replace the engine's behavior or diagnostics.


## Record pages and inventory display

On device pages, **Overview** groups installed parts and editable settings.
**Details** lists saved properties. On servers, **Workloads** shows the recorded
placements and lets you open a workload or follow it to a customer. Part labels
restart per device and type (CPU 1, CPU 2; PSU 1, PSU 2), retaining the actual
saved identity internally. The table hides record IDs, fills its Details column
and uses a narrow blue XS Open action without a trailing filler column.
Boolean controls use the shared switch, locked until Edit. Traffic values select
b/s, kb/s, Mb/s, Gb/s or Tb/s and show two decimals; source/edit precision is kept.
Review/Save dialogs disable the outer scroll layer and give both islands their
own visible scrollbar only on overflow. Planned diffs use normal padded surfaces.
Snapshot diagnostics has a BETA sidebar badge without a count badge.


## SFP extension modules and numeric editors

Mounted extension modules resolve the saved mount.owner identity, with mount
family/slot and SKU model/port details retained. They appear in their device's
parts badges. Unknown owners and spare modules remain explicitly unassigned.
Numeric editor fields use the shared NumberInput with range/syntax checks plus
the existing final field/save validation. Cash retains exact 1e-8 USD precision;
seed stepping uses integer arithmetic through the full u64 range. Text, NaN,
infinity, fractional integers and values outside the field's range are rejected.
Incomplete drafts stay unconfirmed and cannot enter Review/Save.

The global status bar shows a compact selected-snapshot SHA-256 badge only on
the Savegame editor page with a successfully selected snapshot. Clicking
copies the complete source-file hash and shows a shared notification. The hash is
computed once when decoding, remains unchanged while staging edits and disappears
when the snapshot is deselected. It identifies save-file bytes, not sidecar text.
