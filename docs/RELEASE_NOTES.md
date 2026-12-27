# NORYX | Uptime Tools v0.1.12

## Choose a scenario and its mods
- Open **New run** to start a Vanilla scenario or one from a local or Steam Workshop mod. Pick the package and version you want, then review **In this run**.
- Required mods are included automatically. Add extras from **Installed mods**. Optional mods start off, and switching scenarios clears your choices.
- Standalone script mods such as **Auto LACP** are supported. If you have two copies, choose **Use copy** to switch between Local and Workshop. Review the source and version before choosing **Allow Lua for this run**. Changing the selection clears that permission.
- Name the save or keep the scenario title. **Create savegame** checks that Uptime can reopen the world with your selected mods. Your existing saves and global mod selection stay unchanged. Keep those mods installed to continue playing.
- Use **Refresh mod list** after installing or changing mods. The editor, New run and Mod Explorer share the list. Long lists now load fewer cards as you scroll.

## Open saves from Uptime 0.2.1 and 0.2.2
- Tools matches each saved mod to its version and file contents. Having a second copy installed locally or through Steam no longer blocks unrelated saves.
- Compatible newer saves can open automatically. If a setting is missing or looks wrong, **Snapshot diagnostics** explains why it is locked. Other verified settings can remain editable. If the save layout cannot be verified, Tools keeps editing locked.
- **New sandbox** supports the updated power cable layout on all four maps. Garage and Basement keep their original wall racks.
- Tools checks for duplicate rack names before saving so Uptime won’t silently rename them. Keep a backup and test edited copies in Uptime before continuing.

## Explore Vanilla and mod hardware
- Expand **Sources** in **Mod Explorer** and browse by product type. Search by name, category, ports or other specifications. Cable managers and blanking plates are included.
- Rotate supported Vanilla servers, switches, gateways, EDDs, appliances, panels, racks and modules. Inspect cable ends, the Crash Cart and its kits. Products without an exact model show a labeled sketch or specifications.
- Fixed washed-out colors on mod hardware and missing previews for Modular Collection models including **MC-B11** and **MC 400Q**.

> **EXPERIMENTAL: macOS Apple Silicon (ARM64) and Intel (x64).** Both require macOS 14+ and a Metal GPU. Not notarized; native GUI/game integration remains unverified. Manual updates only.

Startup or rendering may fail.

## Downloads
- [Windows x64](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.12/noryx-uptime-tools-v0.1.12-windows-x64.exe)
- [Linux x86-64 AppImage](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.12/noryx-uptime-tools-v0.1.12-linux-x64.AppImage)
- [macOS Apple Silicon ARM64 — EXPERIMENTAL](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.12/noryx-uptime-tools-v0.1.12-macos-arm64.dmg)
- [macOS Intel x64 — EXPERIMENTAL](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.12/noryx-uptime-tools-v0.1.12-macos-x64.dmg)
- [Complete open-source license texts](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.12/noryx-uptime-tools-v0.1.12-licenses.txt)

Linux needs Vulkan and X11/Wayland. The v0.1.4 and v0.1.5 AppImages require glibc 2.43 or newer. The v0.1.12 Linux minimum still needs verification. Enable **Executable as Program** once after downloading the AppImage. Native Linux game integration remains unverified.
