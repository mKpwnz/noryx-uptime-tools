# NORYX | Uptime Tools v0.1.5

Want to see which customers run workloads on a particular server? Open a server in **Hardware & parts**, switch to **Workloads**, then select a workload to see the customer and the resources reserved for it.

## Follow workloads across your data center
- Open **Business → Workloads** to see customer requests alongside saved placements. Filter by type, customer or server, and select several values at once.
- Check vCPU, RAM, storage, IOPS and GPU allocations where the game recorded them. A request without a matching server stays separate from confirmed placements.
- Move between customers, workloads and servers on dedicated pages. Use **Back** to return to the list you were browsing.

## Explore installed mods in 3D
- Open **Mod Explorer** without loading a save. Pick a mod, search its hardware by name or specs, and rotate, pan or zoom in on supported servers and switches.
- Check requirements and conflicts. With a snapshot selected, you can also compare installed and saved mod versions.
- Open the Steam Workshop from your search. You still manage subscriptions in Steam.

## Track down problems in a save
- Check **Overview** for open incidents, confirmed causes and affected customers where recorded.
- See when service replicas share a rack or availability zone. Check a device’s lowest recorded part condition and open affected records from **Snapshot diagnostics**.
- If your save supports it, you can now change **Automatically evacuate stranded workloads** in **Overview**.

## Before you edit
- The editor shows what your snapshot recorded. Resource reservations can differ from live usage in Uptime.
- Choose **Apply** beside a field to stage a change. Use **Review changes** and **Save snapshot** to write a separate modded copy. Keep a backup and check the new snapshot in Uptime.

> **EXPERIMENTAL: macOS Apple Silicon (ARM64) and Intel (x64).** Both require macOS 14+ and a Metal GPU. Not notarized; native GUI/game integration remains unverified. Manual updates only.

Startup or rendering may fail.

## Downloads

- [Windows x64](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.5/noryx-uptime-tools-v0.1.5-windows-x64.exe)
- [Linux x86-64 AppImage](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.5/noryx-uptime-tools-v0.1.5-linux-x64.AppImage)
- [macOS Apple Silicon ARM64 — EXPERIMENTAL](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.5/noryx-uptime-tools-v0.1.5-macos-arm64.dmg)
- [macOS Intel x64 — EXPERIMENTAL](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.5/noryx-uptime-tools-v0.1.5-macos-x64.dmg)
- [Complete open-source license texts](https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.5/noryx-uptime-tools-v0.1.5-licenses.txt)

Linux requires glibc 2.39+, Vulkan and X11/Wayland. Enable **Executable as Program** once after downloading the AppImage. Native Linux game integration remains unverified.
