# NORYX | Uptime Tools

Use **Find command** in the top bar or press **Ctrl+K**. Type a tool name, move through matches with **↑** and **↓**, and press **Enter** to open the highlighted tool. Press **Esc** to close the search. The version opens Updates. Home keeps up to 64 recent snapshots, rack designs and models with timestamps, pins and the selected category in `home-v1.json` beside the local settings. The search field resets on launch. Opening a reference checks the current source first. Tools opens Home directly. The Savegame editor and Rack Studio share hardware images prepared on first entry to either tool.

Edit your Uptime snapshots, manage their hardware mods or create a sandbox with the map, starting money and EDD you choose.

[Downloads](https://github.com/mKpwnz/noryx-uptime-tools/releases/latest) · [v0.1.12 release notes](docs/RELEASE_NOTES.md) · [Roadmap](docs/ROADMAP.md)

**Both macOS builds — Apple Silicon (ARM64) and Intel (x64) — are EXPERIMENTAL.** Startup and game integration are unverified. See the platform notes below before downloading.

## Local preview · v0.2.0-rc3

Under **Settings → Game & mods**, **Remove** forgets a custom mod location without deleting any files. Detected locations stay listed. In **3D Design**, face either set of rails to select, move or edit a device. Both sides address the same rack units. Mod Explorer shares the hardware catalog's image for each mounted product and loads the original Vanilla materials.

This Windows development preview uses the Islands controls and a shared hardware preview cache for Rack Studio and Savegame editor. **New run** includes **Scenarios** and **Sandbox**. The savegame library keeps saves and snapshots side by side. The savegame list shows the latest day, local save time and customer count. The Beta badge identifies the branch. Select a table heading to cycle through ascending, descending and original order. Use the toolbar to filter types, change row spacing or clear the current table.

Mod Explorer indexes the source tree before expansion. The Properties tabs show a fixed front view, specifications, ports and package details. Drag to orbit and hold Shift while dragging to pan. The dotted background stays visible. Fit recenters the camera. The Markers switch is in Properties.

Rack Studio pairs the mounting plan with the hardware catalog. Click the colored dots to choose a finish or right-click a mounted device to edit it. The bottom bar shows usage, estimated cost and Save design. To move the application folder, return to Projects, close detached designers and use Settings → General → Change folder. Confirm the empty destination with Move files. Tools verifies the new copies before removing the managed originals.

On first launch choose an [application folder](docs/RACK_PLANNER.md#studio-files). Copy existing designs once or start fresh. The source of the initial import stays intact. Before editing an older library with RC1, keep a separate copy if you need to use older builds. The next library write upgrades its index and managed documents to the binary format. Share projects, racks and templates as `.nxp`, `.nxr` and `.nxt` files. The import review compares Uptime versions and required mods with the local catalog.

Build locally with `./build.ps1 -DevOnly`. The versioned Windows executable goes into `dev/v0.2.0-rc3/`. This mode runs the workspace checks and skips public packaging.

Rack Studio inserts templates as individual devices while preserving their spacing, names and cassette settings. It combines the group rack and device actions in one movable window. Menus respond immediately to hover, enabled selects show a pointer and Trash supports permanent removal with confirmation. Contiguous groups move as a single unit with a shared label and a full-height preview. The designer includes compact template cards, rack height guides and rail-aligned 3D selection volumes, icon-based device menus, F2 rename, Delete confirmation, grouped moves and removal, reusable group templates, same-height replacement and built-in NORYX styles with a preview dropdown. The 3D designer preserves hardware finishes in its placement preview and lets you hide side panels. Green indicates a free span, red a conflict and blue an installed device. Choose the view or edit defaults from one selector. It retains direct 3D editing, cross-project copies and a 30-day trash folder.

[Rack Studio](docs/RACK_PLANNER.md) organizes designs in a searchable project tree. Select a rack to preview its layout, 3D model or device list. **Open** starts the designer. **Open in new Window** opens a separate designer. **Place in Save** starts an independent purchase review. Preview racks, drag them into folders and edit several designs in separate windows. Select multiple PNG views, including a labelled plan and a combined gallery. The output folder opens after export. The catalog groups hardware by height and filters by type and source. **Placement** checks the selected snapshot against the installed runner. Review the 3D rack, front layout and itemized prices together, then verify the highlighted destinations and their slot numbers before simulating a purchase. Blanking panels and cable managers are priced per installed unit. It can add or update required installed hardware mods with your approval and purchase devices for a compatible rack while retaining recognized preinstalled hardware in a verified snapshot copy. The original remains unchanged.

## New in v0.1.12

**Mod Explorer** now displays Modular Collection models such as MC-B11 and MC 400Q with their original colors and textures.

The **Source update** menu refreshes savegames, mods or sandbox options from the main window. Each scan has its own progress dialog.

Rack placement uses an offline floor plan with available, selected and blocked racks. Hover for the reason a rack is blocked. Failed checks keep your selection visible and include a **Copy details** action.

Savegame editor and Rack Studio list Stable and Beta saves separately. For snapshots with existing Lua mods, Placement shows the required scripts before review. Only trusted, matching packages can run in a private Uptime profile after confirmation.

**New run** now supports standalone Lua mods such as **Auto LACP**. Add one Local or Workshop copy to a new scenario, check the version and choose **Allow Lua for this run** only if you trust the mod. Switching copies clears permission.

**Source update → Mods** updates the shared catalog in New run, Mod Explorer and the editor after you install or change a pack. Finish pending mod edits first. Refreshing clears an unfinished New run selection.

Snapshots can now load when a mod is installed both locally and through Steam. Tools matches each saved mod by ID, version and content hash. For new additions, select the copy you intend to use. The [compatibility guide](docs/RUNS_AND_COMPATIBILITY.md) explains how to inspect a newer snapshot and why individual settings can be read-only.

In **New run**, filter by Vanilla, Local or Workshop and select a scenario in its package group. The second step shows **Installed mods** and **In this run**. Check the required packs and add only the extras you want. Review the Lua list and allow scripts only for packs you trust. **Create savegame** verifies the run with Uptime and leaves your global mod selection alone. Use **New run → Sandbox** for a custom start.

The editor recognizes Uptime 0.2.1 and 0.2.2 snapshots and checks the structure before allowing edits. [Compatibility and local checks](docs/RUNS_AND_COMPATIBILITY.md) describe what happens if a newer format changes.

Open **Mod Explorer** to search the installed catalogue without selecting a save. Expand **Sources**, choose Vanilla or an installed mod, then open a product category. Rotate supported Vanilla hardware, racks, cable ends and Crash Cart kits directly in the 3D viewer. See [model coverage](docs/MOD_EXPLORER.md#windows-model-coverage) for the tested catalog. Other items show an SDK sketch or technical specifications. Workshop links open Steam’s website. Manage subscriptions in Steam.

Open **Business → Workloads** to follow customers to their servers and check resource reservations. Inspect open incidents on **Overview** and check whether service replicas share a rack or zone. See [the Mod Explorer and workload guide](docs/MOD_EXPLORER.md) for controls, supported files and the limits of offline analysis.

## One editor for your snapshot

Choose a savegame and snapshot in **Savegame editor**. Its sidebar then shows General, Mods and the available editing/diagnostic pages.

- Find savegames by name, map or scenario; compare save dates and customer counts.
- Edit a title or balance, and add or remove compatible hardware mods.
- Explore **BETA** service settings/unlocks, hardware and installed parts, network, customers and offline diagnostics.
- Unlock each field explicitly, stage its value and review all confirmed edits together.
- Save a separate modded snapshot with a verified backup and receipt. Your source stays unchanged.

![Snapshot editor with grouped navigation and shared review bar](docs/screenshots/05-savegame-editor.png)

Hardware tables show devices with their parts grouped on each device page. Parts have local numbering and saved-condition colors; unknown data stays unknown. Only recognized, validated fields can be edited. Diagnostics inspect saved data and do not simulate live performance.

![Device details with installed parts and editable properties](docs/screenshots/06-device-details.png)

## Manage hardware mods

See installed packs and the registrations already in your snapshot. Dependencies and equipment still in use protect required packs from removal. Review the combined field/mod changes before saving a new copy.

![Hardware mod selection inside Savegame editor](docs/screenshots/01-mod-manager.png)

Adding a hardware pack does not replace your current scenario or add its customer types. Enable matching mods and versions in Uptime before loading the new snapshot.

## Create a sandbox

Choose a map, title, starting money, seed and EDD in **New run → Sandbox**. Starting connections and available upgrades follow your selected EDD automatically. The new world has no customers, servers or switches; fixed map infrastructure and your chosen EDD remain.

![Sandbox setup and automatic connection upgrades](docs/screenshots/04-sandbox-creator.png)

## Get started

1. Download your platform's file from [Releases](https://github.com/mKpwnz/noryx-uptime-tools/releases/latest), then run it from a writable folder.
2. Open **Savegame editor**, choose a run and snapshot, and make your changes. Fields start locked. Choose **Edit**, then **Apply** to stage a value.
3. Use the central **Review changes**, then **Save snapshot**, to write the new copy. Keep the backup and load the copy in Uptime to verify it.
4. Or use **New run → Sandbox** to start a fresh world. If game detection fails, check **Settings → Game & mods**.

On Linux, enable **Properties → Permissions → Executable as Program** once after downloading the AppImage. Browsers do not preserve execute permissions. On macOS, open the DMG and copy **NORYXUptimeTools.app** to Applications; experimental builds are not notarized and may be blocked by system security.

## Follow your changes

Review and save dialogs show the selected changes, operation checklist and current activity. A slim status bar shows game detection and errors. When a snapshot is selected in Savegame editor, click its short hash badge to copy the full identifier for support.

![Snapshot progress with its complete checklist](docs/screenshots/02-snapshot-progress.png)

Settings offers System, Light and Dark appearance. Returning to savegames clears the current selection and pending changes. Eligible older, unmodded built-in snapshots offer an explicit **Create compatible copy** action; unsupported custom or modded legacy cases remain guarded.

## Updates

A compact blue update action appears when a newer version is available. It opens a dedicated page with formatted release notes, including skipped versions. **Update and restart** explicitly starts installation to the latest stable version. Manual checks live in **Settings → About → App updates**. macOS currently requires manual downloads. If an older Windows/Linux client cannot complete its update, use **Open downloads** where available or download the matching release file manually, close the old app and replace it. Updating the app does not change your savegames.

## Compatibility and important notes

These filenames describe the planned v0.1.12 packages. Check Releases for published builds. The Linux requirement below is the last verified minimum for v0.1.4 and v0.1.5. Recheck it on the next AppImage.

| Platform | Download | Requirements and limits |
| --- | --- | --- |
| Windows x64 | `noryx-uptime-tools-v0.1.12-windows-x64.exe` | DirectX, Uptime 0.2.1 or 0.2.2 and matching native tools |
| Linux x86-64 | `noryx-uptime-tools-v0.1.12-linux-x64.AppImage` | [glibc 2.43+](docs/PLATFORMS.md#linux-appimage-compatibility), Vulkan, X11/Wayland and native Linux game tools. Game integration unverified |
| macOS Apple Silicon | `noryx-uptime-tools-v0.1.12-macos-arm64.dmg` | **EXPERIMENTAL**; macOS 14+, Metal GPU |
| macOS Intel | `noryx-uptime-tools-v0.1.12-macos-x64.dmg` | **EXPERIMENTAL**; macOS 14+, Metal GPU |

**Both Mac builds are experimental, ad-hoc signed and not Apple-notarized. Desktop/game integration is unverified; startup or rendering may fail.** Packaging checks do not certify a usable Mac desktop session. [Platform details](docs/PLATFORMS.md).

- BETA editing does not create missing hardware, topology or contracts. Career-to-Sandbox conversion is not included.
- New edited snapshots and custom sandboxes are modded, which can affect achievements or leaderboards.
- Multiplayer players need matching mods and versions. Follow each mod's compatibility notes before loading a world.
- **MMR EDD (16×400G)** remains temporarily unavailable in the sandbox creator because of an in-game issue.
- Keep backups and verify each new copy in Uptime before continuing your run.

## Community project

NORYX | Uptime Tools is a community-created, third-party project. It is not created, verified, supported or endorsed by the Uptime team.

[MIT license](LICENSE). Complete third-party license texts are a versioned release download, opened through **Settings → About → View licenses**. Essential attributions remain available in the app.

[Development](docs/DEVELOPMENT.md) · [Validation](docs/VALIDATION.md) · [Discord text and screenshots](docs/SCREENSHOTS.md) · [Workspace layout](docs/WORKSPACE.md)
