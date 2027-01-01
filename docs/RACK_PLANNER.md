# Rack Studio · v0.2.0

**Rack designs include only the components and their mounting positions. No cabling is saved, shared or installed.** After placement, connect power and network cables yourself in Uptime.

## Projects

Use **New project** to create a project, then browse the folder tree or the path above the list. Right-click a folder to rename it or create a subfolder or rack inside. Right-click the empty list for actions in the current folder. Search across projects by rack, folder, model or local device name. Sort racks by name, capacity or estimated cost.

Choose **New rack** to open a blank layout. Select an existing rack to switch between **Layout**, **3D** and **Devices** in the preview. Switch labels on or off independently of the designer. Drag a rack to a folder or the project root within its project. Choose **Duplicate** to set a new name and select the destination project and folder. The copy keeps the device positions, local labels and preset locks. Changes to the copy and original are independent. Choose **Open** to edit the design or **Open in new Window** to edit in another window. **Place in Save** starts a separate purchase review for the saved design.

Older local layouts appear under **My designs**. There is no longer a 32-design limit. A 32 MiB safety limit applies to the whole library.

Select a saved rack and choose **Delete** to move it to **Trash**. Restore it to its original location within 30 days. Tools removes expired designs the next time it loads the project list. Removing a design never removes hardware from a savegame.

Different racks can be saved from separate windows. If the same rack was changed elsewhere, Tools keeps the pending edits open and blocks replacement. Folder management, duplication, deletion, catalog refresh and placement stay in the main window. Reopen a separate designer to pick up a refreshed catalog.

## Designer

The first time you open a designer, choose a view and whether to show device labels. **Live 3D** is the default for new profiles. It shows the 3D rack beside the mounting plan. **Later** keeps the suggestion for this session. **Save defaults** applies your choices and uses them when opening racks.

Choose **Layout** to edit in 2D, **Live 3D** to see a preview beside the layout, **3D Design** to place devices in 3D or **3D only** to inspect the assembly. Toggle **Labels** below the layout and in the 3D camera bar independently. Adjacent members of a group share one label with the group number, device count and total height. Groups with gaps keep individual labels and leave the intervening units visible. These choices apply to the current window. Save starting preferences with **Edit defaults…** in the view selector or under **Settings → Rack Studio**.

In 3D, the six faces of the selected volume span the mounting rails at the device’s U positions. Side panels do not change its width. Labels follow the front or rear rails and move smoothly along the near side when viewed edge-on. A local name takes priority over the catalog name. Labels hide when the model is missing or there is too little space. Zoom in to separate crowded labels. The camera controls float at the top of the preview and mouse controls appear along the bottom.

Each design represents one rack. The first design starts at 42U. The top bar shows the rack name, project, height, device count and estimated hardware cost. Cost updates as you add and remove devices. Design-only items are counted separately. The in-game purchase review confirms the actual amount. Open **Settings** to rename the rack or choose 4U, 12U, 24U or 42U. Choose **Save settings** to apply both changes. The same dialog lets you duplicate or delete a design. The two wall racks occur in starting layouts. The Uptime 0.2.2 store lists the 24U and 42U racks. Existing 48U designs retain their placements. Moving to a smaller rack requires every device to fit.

## Presets

**New from preset** creates a separate design. Its height and top device are fixed. The rest of the rack is yours to plan. Duplicating a preset keeps the lock.

| Preset | Height | Fixed hardware |
| --- | ---: | --- |
| Campus · Uplink | 42U | MPO-P6 at U42 (Uptime 0.2.2+) |
| Campus · Gateway | 12U | MPO-P6 at U12 (Uptime 0.2.2+) |
| Small DC · Uplink | 42U | 4×25G EDD at U42 |
| Garage · Wall | 4U | 1×1G ONT at U4 |
| Basement · Wall | 4U | 2×1G ONT at U4 |

## MPO panels

**Requires Uptime 0.2.2 or later.** The game patch adds the MPO-P6, MPO-T6 and associated cassettes. On Uptime 0.2.1, [exclude these components before placement](https://noryx.mkpwnz.de/tools/placement#check-mpo-compatibility). The saved design stays intact.

**MPO-T6** has a bank of ten MPO ports on the left and five cassette bays. Every unoccupied bay has a blank plate. Select the panel to toggle bays 1–5 or use **Fill** and **Clear**. Each 16F cassette enables its corresponding pair of MPO ports and adds eight LC duplex ports. Bays 1 and 5, for example, enable MPO ports 1–2 and 9–10. Both the front and 3D view reflect the selected bays.

**MPO-P6** uses six fully populated MPO adapter plates with six through connections each. All 36 connections are MPO. There are no LC breakouts. This panel is also available under **Patch panel** for custom designs.

## Arrange hardware

1. The catalog groups cards by rack height. Collapse or expand a group by its heading. Beside the search field, choose **All**, **Vanilla**, **Modded** or any combination of individual sources. The type buttons count matching cards after applying search and source filters. Each style family counts once. **Multi Color** shows families with more than one available finish. **Templates** keeps the same header and search field. Search by template name, component or local name. A template matches a source if it includes at least one device from it. Use **Reset filters** in the header to clear them. The source picker shows the mod name and version. Hover for its package ID and location. The catalog displays up to two columns through 2560 logical pixels, with or without Live 3D. Each card shows the name above the device and the source below it. The cube marks Vanilla hardware and the package marks a mod. Hover over a card for its source, price and available specifications. `Source update → Mods` picks up changed installations.
2. Drag a card onto the rack, or select it and click the top unit you want to occupy. The translucent preview highlights each U in a valid target. A 2U server dropped on U41 fills U41 and U40. If it cannot fit downwards, Studio moves it up within the same gap. Dropping on any of four consecutive free units fills that gap with a 4U server. U1 is always at the bottom.
3. Click additional free positions to repeat placement within 1.6 seconds. After that the temporary selection clears. Right-click a mounted MPO-T6 for cassette controls. Choose **Done** to end placement. Drag an installed device to move it. Hover over a device to reveal its red **×** or right-click the device and choose **Delete**. Fixed equipment has no removal button. Occupied or out-of-range placements leave the original layout intact.
4. **Undo** reverses the most recent design change in this session. **Labels** toggles the name overlays.

Both rails show every individual U in the designer and comparison, including the units covered by a single device. Left-click to select a device. Right-click to open the device menu. The current style appears as a front image. Choose a variant from the two-column picker. Press **F2** to rename a single selection. Press **Delete** to review all devices to remove, including linked group members. **Enter** confirms and **Esc** cancels. The panel includes **Rename**, tray settings for supported panels and removal for movable devices. Clear the local name and press **Enter** to restore the catalog label. Names belong to individual placements in the design library. They never rename the catalog entry or a purchased device. Fixed equipment can be labeled but cannot be moved or removed.

## Groups, templates and styles

**Templates** in the project manager opens the shared library. Choose **New template** to build a group directly from the catalog. No project, rack size or destination is required. The template canvas holds up to 48 units. In the layout and 3D views, blue guides show the current rack heights that fit your design. Red marks heights it exceeds. The guides measure from the top device. The wall rack holds 4U, the communications rack 12U, the half rack 24U and the standard rack 42U. The gray 48U and 52U references indicate future sizes. Neither is offered for new racks. **Contents** lists every part with its height. The span includes gaps between devices. **Live 3D** and **3D only** frame the populated assembly on its own. **3D Design** provides mounting rails. Only the occupied span and its internal gaps are saved. **Edit**, **Rename** and **Delete** affect the shared template, leaving existing copies in racks unchanged.

**Trash** is a separate page for deleted racks. It shows the original location and days remaining. Choose **Delete permanently…** and confirm the named rack to remove it immediately. This cannot be undone. Template deletion is permanent and requires confirmation.


- In **Layout** or **3D Design**, Ctrl+click movable devices, then right-click a selected device to open the selection menu. **Group** links the devices. A continuous group has one selection outline. Grab any unit to move all its front panels together in 2D or the complete assembly in 3D. Groups with gaps move with their original spacing. A blocked member cancels the entire move. Right-click a linked device to open the group editor. Select a device in the miniature rack to change its name, style, hardware or cassettes. Drag the title bar to reposition the editor. The rack stays open after each edit. You can select the next device immediately. Press Esc to close the editor. Choose **Whole group** to return to group actions. **Delete group** asks for confirmation before removing all members. **Ungroup** separates them again.
- **Save template** records the selection, including local names, spacing and cassette configurations. Open **Templates** in the hardware catalog. Each card shows the full stack and a compact parts list. Repeated devices share a quantity. Open the template editor and choose **Contents** for the full list. Drag the card to the rack or select it and click a free unit. Templates with missing hardware or insufficient space stay visible with a reason. Inserted devices are ungrouped. Select them and choose **Group** to link them again. Save the design to persist library edits across projects.
- **Select identical** selects the same model from the same package and version. **Replace** shows all available hardware of the selected height, including other types and sources. Picking a product replaces the selection in one undoable edit.
- Rack Studio groups matching NORYX finishes automatically. Click the colored dots on the catalog card to choose a finish before placing or replacing hardware. Search and source filters still apply to individual variants. Right-click a mounted device and open **Style** to preview and select another finish. **Select family** applies the next choice to all movable members of the same family. Each choice uses the actual product, package and price.
- Rack Utilities and AI share matching blank plates and closed cable guides. Open guides, finger guides and rings have their own families. Heights stay separate. Charcoal is a blank plate finish. The AURUM top and bottom pieces keep separate cards. The Rack Utilities 3U plate currently uses BP_Blank_2U. It has its own style family and occupies two units in the game. Existing custom family records are preserved for older versions but no longer control the catalog.

The Windows import picker only shows NORYX projects (.nxp), racks (.nxr) and templates (.nxt). The file type must match its contents.

Rack Utilities can report cable clearance warnings for shallow guides. Tools shows these in Permissions when the SDK accepts the package. Check MPO bends before routing cables. Other SDK findings still stop validation.

## Inspect the rack

**Sides** toggles the cabinet panels in the viewer. Labels and selected devices remain visible from the side and rear. In **3D Design**, face either set of rails to place or drag devices. **Done** clears a manual selection.

**Layout** puts the catalog beside the mounting plan. **Live 3D** adds a preview on the left. The hardware catalog fills the remaining width. Choose **Sides** and **Labels** in the top 3D controls. **Replace** opens the same catalog filtered by device height. **3D only** hides the catalog and mounting plan. Drag to orbit, hold Shift and drag to pan, and scroll to zoom. **Front**, **Rear**, **Studio** and **Fit** provide fixed views and framing. Switch to **3D Design** to edit directly in the model.

In **3D Design**, select **Front** or **Rear** to edit the same rack units from either side. Looking at the rear does not create a second mounting layer. Drag hardware from the catalog onto the rails, or choose it and click a free unit. The hologram uses the device model and cassette configuration at the proposed position. Green means the full device fits. Red means it cannot be placed there. Blue highlights an installed device. A rail-aligned volume remains available when the model cannot be shown. The hologram is temporary and never appears in exports or saved designs. Drag an installed device to move it, or right-click it to edit its name, change supported settings or delete it. **Undo** and the layout share the same design. Drag with the middle mouse button to orbit while editing. Return to **Front** or **Rear** if the rails are hidden.

Rack Studio shows the connection side of servers and SIEM appliances in the catalog, layout, 3D view and export. The vertical cable channels on standing racks face the switch ports and the backs of servers. The 3D designer, placement preview and exports use the same housing orientation. Rack Studio uses PSU socket markers where available and otherwise uses the mounting geometry and native model convention. In 3D the centre of a 1U face aligns with the printed number. A larger face is centred between the first and last numbers it covers.

Rack Studio always renders high-resolution fronts and reads supported Vanilla base-color textures and material parameters. The viewer uses its own studio lighting. Unavailable texture maps fall back to the supported material or palette. Detailed racks can exceed the 3D viewer's memory and geometry limits. Front layout remains available.

The planner checks U occupancy. Check rear clearance in 3D, especially for shallow wall cabinets. The designer adds up available per-unit prices. The footer shows the total as an estimate. Click the cost for unit positions, missing prices, unavailable products and cassette adjustments. Placement shows a 3D rack and front layout and groups identical products by source, version and configuration. It replaces estimates with checked prices during review. The layout does not simulate power, cooling, wiring or availability in a particular scenario.

## Refreshing sources

Use **Source update** in the main window to refresh savegames, installed mods or sandbox options. Each command shows its progress. Refreshing savegames or packages clears the previous placement review. Select the snapshot again to check the latest data.

## Placement

A progress dialog tracks snapshot checks, purchase review and saving. The purchase budget comes from the live private runner, excluding temporary funding for unused pack units. The order must fit the available funds. Income or expenses can change the balance on load. The receipt uses the resulting balance from the actual purchase copy. During review, it shows the current package or device, the private runner startup time and the verification step. Large snapshots with several mods can take longer to open. Each private runner has up to 90 seconds to announce its protocol. If it exits or times out, check the installed game version and the required mods before retrying. A failed review leaves the source snapshot unchanged.

1. Select the saved rack in **Projects** and choose **Place in Save**. Filter by **All**, **Stable** or **Beta** and search by savegame name, scenario or map. The right pane initially shows the interactive 3D rack. Select a savegame and then a snapshot. Beta runs have a **Beta** badge. The rack preview gives way to the snapshot list when you select a savegame. Tools compares the snapshot's CSIM format with the installed runner. **Create compatible copy** upgrades eligible older snapshots through Uptime. This explicit action writes a separate snapshot, backup and receipt. It leaves the original unchanged. Legacy upgrades require a built-in scenario without mods. Modern upgrades require the exact original packages and separate consent for any Lua scripts. A newer snapshot needs a newer game. Tools never downgrades a snapshot.

   Choose **Next · Components** to see the 3D rack, front layout and prices. Check products or click individual devices. Excluded units are dimmed in the layout and omitted from the 3D view. Use **Snapshot** under the product list to choose a different source. Unconfirmed Savegame editor changes stay in that editor.
2. **Next · Permissions** checks the snapshot, installed mods, required versions, content hashes, dependencies and compatible racks. If the rack needs additional or newer installed hardware packs, review the list and choose **Add / update mods in copy**. This stages only the listed changes. Selecting another snapshot clears the approval.
3. Choose **Next · Choose racks** and select one or more green racks on the floor plan. Each receives the same selected components. Click a blue rack to remove it from the selection. **Review selected racks** dims the rest of the map and locks the selection. **Show rack summary** lists the zone, name, rack ID, position and height. Choose **Edit selection** on the map to make changes. **Check fit & cost** simulates installation in a private copy and reloads it. This step leaves the save directory and your balance unchanged.
4. **Confirm placement** shows the original and proposed snapshots, per-rack costs, device counts and remaining balance. **Show components** expands the itemized list. Go back to change the selection or choose **Buy & create snapshot** once to save the purchase in a separate modded snapshot. Tools verifies an original backup and saves a receipt with any approved package changes.

### Choosing a destination

The offline Carbon R2 maps cover Garage, Basement, Data Center and Campus in Uptime 0.2.1 and 0.2.2. On 0.2.1, the front edges of Campus slots 128–191 face the opposite way and the nine uninstalled communications positions show **No rack**. The map shows all rack zones together. Green racks can accept the selected devices. Blue racks are selected. Red racks are blocked. Gray positions have no installed rack. Rack Studio never buys an empty rack. Hover for the zone, position, rack name, capacity, occupancy and reason. Drag with the left mouse button to pan, including over a rack. Scroll to zoom at the pointer or choose **Fit** to recenter. Each zoom level redraws the visible area from the bundled SVG at the display scale. Grid dots stay anchored to the floor as you pan and zoom. Rack markings adapt to the available space. Tooltips use the same colors as their positions.

The snapshot's site, availability zone and floor slot identify each position. Wall and communications racks use their fixed binding keys. Rack IDs are independent of slot numbers. A missing or ambiguous location blocks that target.

### Checking and saving

The savegame and snapshot lists stay visible throughout placement. Changing the source starts a new check and clears previous approvals. After success, **Snapshot created** shows the file name, installed devices and final balance. The new snapshot is highlighted. **Show in folder** locates the file. The original, global mod selection and running game session remain unchanged.

If the native runner changes the diagnostic marker during a purchase, Tools restores the original encoded value in the candidate before reloading it. Missing marker fields on only one side still block the operation. Other unrelated changes remain subject to the snapshot checks.

Supported purchases include servers, switches, gateways, security appliances, store patch panels, blanking panels and cable managers. For bundled accessories an empty in-game cart is required. Studio buys packs in the temporary copy, mounts the selected units and returns the remainder. For example, two blanks from a $25 five-pack deduct $10. The game records pack purchases and returns in its history. Studio reconciles cash to the installed units, checks the empty cart, quantities and balance, then reloads the copy before offering to save it.

Uptime 0.2.1 does not sell the MPO-T6. Exclude it from an existing design before placement on that version. In Uptime 0.2.2 the store includes one 8×LC cassette with each MPO-T6. Placement puts it in the first selected bay and buys the remaining selected cassettes individually. If the design has no cassettes, placement keeps the included cassette in bay 1. Review shows the actual configuration. The design stays unchanged. The native reload check verifies every cassette position and the existing module inventory.

Fixed devices, EDDs and preinstalled Campus MPO-P6 panels are marked **Design only**. They are excluded automatically. The preview dims skipped positions. **Kept** hardware stays in place without charge. The **Excluded** items are not purchased. The actual snapshot determines the location of a preinstalled panel, including U1 and U42. An EDD, a zero-cost MPO-P6 or hardware explicitly marked as preinstalled can stay. Overlaps, unknown occupied heights and ordinary used racks are blocked. A matching preinstalled device can count toward the design when its identity, position and configuration can be verified. Your design is preserved. Changing snapshots resets permissions and rack selection. Other missing products or mismatched costs stop the purchase. Wiring is manual. All packages must be installed locally or through Workshop. Studio can register supported hardware packs in the copy but cannot download them. It blocks downgrades, same-version hash conflicts, ambiguous dependencies and unsafe migrations. Packages outside the design and its dependencies must match the original save. A different save version, unverified pack, insufficient funds or unexpected change on reload stops placement.

### Snapshots with scripts

The permissions step checks installed packages without running scripts. For an existing Lua mod, check its ID, version and source. Only choose **Allow Lua for this check** if you trust every listed mod. **Check fit & cost** runs those scripts in the installed Uptime runner with a temporary profile. Going back to permissions or changing the snapshot or package approval clears consent. Each new review requires fresh confirmation. A failed check keeps the rack selection and shows the reason on the map page. Allow the listed scripts again there for a retry. **Recheck snapshot & permissions** starts over if your mods changed. **Copy details** copies the full error.

A newer save in the same run does not replace your selected snapshot. The check compares the CSIM version separately from the approved mod list and preserves the exact approved registry when only the order of named fields differs. Changes to package identity, content hashes, versions, array order and unknown fields still stop placement.

The original versions and hashes must match. Placement cannot add, replace or reactivate scripts. The purchase must preserve all existing script data. The pending event count may increase only by the number of new events that Uptime appends at the current simulation time. When Uptime rolls its 500-entry history, only the oldest processed entries can expire. The retained history must match exactly. Reload must preserve the resulting event history and script state. Any mismatch stops the purchase. **Buy & create snapshot** writes beside the selected snapshot, including on Beta.

## Studio files

At first launch, **Choose folder** selects an empty application folder or reopens one containing **NORYX Rack Studio**. Settings, recent work and cached hardware images sit next to this library. Windows remembers the location in `%APPDATA%\NORYX\UptimeTools\application-library.json`. Earlier installations keep their existing paths until you move them.

To move, finish editing, return to Projects and close other designer windows. In **Settings → General → Application folder**, select **Change folder…**, choose an empty folder, check its path and confirm **Move files**. Tools checks the copies and reopens the new library before removing verified originals. Unrelated files, game saves, installed mods and system caches stay in place.

If a previous library exists, **Copy my previous designs into a new library** starts enabled. Save any pending changes in your previous build first. Tools reads `rack-designs-studio.json` in the same AppData folder, falling back to `rack-designs-3d-test.json` or `rack-designs.json` only if the newer file is absent. The old files stay untouched. Changes made later in one library do not sync to another.

- **Projects** contains one directory per project, including its nested folders. The `.nxp` file contains the project structure and a copy of every active rack.
- Each rack has its own `.nxr` file in its project or subfolder. Global templates have individual `.nxt` files in **Templates**.
- **Export…** in a project header or template row and **Export rack…** in a rack's context menu write a portable copy. Choose a destination without a same-named file. **Import…** adds an independent copy. For a rack, open its destination project and folder first. Existing names receive a numeric suffix.
- The import preview lists Uptime versions and required mod IDs, versions and Workshop IDs where available, including catalog dependencies. It highlights missing or different local versions. Older files may have no recorded Uptime version. Importing never installs or activates mods. Export older designs through Tools to include the catalog version.
- **Show files** opens the library location. Windows-reserved names and filename characters are adjusted on disk. Names inside Tools keep their original spelling.

For a full backup, close Tools and copy the entire library, including the index. The index tracks the active design and Trash. Manage names and folders through Tools. Moving or editing managed files in Explorer can block saves. Restore a missing file from your backup before reopening. Uptime Tools 0.2.0 writes the index and portable files in the NXRS v3 binary format with Zstandard compression and a SHA-256 integrity check. They contain no models or textures. This detects accidental damage. Anyone with access to the files can still decode them.

**Before opening older libraries with 0.2.0**, keep a copy for rollback. Tools reads the previous JSON and NXRS v2 formats and writes binary on the next save, including automatic Trash expiry. Older builds cannot open the converted library. Imported standalone files remain untouched. Preferences and the library location pointer remain separate JSON files.

## Sources and storage

Tools shares the Mod Explorer catalog. Uptime does not have to be running. Reading Vanilla metadata uses the installed catalog helper. The first visit to Savegame editor or Rack Studio prepares both sides of available hardware. The application folder keeps compressed transparent images under **Hardware previews**. Missing or damaged entries regenerate automatically. All hardware cards with both views offer **Other side** and **Flip back**. Each card switches independently. **Open in new window** opens the saved rack directly. For pending edits, choose **Save & open** or cancel to continue editing here. Rack mounting and exported images keep their original orientation. It shares these images with additional designer windows. Refreshing sources checks the model and marker files for mods, and the game archive size and modification time for Vanilla. Unchanged renders are reused. **Export PNG** lets you select any combination of **Designer**, **Current 3D view**, **3D Front**, **3D Rear**, **3D Studio** and **Gallery**. The gallery combines all five views in one PNG. The current view uses the active camera or the studio angle in layout mode. The 3D exports require an available model for every device. The designer sheet includes labels, an estimate and per-device U positions. The sheet uses the complete design and HQ fronts even when the viewport is scrolled out of view. Choose a destination folder once. Each selection creates its own timestamped PNG. When the export succeeds, the file manager reveals the first image. Missing previews are labelled. Source models and textures stay in memory. Design and preview do not change game files or enabled mods. Placement uses a temporary profile with the verified content packages of the selected snapshot.

Project and folder management saves automatically. In the designer, choose **Save** to commit edits to the library. Switching tools preserves the open view and pending changes for the session. Returning to Projects or closing Tools with pending changes offers **Save**, **Discard changes** and **Cancel**. Saving a design is separate from writing a new snapshot. The file contains layout data and hardware identities, including the mod version and source. If the matching pack is removed or updated, its position stays reserved. Restore the package or replace that device in the layout. **No model** means there is no supported exact preview. The 3D view reports omitted devices. An unreadable design library is preserved.

## Preview check on Windows

The v0.2.0-dev001 offscreen catalog test drew front views for 401 of 401 Workshop devices and 71 of 72 Vanilla devices. All 276 Workshop servers and all 24 Vanilla servers rendered. The 4-Slot Aggregation Chassis still lacked an unambiguous model. The image toggle was tested independently with synthetic card images. This check covers the local catalog at test time.

### Earlier checks

Public 0.2.1 does not include the 12U communications cabinet model. The 12U drawing remains available. The 3D viewer cannot show that cabinet on this version. In the local 0.2.1 catalog, 445 of 446 items had front previews. The 4-Slot Aggregation Chassis had no unique matching model.

The local Uptime 0.2.2 check rendered the following fronts in memory. Counts depend on the installed game and packs.

| Hardware | Vanilla | Installed Workshop |
| --- | ---: | ---: |
| Servers | 24/24 | 276/276 |
| Switches | 17/18 | 57/57 |
| Appliances | 6/6 | — |
| Gateways | 5/5 | — |
| EDDs | 6/6 | — |
| Patch panels | 6/6 | — |
| Cable managers | 4/4 | 22/22 |
| Blanking panels | 3/3 | 22/22 |

The 5U **4-Slot Aggregation Chassis** has no uniquely matched static model in this installation. It remains a labeled placement in the front layout. All four selectable rack sizes rendered with hardware at the lowest and highest positions. A mixed 42U rack with 12 occupied units also rendered on the GPU. These checks cover model loading, mounting and non-empty renders. They do not compare the image against an in-game screenshot.
