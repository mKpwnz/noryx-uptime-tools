# New runs, catalog and save compatibility · 0.2.2

## Start a game

1. Close Uptime before writing to its save folder. Under **Settings**, check the game and mod locations.
2. Open **New run**. Filter by Vanilla, Local or Workshop in the sidebar. On the right each group identifies its package, version and source. Browsing reads scenario declarations without running mod scripts.
3. Pick a scenario to open the two mod lists. **In this run** includes the scenario package and required dependencies. Tools prefers a single compatible copy in the same folder. If several copies match, choose the source. A missing requirement blocks this run. **Back to scenarios** clears the run name, extras and Lua permission.
4. Use **Installed mods** to add optional packs. **Reset extras** restores the scenario defaults. Review the listed scripts and choose **Allow Lua for this run** only if you trust every pack. Name the run or leave the name blank. **Create savegame** verifies the selection and starting world. Keep the matching packs installed for play.
5. The existing **New sandbox** tab offers custom map, cash, seed and EDD settings. The MMR EDD restriction remains in place.

### Refreshing the list

Tools scans the configured roots once in the background. The editor, Mod Explorer and New run share that result. Model loading and native verification remain separate. Use **Refresh mod list** after installing, updating or removing packs. The button rescans the known roots, including newly created default directories under known Steam libraries. Restart Tools if you add an entirely new Steam library. Finish or undo pending mod edits before refreshing. A successful refresh resets the New run selection and invalidates earlier previews, reviews and pending background results.

The installed SDK and runner must accept the selected mods. Tools supports content packs, combined content and Lua packs, and standalone Lua mods. Unknown package types, other script runtimes, invalid script paths, conflicts, missing dependencies, cycles, incompatible versions and mismatched hashes block creation. The app does not subscribe, install, edit a scenario definition or change the game's global mod settings. If the mod folders cannot be read safely, Vanilla remains available and the page explains the problem.

### Standalone Lua mods and content packs with Lua

For **Auto LACP**, choose a scenario first. Find the desired version in **Installed mods** and click **+ Add**. When both Local and Workshop copies exist, **Use copy** replaces the selection for that ID. Verify the source and version under **In this run** and in the Lua list before choosing **Allow Lua for this run**. If the scenario requires a specific version, an incompatible copy blocks creation.

Standalone scripts do not appear in the scenario picker. To add one to a compatible **existing snapshot**, use **Savegame editor → Mods**. This option is separate from **New run**.

### Add a script to an existing snapshot

1. Use a snapshot from your installed Uptime version. For older worlds, first load and save a separate copy in Uptime 0.2.2. Install the required packs and refresh your mod list.
2. Select your snapshot, open **Mods**, choose the standalone Lua mod and select **Review changes**. Check the names and versions on every **Run Lua** line. Both existing and newly added scripts will run on a private copy.
3. Choose **Allow Lua & review** only for trusted mods. The installed runner loads the candidate and then reloads its own result. A missing dependency, changed package, disabled script, incompatible format or changed existing script state stops the operation.
4. Choose **Save snapshot**, then open the new snapshot in Uptime. Uptime initializes the added scripts on first load. Save once in game before using features that require initialized scripts, including Rack Studio placement.

For **Auto Accept Contracts**, enable **Dashboard → Auto Accept Contracts → Accept new orders** as host. It starts disabled. Adding a gameplay mod disables achievements, leaderboard scores and Steam statistics for that run.

The editor writes only the mod registry for a script addition. No runtime data from the private check is copied into the published snapshot. Script removal, scenario replacement and adding mixed content/script mods are unsupported. The command-line staging commands remain hardware-only.

### New run permissions

The selection and script consent apply only to this run. Changing a pack revokes consent. After creation, the selected packs are cleared. Tools has no Lua interpreter. Uptime initializes the selected scripts with their default settings during creation and verification. The game continues running them when you play. Keep the matching versions installed. Creation stops if Uptime reports a disabled script, a different package set or a changed hash. A successful load at time zero does not test later script events.

For Sandbox Collection or Small-DC Extreme, select the exact source and version for each pack. Review the required packs and confirm the script list before creating a new run. Do not mix package generations unless all version requirements pass. An unrelated local or Workshop copy does not join the selection.

For existing snapshots, Tools filters installed candidates by saved ID and version and verifies their content hashes with the SDK. It prefers the recorded source among byte-equivalent matches. An incorrect version or hash cannot satisfy a lock. Missing matches block mod changes. An unrelated broken manifest is excluded from selection. Mod Explorer reports manifest errors.

## Check the catalog

Open **Mod Explorer** and expand **Sources**. Choose a source and product type, or search across sources for a name, category, port speed or specification. For example, try `arm64` and `400g`. The catalog is independent of the selected save. Purchase availability still depends on the map, game version and scenario. The base catalog does not represent every historical or hidden SKU.

The Uptime 0.2.2 runner returned 118 products in 15 product families. SDK bases added one additional switch chassis. Five starting EDD profiles brought the Windows test total to 124. Uptime 0.2.1 returned 120 entries in total. The catalog reads those sources at runtime. Only the viewer reads supported static Vanilla geometry and palette colors, in memory, on demand. Supported local hardware GLBs use the viewer. Vanilla can also use an explicitly selected local reference folder. Products without a matching mesh show a labeled dimensional preview where possible, or technical specs. See [Mod Explorer](MOD_EXPLORER.md).

## What the editor accepts

| CSIM byte as a number | Behavior |
| --- | --- |
| 32 | Recognized named built-in saves can request a private native upgrade. Structure checked read-only. Successful conversion depends on the installed loader and remains unverified. |
| 48–66 | Eligible legacy saves only. Offer an explicit compatible copy via the installed native loader. |
| 67–68 | Existing named layouts with the core section checks. |
| 69–74 | Require the modern layout. Native tests covered Uptime 0.2.1 (69) and 0.2.2 (70 and 71). Other versions in this range were tested with generated structures only. |
| 75–254 | Inspect bounded named data. For editing, require the modern structure and a private Vanilla create/load/save check with the same numeric version from the installed game. |
| 255 | Inspection only where decodable. |
| Other or invalid | No write access. Never substitute a different header. |

Rack renames are checked together. Uptime can automatically suffix duplicate rack names during load, so choose a distinct name before saving.

The editor reads the four-byte magic and one numeric version byte. It enforces file, map, nesting and collection bounds and rejects duplicate root fields, missing sections, invalid registry entries, conflicting IDs, malformed structures and trailing data. Modern snapshots must have recognized configuration, service flags, equipment and workload collections, unlocks, registry and world metadata. Per-field checks and the review plan still apply. Additions preserve unrelated bytes. Removal checks also search new root collections for references. The existing backup, stale-input checks and create-new output policy remain active.

From CSIM 71, Tools distinguishes a changed individual setting from a broken section. For example, two known service flags and the expected service maps must still identify the layout when the third flag changes. Missing flags, unexpected types, unrecognized options, out-of-range values and additional fields are annotated. Unsupported fields have no patch target. Unedited sections retain their original bytes. Edited sections are decoded again and compared against the planned values, including unknown siblings.

Outside the automatic window a private sample is generated by the installed Uptime runner. Only that synthetic sample enters the loader during the version check. It must match the runner handshake, pass structural checks, contain no active packs and retain the same summary on reload. Success applies to one exact additional version for this process. Each player file still undergoes structural checks. Without proof, the editor shows the decodable fields and a reason on the selection page. Duplicate keys, excessive nesting and incomplete payloads can prevent even inspection.

A matching structure does not prove that future Uptime versions will interpret every value identically. Keep a backup and test the edited copy in the matching game. If a valid snapshot is refused, report the numeric CSIM version, the failing section and game version.

## Creation and verification

The tool asks the installed runner for its scenario list with an explicit package set. Selected content is staged in a temporary job directory to support multiple source folders. Staging rejects links and reparse points, limits the number of files and total size, and validates source and staged hashes. The selection is checked again on creation. A private solo session creates a new world. A second session reloads an identified copy and verifies the scenario, run ID, version, progress summary and exact registered pack IDs and hashes. After the native reload the app checks each source hash once more against the staged package before writing. The app writes a unique save, metadata and receipt and registers a new run. An existing run index is backed up and checked for changes before replacement. If index registration fails after files have been written, the new files remain available.

## Reproduce the local checks

Use a fresh private directory inside the project. Never point a probe at a player profile. The native tests generate all of their fixtures, including a scenario pack. The full Windows build also runs the regular workspace tests and checks both executable configurations.

```powershell
./build.ps1
$env:NORYX_TEST_GAME = '<absolute path to the installed Uptime folder>'
$env:NORYX_TEST_ROOT = (New-Item -ItemType Directory -Path "review/native-$([guid]::NewGuid())").FullName
$env:TEMP = $env:TMP = $env:NORYX_TEST_ROOT
$env:NORYX_NOTICES_FILE = (Resolve-Path target/THIRD_PARTY_NOTICES.txt).Path
cargo test --locked -p noryx-uptime-tools native_scenario -- --ignored --nocapture
```

### Local Windows acceptance for 0.1.12

- The complete build passed 190 workspace tests, formatting and strict Clippy. The public Windows configuration also passed 147 tests. The modular preview checks covered MC-B11 and MC 400Q offscreen. The tested script selection and creation flow is described below.

### Local Windows acceptance for 0.1.11

- Formatting, strict Clippy and 188 workspace tests passed. Four opt-in checks ran separately. The read-only catalog check found 4 Vanilla, 12 Local and 29 Workshop scenarios. Both native synthetic tests passed, including content with Lua, missing consent, changed content, a failed script and the custom sandbox configurations.
- In-memory GPUI clicks covered adding a standalone script, granting permission, switching sources, granting and revoking permission and removing the script. Tests cover a scenario requiring a standalone script and reject incompatible versions, unsupported runtimes and malformed entries.
- The opt-in `installed_auto_lacp` test found and SDK-validated local Auto LACP 0.3.8 and Workshop 0.3.5 (item 3860523035). Only the local package ran. The installed Uptime runner created a Vanilla Demo in a private temporary directory and reloaded the CSIM 69 world. The saved ID, version, script kind, active runtime, SDK hash and receipt matched. The test removed the temporary world. It did not simulate later LACP events.
- For a manual check, open **New run → Vanilla → Demo**. Add Auto LACP and confirm the source and version. Switch copies and verify only one is selected and permission is cleared. Go back and pick Vanilla again to verify that optional mods start off.

### Local Windows acceptance for 0.1.10

**Automated checks.** The workspace passed formatting, strict Clippy and 185 standard tests. Four integration checks ran separately. The installed Uptime 0.2.1 runner created and reloaded isolated synthetic scenarios and sandbox configurations. The read-only menu test found 45 installed packages and 45 scenarios (4 Vanilla, 12 Local and 29 Workshop), with no skipped declarations or unresolved dependencies. It did not grant Lua permission or start an installed mod scenario. The memory-only model check rendered all 93 mapped products out of 120. See [coverage and limitations](MOD_EXPLORER.md#windows-model-coverage).

**Catalog and list tests.** Three concurrent consumers requested a synthetic catalog 60 times in total. The app scanned 64 packs once (23.32 ms for the concurrent test in one optimized run). The test invalidated one manifest and confirmed a new scan returned 63 packs while the previous result remained unchanged. A second test covers default folders created or removed after startup. A simulated click sequence selected a scenario, added an optional pack, returned to the scenario list and opened Vanilla with no packs. Separate tests check that required packages remain selected, conflicts can be resolved by source and Lua consent resets on changes.

**Measuring scrolling.** The mod lists measure visible cards and preserve the estimated or measured heights of offscreen cards. The card construction test uses 256 packs, 20 moves of 64 px and a 620 px viewport. It built 184 cards instead of 5,120, a reduction of 96.4%. In one optimized comparison the full list took 42.34 ms and the visible cards took 1.77 ms over all 20 moves. This measures construction work only. The GPUI interaction test dispatches 20 wheel events and redraws a 1600 × 900 in-memory window with 256 synthetic packs. It checks that the first card moves or leaves the viewport. Five optimized Windows runs took 305.46, 305.85, 281.30, 252.36 and 289.77 ms. The median was 289.77 ms per 20 cycles, or 14.49 ms per cycle. The measurements include test dispatch and a forced redraw during a local build. They do not measure graphics presentation, actual mouse latency or frame rate. Further profiling should separate event processing, layout and painting if visible stutter persists.

To run the optimized checks with the private environment above, use `cargo test --release --locked --all-features -p noryx-uptime-tools presentation:: -- --nocapture --test-threads=1`. The optional `installed_menu` test also requires explicit read-only roots in `NORYX_TEST_MODS` and `NORYX_TEST_WORKSHOP`.

**Manual Tools acceptance**

1. Open **New run**. Use each source filter. Compare a scenario available both locally and through Workshop by its source and version.
2. Select a scenario. Check the required packs on the right, add an optional item and choose **Back to scenarios**. Select Vanilla and confirm the right column is empty.
3. Pick a trusted scenario with Lua. Verify that changing a pack clears consent. You can check the entire selection flow without creating a save.
4. Scroll both columns quickly, including long package descriptions. Try **Refresh mod list** and confirm the source selection resets. In Mod Explorer, expand a source and switch between a mapped product and a spare. The spare should show specifications without the old image.

### Windows model checks for 0.1.9

The installed Uptime 0.2.1 catalog returned 120 products. The opt-in `installed_meshes` test rendered all 93 mapped entries offscreen in memory, checking for a palette or embedded material and visible pixels. This includes 52 additional previews. For the per-category counts, limitations and separate manual checks see [Mod Explorer](MOD_EXPLORER.md#windows-model-coverage).

The static reader follows the [Godot PackedScene layout](https://github.com/godotengine/godot/blob/master/scene/resources/packed_scene.cpp) to apply transforms and isolate the two named kits. It never instantiates nodes. Tests cover ambiguous identities, conflicting product fields, missing LC duplex evidence, unrelated parts, malformed placement data and parent transforms. The Windows workspace passed formatting, strict Clippy and 169 regular tests. No game asset dumps or desktop captures were made. Other game versions still need separate visual checks.

### Local Windows acceptance for 0.1.8

- Formatting, Clippy with warnings denied and 164 ordinary workspace tests passed. The two new opt-in integration checks ran separately. The desktop layout and in-game simulation beyond the initial load remain manual checks.
- Discovery found 45 choices with zero skipped declarations. The installed Uptime 0.2.1 runner created and reloaded five isolated CSIM 69 runs in the final check. The Vanilla demo used zero mods. Workshop Sandbox Collection used one pack, then two with the optional local ARM pack. Small-DC Extreme used its base pack and AI, once from local folders and once from Workshop. The resulting save hashes matched the receipts.
- In **New run**, select a Vanilla scenario and confirm the optional selection is empty. Choose Small-DC Extreme under a local source and check both required packages. Switch to its Workshop entry. Check the source, dependencies and fresh Lua prompt. Add optional hardware, switch back to Vanilla and verify extras and consent have cleared.
- In **Mod Explorer**, expand Vanilla and check an ARM 2U server and an MLAG switch. Expect **Uptime model** and rotation without a model folder prompt. The 4-Slot Aggregation Chassis has no exact match. Check **SDK sketch** there.
- The installed Windows Uptime 0.2.1 catalog matched 24 servers and 17 switches. All 41 rendered offscreen with a palette and visible pixels. The extra storage tray import has no corresponding standalone server SKU. No asset files or screenshots were generated.
- These checks use the documented [Godot binary resource layout](https://github.com/godotengine/godot/blob/master/core/io/resource_format_binary.cpp), [block compression](https://github.com/godotengine/godot/blob/master/core/io/file_access_compressed.cpp), [texture layout](https://github.com/godotengine/godot/blob/master/scene/resources/compressed_texture.cpp) and [vertex packing](https://github.com/godotengine/godot/blob/master/servers/rendering/rendering_server.cpp). They cover the current Windows package only.
- With the private environment above, run `cargo test --locked -p noryx-uptime-tools installed_meshes -- --ignored --nocapture`. The separate `installed_choices` test also requires `NORYX_TEST_MODS` and `NORYX_TEST_WORKSHOP`. It starts the named trusted scenarios via Uptime in the private directory. Use only with authorized local fixtures.
- `./build.ps1 -VersionedDev` keeps existing deliveries and the normal dev entry untouched and exports the new development executable to `dev/v0.1.8/`. A repeat export to an existing version is refused.

### Local Windows acceptance for 0.1.7

- Uptime 0.2.1, protocol 85 and CSIM 69 were installed during this pass. Earlier 0.2.2 results are listed separately below. No game branch was switched.
- The workspace passed formatting, strict Clippy and 162 regular tests. Of 11 opt-in tests, eight distinct checks ran separately in this pass. The native scenario group includes the catalog test. Eleven synthetic runs had matching receipts, index entries and ten index backups. Twenty custom sandboxes covered four maps with five EDDs each. Both Windows executables reloaded a balance change and 92 staged field edits with the native loader. Adding and removing a test hardware pack produced byte-identical source backups. The CLI rejected both a truncated file and a synthetic CSIM 75 file without a verified writer. The version probe and read-only inspection are available through snapshot selection in the desktop app.
- Release Review resolved all 19 saved registrations against the combined Workshop and local catalog. Small-DC Extreme 0.3.8 plus AI 0.3.7 from local folders, Small-DC Extreme 0.3.6 plus AI 0.3.6 from Steam and Sandbox Collection 0.3.6 from Steam started and reloaded with the expected packs. The Workshop Sandbox Collection test used `arm-sandbox-balanced`. The test roots were private. No player world entered the loader.
- Synthetic compatibility checks include a changed and a missing CDN flag, a negative cache TTL, an unknown nested option, an unknown root, an invalid replica override and newer versions without a matching runner. Another setting was edited and the original unsupported values were compared after decoding the result.
- 120 products included 42 SDK chassis previews. The two supplied reference folders matched 7 and 34 chassis respectively. ARM 2U and the 24×GbE + 2×SFP+ Access switch rendered offscreen from each. Three local mod renders had no pixels with all three color channels above 245 in the tested default view.
- Optional ignored tests use the same private root as above. Set `NORYX_TEST_FORMAT` to the installed numeric version for `native_probe_round_trip`, `NORYX_TEST_MODELS` for `external_references` and `NORYX_TEST_MODS` for `installed_render`. The separate `installed_profiles` test also requires `NORYX_TEST_WORKSHOP` and `NORYX_TEST_REFERENCE` pointing to an authorized test fixture. It runs the explicitly named trusted packs through Uptime. Do not run these tests against untrusted content.

### Earlier 0.1.6 verification

Windows native checks covered Uptime 0.2.2 (protocol 86, CSIM 70) and Uptime 0.2.1 (protocol 85, CSIM 69). Each used its matching SDK. The Lua fixture targeted API minor 15 and 14 respectively. Only test fixtures were adapted. Installed packs were left untouched.

- Native reload after a balance edit and after 92 staged field changes on a populated synthetic fixture. Original bytes remained unchanged.
- Eleven new runs per game version, with matching receipts, index entries and ten index backups for each test directory. Demo, Garage to Glory, The ARM Race and Sandbox were each tested with zero and one pack. A pack scenario was tested alone and with a dependency in another folder. The eleventh run used a generated content pack with Lua and a separate dependency. Creation was blocked without consent, after an unapproved content change and when Lua initialization failed. The valid script was verified in the reloaded world's runtime. Missing and stale selections were also rejected.
- Twenty custom sandboxes per game version across four maps and five EDD profiles. Modern routes use the target site's cable data and keep wall racks without an initial cable.
- Catalog lookup, technical previews, module and cable coverage, synthetic mod rows and a separate offscreen synthetic GLB render.
- Structure and preservation tests across 69–74, negative cases including changed field types, missing sections, duplicate keys, conflicting IDs, truncated input, unsupported versions and unknown collection references.

The final Windows build passed formatting, strict Clippy and 156 regular workspace tests. Three native tests and one synthetic GLB preview test ran separately. The final executable was checked with the installed 0.2.1 runner. It also read a retained four-rack CSIM 70 test world, blocked a missing scenario dependency, added and removed a test hardware pack when all requirements were available, and produced byte-identical source backups. Truncated and out-of-range saves produced no output.

The runner changed from 0.2.2 to 0.2.1 during development. A 0.2.2 test exposed duplicate rack renaming. The final-name conflict check has a regression test. The 0.2.1 native probes generated one named rack each, so a native reload with multiple renamed racks on 0.2.2 remains an acceptance check.

The desktop layout, end-to-end play in the game client, actual player saves, Linux AppImage and both experimental macOS builds remain outside these isolated Windows checks. Check the [Linux baseline](PLATFORMS.md#linux-appimage-compatibility) before any publication.
