#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")/../.."
project_root="$PWD"
[[ $# -ge 2 && $# -le 3 ]] || { printf 'Usage: build-dmg.sh [arm64|x64] VERSION\n' >&2; exit 2; }
architecture="$1"
version="$2"
build_kind="${3:-release}"
build_suffix=""
dev_build=false
case "$build_kind" in
    release) ;;
    dev) build_suffix=-dev; dev_build=true ;;
    *) printf 'Expected release or dev build kind.\n' >&2; exit 2 ;;
esac
case "$architecture" in
    arm64) macho_architecture=arm64 ;;
    x64) macho_architecture=x86_64 ;;
    *) printf 'Unsupported Mac architecture.\n' >&2; exit 2 ;;
esac
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-rc[1-9][0-9]*)?$ ]] || exit 2
[[ "$(uname -s)" == Darwin ]] || { printf 'DMG packaging requires macOS.\n' >&2; exit 2; }
output="$project_root/target/macos/$architecture$build_suffix"
bundle="$output/NORYXUptimeTools.app"
[[ -d "$bundle" && ! -L "$bundle" ]] || { printf 'Expected the checked NORYXUptimeTools.app bundle.\n' >&2; exit 2; }
codesign --verify --deep --strict "$bundle"
[[ "$(plutil -extract NoryxDevBuild raw -o - "$bundle/Contents/Info.plist")" == "$dev_build" ]] || { printf 'Dev/public bundle mismatch.\n' >&2; exit 2; }
delivery="$project_root/dist/noryx-uptime-tools-$version-macos-$architecture$build_suffix-dmg"
mkdir -p "$delivery"
image="$delivery/noryx-uptime-tools-macos-$architecture$build_suffix.dmg"
staging="$(mktemp -d "$output/dmg-stage.XXXXXX")"
mountpoint="$(mktemp -d "$output/dmg-mount.XXXXXX")"
mounted=false
cleanup() {
    local status=$?
    if [[ "$mounted" == true ]]; then
        if hdiutil detach "$mountpoint" -quiet; then mounted=false; else status=1; fi
    fi
    if [[ "$staging" == "$output"/dmg-stage.* && -d "$staging" && ! -L "$staging" ]]; then
        rm -rf -- "$staging"
    fi
    if [[ "$mounted" == false && "$mountpoint" == "$output"/dmg-mount.* ]]; then
        rmdir -- "$mountpoint" || status=1
    fi
    exit "$status"
}
trap cleanup EXIT
ditto "$bundle" "$staging/NORYXUptimeTools.app"
ln -s /Applications "$staging/Applications"
hdiutil create -quiet -volname "NORYXUptimeTools-$architecture$build_suffix" -srcfolder "$staging" -format UDZO -fs HFS+ -ov "$image"
hdiutil verify "$image"
hdiutil attach -readonly -nobrowse -mountpoint "$mountpoint" "$image" > "$output/dmg-attach.txt"
mounted=true
app="$mountpoint/NORYXUptimeTools.app"
[[ -x "$app/Contents/MacOS/noryx-uptime-tools" ]]
[[ "$(plutil -extract NoryxDevBuild raw -o - "$app/Contents/Info.plist")" == "$dev_build" ]]
[[ "$(lipo -archs "$app/Contents/MacOS/noryx-uptime-tools")" == "$macho_architecture" ]]
[[ "$(plutil -extract CFBundleShortVersionString raw -o - "$app/Contents/Info.plist")" == "${version%%-*}" ]]
codesign --verify --deep --strict "$app"
hdiutil detach "$mountpoint" -quiet
mounted=false
shopt -s nullglob dotglob
entries=("$delivery"/*)
[[ ${#entries[@]} -eq 1 && "${entries[0]}" == "$image" && -f "$image" && ! -L "$image" ]] || {
    printf 'Mac delivery must contain only the Tools DMG.\n' >&2; exit 2;
}
shasum -a 256 "$image" > "$output/SHA256SUMS.txt"
printf 'Built and verified macOS DMG: %s\n' "$image"
