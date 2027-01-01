# NORYX | Uptime Tools v0.2.1

## Game detection
- **Keep your preferred Uptime folder.** Choose **Settings → Game & mods → Uptime installation → Change** once. Tools remembers the folder across restarts and refreshes. If the drive is disconnected, Tools can use another detected installation. Choose **Use automatic detection** to clear your preference.
- **Linux** now follows Steam library links and distinguishes paths that differ only by letter case. Existing Steam installations take priority over extra search locations and leftover game folders. If detection still fails, select the folder containing `Uptime.x86_64` and the matching native ModSDK.

## Hardware & parts
- Scrolling through large inventories takes less work. The editor now looks up device records directly and draws only the part rows in view.

## Sandbox
- Fixed **Too many starter ports** when the starting EDD has more than 128 ports. If a starter profile cannot be read, the rest of the hardware catalog stays available.

## Updates
- The Windows and Linux updater in v0.2.1 supports packages up to **512 MiB** and verifies the download before installation. If an older updater cannot find the new versioned file or complete the download, close Tools and replace it manually with the matching package.
- Rack Studio designs still contain components and mounting positions only. Connect cables in Uptime after placement. MPO panels and cassettes require **Uptime 0.2.2 or later**.

[Handbook](https://noryx.mkpwnz.de/tools) · [Previous release](https://github.com/mKpwnz/noryx-uptime-tools/releases/tag/v0.2.0)

## Platforms
- Windows x64 requires DirectX and matching native Uptime tools.
- Linux x86-64 requires glibc 2.43+, Vulkan and X11 or Wayland. Native game integration remains unverified.
- Both macOS builds are experimental. They require macOS 14+ and Metal. The apps are not notarized. Update manually.

[Downloads](https://github.com/mKpwnz/noryx-uptime-tools/releases/tag/v0.2.1)
