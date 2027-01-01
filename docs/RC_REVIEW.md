# v0.1.3 local review

Open dev/noryx-uptime-tools.exe. Diagnostics stays disabled. The public-only build refreshes this fixed executable and keeps the separate Lab out of the delivery.

To see an available update without publishing a future version, open target/update-test/noryx-uptime-tools-update-test.exe. This existing standalone launcher creates a temporary isolated app copy; the normal client has no Local test badge. Do not select real saves in a development updater test.

- Start on Mod manager. Direct top tabs open Mod manager, New sandbox and Settings. Settings stays last among tools; only an available update adds a blue action after it. No Dashboard, Home button or command dropdowns are present. Tool actions remain on their pages.
- Check the status row on every page: the entire 320 px left field is reserved for Uptime. All field, spacer and content gaps are 8 px, including outside margins. Neutral fields use the container surface. Short state labels/context names are uppercase; raw details preserve casing.
- Long activity/error text must consume empty space before clipping and preserve the context badge.
- New sandbox retains the 650 ms minimum options dialog without delaying slow reads further.
- No Updates button appears in the header without an available version. A blue Update available action opens the Markdown review when available. Settings → About → App updates provides manual checks.
- When skipping releases, verify the target is latest and the notes cover intervening stable versions newest first.
- Check heading/list/bold/code/link formatting and scrolling. Notes do not fetch embedded images or execute HTML.
- Back/Escape and the top navigation remain available; going back preserves the current save/snapshot selection. A background update check must not silently change the target being reviewed.
- Only Update and restart starts installation; inspect changes before confirming.

Headless GPUI tests use an in-memory TestPlatform, never a native desktop window, discovery or network installation. New native GUI use/capture requires fresh concrete consent. No CI, signing, push or publication is part of this local review handoff.

- Normal startup prefers 1800x1000 logical pixels, centered in the primary work area, with at least 5% on every side. Smaller work areas clamp each axis to 90%; the minimum size cannot force the startup window outside these bounds. On Windows the taskbar is excluded. Narrow windows use compact tool icons.
