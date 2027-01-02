# NORYX | Uptime Tools

Design racks in 3D, manage Uptime snapshots and explore installed hardware. Start a scenario or configure a sandbox with your own map, budget and EDD.

[Downloads](https://github.com/mKpwnz/noryx-uptime-tools/releases/latest) · [What’s new in v0.2.2](docs/RELEASE_NOTES.md) · [Handbook](https://noryx.mkpwnz.de/tools) · [Roadmap](docs/ROADMAP.md)

**Both macOS builds are experimental.** See the [platform notes](docs/PLATFORMS.md) before downloading.

## First launch

Choose an [application folder](docs/RACK_PLANNER.md#studio-files). You can import an older library or start fresh. Keep a backup before opening older designs. The next write converts the library to a format older builds cannot read. To move it later, close detached designers and use **Settings → General → Change folder**.

Home remembers recent work and pins. Use **Find command** or **Ctrl+K**, select a result with **↑** or **↓** and press **Enter**. Press **Esc** to close the search.

## Rack Studio

[Create a project](docs/RACK_PLANNER.md), open a rack and drag hardware onto the mounting plan. **Live 3D** follows your edits. Switch to **3D Design** to work from either side. Use the colored dots to compare finishes. Right-click a mounted device to edit it.

![Live 3D, the mounting plan and hardware catalog](docs/discord/0.2.0/07-live-3d.png)

Save a repeating section as a template. Inserted components keep their spacing and remain individually editable. Share projects (`.nxp`), racks (`.nxr`) and templates (`.nxt`) or export a labelled PNG. Import checks the recorded game version and required mods.

**Rack designs include only components and their mounting positions. No cabling is included.** Use **Place in Save** to check compatible destinations and review the total for one or more racks. Purchases create a new snapshot. Connect power and network cables in Uptime after placement. **MPO panels and cassettes require Uptime 0.2.2 or later.**

## Using the tools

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
- [Add standalone Lua gameplay mods](docs/RUNS_AND_COMPATIBILITY.md#add-a-script-to-an-existing-snapshot) such as Auto Accept Contracts to a compatible Uptime 0.2.2 snapshot. Review all scripts before allowing Uptime to test a private copy. Load the new snapshot in the game to initialize them.
- Explore **BETA** service settings/unlocks, hardware and installed parts, network, customers and offline diagnostics.
- Unlock each field explicitly, stage its value and review all confirmed edits together.
- Save a separate modded snapshot with a verified backup and receipt. Your source stays unchanged.

![Snapshot editor with grouped navigation and shared review bar](docs/discord/0.2.0/02-savegame-editor.png)

Hardware tables show devices with their parts grouped on each device page. Parts have local numbering and saved-condition colors; unknown data stays unknown. Only recognized, validated fields can be edited. Diagnostics inspect saved data and do not simulate live performance.

![Device details with installed parts and editable properties](docs/discord/0.2.0/03-hardware-and-parts.png)

## Manage hardware mods

See installed packs and the registrations already in your snapshot. Dependencies and equipment still in use protect required packs from removal. Review the combined field/mod changes before saving a new copy.

Adding a hardware pack does not replace your current scenario or add its customer types. Enable matching mods and versions in Uptime before loading the new snapshot.

## Create a sandbox

Choose a map, title, starting money, seed and EDD in **New run → Sandbox**. Starting connections and available upgrades follow your selected EDD automatically. The new world has no customers, servers or switches; fixed map infrastructure and your chosen EDD remain.

![Sandbox setup and automatic connection upgrades](docs/discord/0.2.0/04-new-run-sandbox.png)

## Get started

1. Download your platform's file from [Releases](https://github.com/mKpwnz/noryx-uptime-tools/releases/latest), then run it from a writable folder.
2. Open **Savegame editor**, choose a run and snapshot, and make your changes. Fields start locked. Choose **Edit**, then **Apply** to stage a value.
3. Use the central **Review changes**, then **Save snapshot**, to write the new copy. Keep the backup and load the copy in Uptime to verify it.
4. Or use **New run → Sandbox** to start a fresh world. If game detection fails, select the game folder under **Settings → Game & mods → Uptime installation**. Tools remembers it until you choose **Use automatic detection**.

On Linux, enable **Properties → Permissions → Executable as Program** once after downloading the AppImage. Browsers do not preserve execute permissions. On macOS, open the DMG and copy **NORYXUptimeTools.app** to Applications; experimental builds are not notarized and may be blocked by system security.

## Follow your changes

Review and save dialogs show the selected changes, operation checklist and current activity. A slim status bar shows game detection and errors. When a snapshot is selected in Savegame editor, click its short hash badge to copy the full identifier for support.

Settings offers System, Light and Dark appearance. Returning to savegames clears the current selection and pending changes. Eligible older, unmodded built-in snapshots offer an explicit **Create compatible copy** action; unsupported custom or modded legacy cases remain guarded.

## Updates

A compact blue update action appears when a newer version is available. It opens a dedicated page with formatted release notes, including skipped versions. **Update and restart** explicitly starts installation to the latest stable version. Manual checks live in **Settings → About → App updates**. macOS currently requires manual downloads. On Windows v0.1.3 and earlier, download v0.2.2 manually. If an older client cannot complete its update, use **Open downloads** where available or download the matching release file manually, close the old app and replace it. Updating the app does not change your savegames.

## Compatibility and important notes

Check [Releases](https://github.com/mKpwnz/noryx-uptime-tools/releases) for the available downloads.

| Platform | Download | Requirements and limits |
| --- | --- | --- |
| Windows x64 | `noryx-uptime-tools-v0.2.2-windows-x64.exe` | DirectX, Uptime 0.2.1 or 0.2.2 and matching native tools |
| Linux x86-64 | `noryx-uptime-tools-v0.2.2-linux-x64.AppImage` | [glibc 2.43+](docs/PLATFORMS.md#linux-appimage-compatibility), Vulkan, X11/Wayland and native Linux game tools. Game integration unverified |
| macOS Apple Silicon | `noryx-uptime-tools-v0.2.2-macos-arm64.dmg` | **EXPERIMENTAL**; macOS 14+, Metal GPU |
| macOS Intel | `noryx-uptime-tools-v0.2.2-macos-x64.dmg` | **EXPERIMENTAL**; macOS 14+, Metal GPU |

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
