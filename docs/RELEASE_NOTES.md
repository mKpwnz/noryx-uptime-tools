# NORYX | Uptime Tools v0.2.0

![NORYX Uptime Tools 0.2.0](screenshots/uptime-tools-0.2.0.png)

**What’s new since [v0.1.12](https://github.com/mKpwnz/noryx-uptime-tools/releases/tag/v0.1.12)**

Build a rack once, check how much it will cost across several locations, then install it in a new snapshot. You can also keep the design as a plan, share it with another player or export a labelled image.

## Before you start
- **MPO-P6, MPO-T6 and the associated cassettes require Uptime 0.2.2 or later.** This is the game version. On Uptime 0.2.1, [exclude MPO hardware before placement](https://noryx.mkpwnz.de/tools/placement#check-mpo-compatibility). You can keep it in the saved design.
- Choose an **application folder** on first launch. If Tools finds an earlier design library, you can copy it into the new folder. Back it up before opening it. Once Tools saves the converted library, older builds cannot read it.
- Edited snapshots and rack purchases produce modded copies, which can affect achievements and leaderboards. Keep a backup and open the new snapshot in Uptime before continuing.

## 🎨 A new layout throughout Uptime Tools
- Start on **Home** with shortcuts to a new run, sandbox, rack or existing save. Pin snapshots, designs and hardware models. Your pins, category and up to 64 recent entries survive a restart.
- The main tools now share a top bar, grouped sidebars and a status bar. Search and filters sit above the results. Properties stay beside the selected record so you can switch between devices without closing a details page.
- Buttons, switches, selectors, context menus and tables use the same visual cues for hover, selection and unavailable actions. Progress windows show the current task and completed steps during longer checks.
- Open **Find command** from the top bar or press **Ctrl+K**. Type to filter, move with **↑ / ↓**, press **Enter** to open or **Esc** to close. Select the version in the footer to see updates.

## 🗄️ Rack Studio

**Rack designs include only the components and their mounting positions. No cabling is saved, shared or installed.** After placement, connect power and network cables yourself in Uptime.

Suppose you need the same switches and cable guides in six racks. Build one stack, save it as a template and try different layouts. Once you are happy with a design, select all six destinations in **Place in Save** to check the total in a single purchase review.

### Organize your designs
- Organize racks in projects and subfolders. Search by design, folder, model or local device name. Sort by name, capacity or estimated cost. Preview a rack as a layout, a 3D assembly or a device list.
- Start with a 4U, 12U, 24U or 42U rack, or use a preset with fixed equipment. Open separate designer windows, drag racks between folders and duplicate designs across projects. Restore deleted racks from Trash for 30 days or confirm permanent deletion.

### Design in 2D and 3D
- **Live 3D** is the default for new profiles. Edit the mounting plan next to the live rack, work in 2D alone or switch to **3D Design** to edit from either side. Front and rear selection address the same rack units. Hide side panels and set labels independently in 2D and 3D.
- Search the catalog by hardware, source or ports. Filter by type, mod or **Multi Color**, compare finishes and flip individual cards to the other side. The preview shows which units a device will occupy and flags overlaps before you drop it.
- Rename devices, change finishes, replace hardware of the same height and undo edits.
- Move several devices together without losing the gaps between them. Open the group editor to select one device in a miniature rack and change its name or finish without breaking up the group.

![Live 3D rack beside the mounting plan and hardware catalog](discord/0.2.0/07-live-3d.png)

### Reuse and share your work
- Save a selection as a shared template or create one outside a project. Check its height against the rack guides. Inserted devices keep their spacing, names and supported cassette settings. They arrive ungrouped so you can edit each one immediately.
- Export PNG views, a labelled mounting plan or a combined gallery. Share projects (`.nxp`), racks (`.nxr`) and templates (`.nxt`). Import checks the recorded game version and required mods without installing them. Recipients need the matching hardware packs.

## 📍 Place in Save
- Pick a Stable or Beta snapshot and choose which components to install. Compare the 3D rack, mounting plan and itemized prices. Eligible older snapshots offer **Create compatible copy**.
- Review required hardware mod additions or updates before approving them for the copy. Existing Lua mods must match the save. Only allow scripts you trust. Each new purchase check asks again.
- Choose one or more installed racks on the Garage, Basement, Data Center or Campus floor plan. Hover over blocked locations to see why. Recognized fixed equipment stays in place without a second charge.
- Configure individual MPO-T6 bays on **Uptime 0.2.2+**. The store includes one cassette per panel. Review any extra cassette charges before buying.
- **Check fit & cost** tries the purchase in a temporary copy. It checks available funds when the simulation loads and bills bundled accessories by the units installed. Review the total and remaining balance before committing. Rack fit alone does not guarantee power, cooling or cable clearance.
- **Buy & create snapshot** writes a separate verified snapshot, backup and receipt. The original stays unchanged. Open the copy in Uptime to connect power and network cables. After a failed check, keep your selection, copy the error details or retry.

## ⚙️ Sources and storage
- **Source update** refreshes savegames, mods or sandbox options separately. Finish mod edits first. Refreshing mods clears an unfinished New run selection. Refreshing saves or mods clears a pending placement review.
- Use **Settings → General → Change folder** to move managed files after closing detached designers. Tools verifies the copies before removing the originals. Game saves and installed mods stay where they are. In **Game & mods**, remove custom locations without deleting their files.

## 💾 Savegame editor and New run
- Browse Stable and Beta saves separately, even when they share an ID. Search the library and compare the latest day, local save time and customer count before opening a snapshot. Refreshing warns you if a snapshot with pending edits changed on disk.
- Inspect hardware, installed parts and network records beside their properties. Resize the hardware sidebar, filter by column, adjust row spacing and cycle a heading through ascending, descending and original order.
- Find **Scenarios** and **Sandbox** together under **New run**. Filter scenarios by Vanilla, Local or Workshop. Check the selected map, rack capacity, depth and EDD when configuring a sandbox.

## 🔎 Mod Explorer and hardware previews
- Browse sources with model counts as they load. Check specifications, ports, package requirements, conflicts and available Workshop links in **Properties**. Compare installed versions and dependencies with the open snapshot.
- Inspect original Vanilla textures, including security gateways. Orbit, pan, zoom, switch views and toggle indicator markers.
- Rack Studio, Mod Explorer and the editor reuse catalog images. Opening the editor or Rack Studio prepares hardware previews. Unchanged images load from the application folder on subsequent visits.

## Platform notes
- **Upgrading from v0.1.3 or earlier on Windows?** Download the versioned Windows executable manually, close Tools and replace your old executable. Starting with v0.1.4, the built-in updater supports larger packages.
- **Windows x64** requires DirectX and matching Uptime tools.
- **Linux x86-64** requires glibc 2.43 or newer, Vulkan and X11 or Wayland. Native game integration remains unverified.
- **macOS Apple Silicon and Intel** are experimental. Both require macOS 14+ and Metal. The apps are not notarized. Startup, rendering and game integration remain unverified. Update manually.

[Uptime Tools handbook](https://noryx.mkpwnz.de/tools) · [Rack Studio guide](https://noryx.mkpwnz.de/tools/rack-studio) · [GitHub downloads](https://github.com/mKpwnz/noryx-uptime-tools/releases)
