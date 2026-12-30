# Rack Studio · v0.1.33 local preview

## Projects

Use **New project** to create a project, then browse the folder tree or the path above the list. Right-click a folder to rename it or create a subfolder or rack inside. Right-click the empty list for actions in the current folder. Search across projects by rack, folder, model or local device name. Sort racks by name, capacity or estimated cost.

Choose **New rack** to open a blank layout. Select an existing rack to switch between **Layout**, **3D** and **Devices** in the preview. Switch labels on or off independently of the designer. Drag a rack to a folder or the project root within its project. Use **Rename** and **Duplicate** above the list. Choose **Open rack** to edit the design or **Open in new window** to edit in another window. **Place rack in savegame** starts a separate purchase review for the saved design.

Older local layouts appear under **My designs**. There is no longer a 32-design limit. A 32 MiB safety limit applies to the whole library.

Different racks can be saved from separate windows. If the same rack was changed elsewhere, Tools keeps the pending edits open and blocks replacement. Folder management, duplication, deletion, catalog refresh and placement stay in the main window. Reopen a separate designer to pick up a refreshed catalog.

## Designer

**Live 3D** is the initial view. Change it in **Settings → General → Rack Studio default view**. The camera controls float at the top of the preview and mouse controls appear along the bottom.

Each design represents one rack. The first design starts at 42U. The top bar shows the rack name, project, height, device count and estimated hardware cost. Cost updates as you add and remove devices. Design-only items are counted separately. The in-game purchase review confirms the actual amount. Open **Settings** to rename the rack or choose 4U, 12U, 24U or 42U. Choose **Save settings** to apply both changes. The same dialog lets you duplicate or delete a design. The two wall racks occur in starting layouts. The Uptime 0.2.2 store lists the 24U and 42U racks. Existing 48U designs retain their placements. Moving to a smaller rack requires every device to fit.

## Presets

**New from preset** creates a separate design. Its height and top device are fixed. The rest of the rack is yours to plan. Duplicating a preset keeps the lock.

| Preset | Height | Fixed hardware |
| --- | ---: | --- |
| Campus · Uplink | 42U | MPO-P6 at U42 |
| Campus · Gateway | 12U | MPO-P6 at U12 |
| Small DC · Uplink | 42U | 4×25G EDD at U42 |
| Garage · Wall | 4U | 1×1G ONT at U4 |
| Basement · Wall | 4U | 2×1G ONT at U4 |

## MPO panels

**MPO-T6** has a bank of ten MPO ports on the left and five cassette bays. Every unoccupied bay has a blank plate. Select the panel to toggle bays 1–5 or use **Fill** and **Clear**. Each 16F cassette enables its corresponding pair of MPO ports and adds eight LC duplex ports. Bays 1 and 5, for example, enable MPO ports 1–2 and 9–10. Both the front and 3D view reflect the selected bays.

**MPO-P6** uses six fully populated MPO adapter plates with six through connections each. All 36 connections are MPO. There are no LC breakouts. This panel is also available under **Patch panel** for custom designs.

## Arrange hardware

1. The catalog groups cards by rack height. Collapse or expand a group by its heading. Beside the search field, choose **All**, **Vanilla**, **Modded** or any combination of individual sources. Use the buttons below the search field to filter by type. The source picker shows the mod name and version. Hover for its package ID and location. The catalog displays up to two columns through 2560 logical pixels, with or without Live 3D. Each front shows the product label and source icon. The cube marks Vanilla hardware and the package marks a mod. Hover over a card for its source, price and available specifications. **Refresh mod list** picks up changed installations.
2. Drag a card onto the rack, or select it and click the top unit you want to occupy. The translucent preview highlights each U in a valid target. A 2U server dropped on U41 fills U41 and U40. If it cannot fit downwards, Studio moves it up within the same gap. Dropping on any of four consecutive free units fills that gap with a 4U server. U1 is always at the bottom.
3. Click additional free positions to repeat the placement. Placing an MPO-T6 opens the cassette controls immediately. Choose **Done** to end placement. Drag an installed device to move it. Hover over a device to reveal its red **×** or click the device and choose **Delete**. Fixed equipment has no removal button. Occupied or out-of-range placements leave the original layout intact.
4. **Undo** reverses the most recent design change in this session. **Labels** toggles the name overlays.

Both rails show every individual U in the designer and comparison, including the units covered by a single device. Click or right-click a device to highlight it in blue and open its menu. Edit its **Local name**, configure a tray or remove the device. Clear the name and click the save icon to restore its original label. Names belong to individual placements in the design library. They never rename the catalog entry or a purchased device. Fixed equipment can be labeled but cannot be moved or removed.

## Inspect the rack

**Layout** gives the rack and catalog the full workspace. **Live 3D** adds a preview on the left that updates as you edit the layout in the middle. **3D only** gives the preview the full workspace. Drag to orbit, hold Shift and drag to pan, and scroll to zoom. **Front**, **Rear**, **Studio** and **Fit** provide fixed views and framing. Hardware is placed in the layout.

Rack Studio shows the connection side of servers and SIEM appliances in the catalog, layout, 3D view and export. It uses PSU socket markers where available and otherwise uses the mounting geometry and native model convention. In 3D the centre of a 1U face aligns with the printed number. A larger face is centred between the first and last numbers it covers.

Rack Studio always renders high-resolution fronts and reads supported Vanilla base-color textures and material parameters. The viewer uses its own studio lighting. Unavailable texture maps fall back to the supported material or palette. Detailed racks can exceed the 3D viewer's memory and geometry limits. Front layout remains available.

The planner checks U occupancy. Check rear clearance in 3D, especially for shallow wall cabinets. The designer adds up available per-unit prices. The count beside a partial estimate shows how many devices lack a usable price. Click the cost for unit positions, missing prices, unavailable products and cassette adjustments. Placement shows a 3D rack and front layout and groups identical products by source, version and configuration. It replaces estimates with checked prices during review. The layout does not simulate power, cooling, wiring or availability in a particular scenario.

## Refreshing sources

Use **Source update** in the main window to refresh savegames, installed mods or sandbox options. Each command shows its progress. Refreshing savegames or packages clears the previous placement review. Select the snapshot again to check the latest data.

## Placement

A progress dialog tracks snapshot checks, purchase review and saving. During review, it shows the current package or device, the private runner startup time and the verification step. Large snapshots with several mods can take longer to open. Each private runner has up to 90 seconds to announce its protocol. If it exits or times out, check the installed game version and the required mods before retrying. A failed review leaves the source snapshot unchanged.

1. Select the saved rack in **Projects** and choose **Place rack in savegame**. Use **All**, **Stable** or **Beta** to find a savegame, then pick a snapshot. Beta runs have a **[BETA]** prefix and use their own run names. Tools compares the snapshot's CSIM format with the installed runner. **Create compatible copy** upgrades eligible older snapshots through Uptime. This explicit action writes a separate snapshot, backup and receipt. It leaves the original unchanged. Legacy upgrades require a built-in scenario without mods. Modern upgrades require the exact original packages and separate consent for any Lua scripts. A newer snapshot needs a newer game. Tools never downgrades a snapshot.

   Choose **Next · Components** to see the 3D rack, front layout and prices. Check products or click individual devices. Excluded units are dimmed in the layout and omitted from the 3D view. Use **Snapshot** to choose a different source. Unconfirmed Savegame editor changes stay in that editor.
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

## Sources and storage

Tools shares the Mod Explorer catalog. Uptime does not have to be running. Reading Vanilla metadata uses the installed catalog helper. Rack Studio prepares all available front images in memory before showing the library. It shares these images with additional designer windows. Refreshing sources rebuilds them. **Export PNG** lets you select any combination of **Designer**, **Current 3D view**, **3D Front**, **3D Rear**, **3D Studio** and **Gallery**. The gallery combines all five views in one PNG. The current view uses the active camera or the studio angle in layout mode. The 3D exports require an available model for every device. The designer sheet includes labels, an estimate and per-device U positions. The sheet uses the complete design and HQ fronts even when the viewport is scrolled out of view. Choose a destination folder once. Each selection creates its own timestamped PNG. When the export succeeds, the file manager reveals the first image. Missing previews are labelled. Source models and textures stay in memory. Design and preview do not change game files or enabled mods. Placement uses a temporary profile with the verified content packages of the selected snapshot.

The Windows library is `%APPDATA%\NORYX\UptimeTools\rack-designs.json`. Project and folder management saves automatically. In the designer, choose **Save** to commit edits to the library. Switching tools preserves the open view and pending changes for the session. Returning to Projects or closing Tools with pending changes offers **Save**, **Discard changes** and **Cancel**. Saving a design is separate from writing a new snapshot. The file contains layout data and hardware identities, including the mod version and source. If the matching pack is removed or updated, its position stays reserved. Restore the package or replace that device in the layout. **No model** means there is no supported exact preview. The 3D view reports omitted devices. An unreadable design library is preserved.

## Preview check on Windows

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
