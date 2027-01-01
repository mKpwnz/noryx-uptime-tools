#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
project_root="$PWD"
[[ $# -le 2 && ( $# -lt 2 || "$2" == --dev-build ) ]] || { printf 'Usage: bash build-macos.sh [arm64|x64] [--dev-build]\n' >&2; exit 2; }
dev_build=false
build_features=""
build_suffix=""
build_kind=release
display_name='NORYX | Uptime Tools'
if [[ "${2:-}" == --dev-build ]]; then
    dev_build=true
    build_features=dev-build
    build_suffix=-dev
    build_kind=dev
    display_name='NORYX | Uptime Tools (DEV BUILD)'
fi
architecture="${1:-arm64}"
case "$architecture" in
    arm64)
        target=aarch64-apple-darwin
        macho_architecture=arm64
        linker_variable=CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER
        ;;
    x64)
        target=x86_64-apple-darwin
        macho_architecture=x86_64
        linker_variable=CARGO_TARGET_X86_64_APPLE_DARWIN_LINKER
        ;;
    *) printf 'Usage: bash build-macos.sh [arm64|x64]\n' >&2; exit 2 ;;
esac
[[ "$(uname -s)" == Darwin ]] || { printf 'Run this build on macOS with full Xcode.\n' >&2; exit 2; }
for tool in cargo rustc rustup jq xcrun iconutil codesign ditto plutil lipo otool hdiutil; do
    command -v "$tool" >/dev/null || { printf 'Missing build tool: %s\n' "$tool" >&2; exit 2; }
done
xcrun --find metal
xcrun --find metallib
host="$(rustc -vV | sed -n 's/^host: //p')"
case "$host" in
    aarch64-apple-darwin|x86_64-apple-darwin) ;;
    *) printf 'A macOS Apple Silicon or Intel host is required: %s\n' "$host" >&2; exit 2 ;;
esac
rustup target list --installed | grep -Fx "$target" >/dev/null || {
    printf 'Missing Rust target. Install with: rustup target add %s\n' "$target" >&2
    exit 2
}
SDKROOT="$(xcrun --sdk macosx --show-sdk-path)"
export SDKROOT
[[ -d "$SDKROOT" ]] || { printf 'The macOS SDK directory is unavailable.\n' >&2; exit 2; }
linker="$(xcrun --sdk macosx --find clang)"
export "$linker_variable=$linker"
export CARGO_TARGET_DIR="$project_root/target/cargo-macos-$architecture"
export MACOSX_DEPLOYMENT_TARGET=14.0
output="$project_root/target/macos/$architecture$build_suffix"
mkdir -p "$output" dist
xcrun swift -framework CoreGraphics build-support/macos-graphics.swift > "$output/graphics-capabilities.json"
cat "$output/graphics-capabilities.json"
cargo fmt --all --check
cargo metadata --locked --format-version 1 --no-deps > "$output/workspace.json"
version="$(jq -er '.packages[] | select(.name == "noryx-uptime-tools") | .version' "$output/workspace.json")"
package_id="$(jq -er '.packages[] | select(.name == "noryx-uptime-tools") | .id' "$output/workspace.json")"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-rc[1-9][0-9]*)?$ ]] || { printf 'Expected a patch or RC version.\n' >&2; exit 2; }
cargo run --manifest-path tools/notices/Cargo.toml --locked --target "$host" -- "$project_root" "$target" "$output/THIRD_PARTY_NOTICES.txt"
export NORYX_NOTICES_FILE="$output/THIRD_PARTY_NOTICES.txt"
cargo clippy -p noryx-uptime-tools --target "$target" --all-targets --no-default-features --features "$build_features" --locked -- -D warnings
cargo test -p noryx-uptime-tools --target "$host" --no-default-features --features "$build_features" --locked
cargo build -p noryx-uptime-tools --target "$target" --release --no-default-features --features "$build_features" --locked --timings --message-format json-render-diagnostics > "$output/build.jsonl"
jq -s -e --arg id "$package_id" --argjson dev "$dev_build" '[.[] | select(.reason == "compiler-artifact" and .package_id == $id and (.target.kind | index("bin"))) | (.features | index("dev-build") != null)] | length == 1 and .[0] == $dev' "$output/build.jsonl" >/dev/null
binary="$CARGO_TARGET_DIR/$target/release/noryx-uptime-tools"
[[ "$(lipo -archs "$binary")" == "$macho_architecture" ]] || { printf 'Expected a %s-only macOS executable.\n' "$macho_architecture" >&2; exit 2; }
otool -L "$binary" > "$output/linked-libraries.txt"
otool -l "$binary" > "$output/macho-load-commands.txt"
if [[ "$host" == "$target" ]]; then
    "$binary" --verify-assets > "$output/asset-verification.json"
    jq -e --arg version "$version" --argjson dev "$dev_build" '.platform == "macos" and .version == $version and (.embedded_attributions and .license_texts == "release-asset") and (.preview_tools == false) and (.dev_build == $dev)' "$output/asset-verification.json" >/dev/null
else
    jq -n --arg host "$host" --arg target "$target" --arg version "$version" --arg architecture "$architecture" --argjson dev "$dev_build" \
        '{host:$host,target:$target,version:$version,architecture:$architecture,dev_build:$dev,runtime_verified:false,reason:"The delivery architecture differs from the native host"}' > "$output/cross-verification.json"
fi
icon_source="$(jq -s -er --arg id "$package_id" '[.[] | select(.reason == "build-script-executed" and .package_id == $id) | .out_dir] | unique | if length == 1 then .[0] else error("Expected one Tools build-script output") end' "$output/build.jsonl")"
bundle="$output/NORYXUptimeTools.app"
[[ ! -L "$bundle" ]] || { printf 'App bundle must not be a symlink.\n' >&2; exit 2; }
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources" "$output/Noryx.iconset"
install -m 755 "$binary" "$bundle/Contents/MacOS/noryx-uptime-tools"
for size in 16 32 128 256 512; do
    install -m 644 "$icon_source/noryx-$size.png" "$output/Noryx.iconset/icon_${size}x${size}.png"
    doubled=$((size * 2))
    install -m 644 "$icon_source/noryx-$doubled.png" "$output/Noryx.iconset/icon_${size}x${size}@2x.png"
done
iconutil --convert icns --output "$bundle/Contents/Resources/Noryx.icns" "$output/Noryx.iconset"
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleIdentifier</key><string>com.noryx.uptime-tools</string>
    <key>CFBundleName</key><string>NORYXUptimeTools</string>
    <key>CFBundleDisplayName</key><string>$display_name</string>
    <key>NoryxDevBuild</key><$dev_build/>
    <key>CFBundleExecutable</key><string>noryx-uptime-tools</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleIconFile</key><string>Noryx.icns</string>
    <key>CFBundleShortVersionString</key><string>${version%%-*}</string>
    <key>CFBundleVersion</key><string>${version%%-*}</string>
    <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
PLIST
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - --timestamp=none "$bundle"
codesign --verify --deep --strict --verbose=2 "$bundle"
[[ "$(lipo -archs "$bundle/Contents/MacOS/noryx-uptime-tools")" == "$macho_architecture" ]] || { printf 'Bundle executable architecture mismatch.\n' >&2; exit 2; }
if [[ "$host" == "$target" ]]; then
    "$bundle/Contents/MacOS/noryx-uptime-tools" --verify-assets > "$output/bundle-verification.json"
    jq -e --arg version "$version" --argjson dev "$dev_build" '.platform == "macos" and .version == $version and (.embedded_attributions and .license_texts == "release-asset") and (.preview_tools == false) and (.dev_build == $dev)' "$output/bundle-verification.json" >/dev/null
fi
bash packaging/macos/build-dmg.sh "$architecture" "$version" "$build_kind"
printf 'Host: %s | Target: %s\nAd-hoc signed; Apple notarization and native GUI/game validation are still required.\n' "$host" "$target"
