# NORYX | Uptime Tools v0.2.2

## Add Lua mods to an existing save

You can now add a standalone Lua gameplay mod such as **Auto Accept Contracts** to a compatible Uptime 0.2.2 snapshot.

1. Open **Savegame editor → Mods** and add the installed mod.
2. Select **Review changes** and check every script listed, including scripts already in the save. Choose **Allow Lua & review** only if you trust them all.
3. After the private load and reload succeed, select **Save snapshot**. Load the new copy in Uptime to initialize the mod. For Auto Accept Contracts, open **Dashboard → Auto Accept Contracts** and enable **Accept new orders**.

Tools preserves the original and writes a verified backup. Adding a script changes only the mod registry in the new snapshot. Modded runs lose achievements, leaderboard scores and Steam statistics.

**Compatibility** — Use matching game and snapshot versions. Keep the required mods installed. Script removal, scenario changes and adding combined Lua/content packs remain unsupported. The check verifies startup and reload. Later gameplay events depend on the mod.

[Handbook](https://noryx.mkpwnz.de/tools) · [Previous release](https://github.com/mKpwnz/noryx-uptime-tools/releases/tag/v0.2.1)

## Platforms
- Windows x64 requires DirectX and matching native Uptime tools.
- Linux x86-64 requires glibc 2.43+, Vulkan and X11 or Wayland. Native game integration remains unverified.
- Both macOS builds are experimental. They require macOS 14+ and Metal. The apps are not notarized. Update manually.

[Downloads](https://github.com/mKpwnz/noryx-uptime-tools/releases/tag/v0.2.2)
