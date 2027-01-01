#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")/../.."
project_root="$PWD"
binary="${1:?Pass the compiled Linux executable}"
output="${2:?Pass the AppImage output filename}"
cache="$project_root/target/linux/appimage-tools"
mkdir -p "$cache" "$project_root/target/linux/appimage-work"

fetch_tools() {
    local count=0 name digest url
    while read -r name digest url; do
        ((count+=1))
        [[ $count -le 3 && $name != */* && $digest =~ ^[0-9a-f]{64}$ ]] || return 1
        if [[ ! -f "$cache/$name" ]]; then
            curl --fail --location --retry 2 --connect-timeout 15 --max-time 180 "$url" -o "$cache/$name.part"
            printf '%s  %s\n' "$digest" "$cache/$name.part" | sha256sum --check --status
            mv -- "$cache/$name.part" "$cache/$name"
        fi
        printf '%s  %s\n' "$digest" "$cache/$name" | sha256sum --check --status
        chmod 755 "$cache/$name"
    done < packaging/linux/tools.lock
    [[ $count -eq 3 ]]
}

bundle() {
    local -a libraries=() command=()
    local soname location
    for soname in libxkbcommon-x11.so.0 libxkbcommon.so.0 libxcb-cursor.so.0 libX11-xcb.so.1 libwayland-client.so.0 libwayland-cursor.so.0 libwayland-egl.so.1 libfontconfig.so.1 libfreetype.so.6 libvulkan.so.1 libxcb.so.1 libxcb-xkb.so.1 libX11.so.6 libXau.so.6 libXdmcp.so.6 libbsd.so.0 libmd.so.0 libexpat.so.1 libz.so.1 libbz2.so.1.0 libpng16.so.16 libbrotlidec.so.1 libbrotlicommon.so.1; do
        location="$(ldconfig -p | awk -v name="$soname" '$1 == name && /x86-64/ && !found {print $NF; found=1}')"
        [[ -n "$location" && -f "$location" ]] || { printf 'Missing packaging library: %s\n' "$soname" >&2; return 1; }
        libraries+=(--library "$location")
    done
    command=("$cache/linuxdeploy-x86_64.AppImage" --appimage-extract-and-run --appdir "$appdir" --executable "$binary" --desktop-file packaging/linux/noryx-uptime-tools.desktop --icon-file "$appdir/noryx-uptime-tools.svg")
    "${command[@]}" "${libraries[@]}"
}

notices() {
    local file package count=0
    local notices_dir="$appdir/usr/share/doc/noryx-uptime-tools"
    mkdir -p "$notices_dir/licenses"
    cp LICENSE "$notices_dir/LICENSE"
    for license in LGPL-2 LGPL-2.1 GPL-2 GPL-3; do
        cp "/usr/share/common-licenses/$license" "$notices_dir/licenses/$license.txt"
    done
    printf '%s\n' 'AppImage static runtime source/build: https://github.com/AppImage/type2-runtime/tree/fedfad51acc2860b2916a1eef32ba4a500ff31ef' > "$notices_dir/RUNTIME_SOURCE.txt"
    cp packaging/linux/APPIMAGE_RUNTIME_LICENSE.txt "$notices_dir/licenses/AppImage-runtime.txt"
    cp target/linux/THIRD_PARTY_NOTICES.txt "$notices_dir/RUST_NOTICES.txt"
    printf 'Bundled system packages (Ubuntu archive source packages available at https://launchpad.net/ubuntu):\n' > "$notices_dir/PACKAGES.txt"
    while IFS= read -r -d '' file; do
        ((count+=1))
        [[ $count -le 128 ]] || return 1
        package="$(dpkg-query -S "$(readlink -f "$file")" 2>/dev/null | head -n 1 | sed 's/: \/.*//' || true)"
        if [[ -z "$package" ]]; then
            package="$(dpkg-query -S "/usr/lib/x86_64-linux-gnu/$(basename -- "$(readlink -f "$file")")" 2>/dev/null | head -n 1 | sed 's/: \/.*//' || true)"
        fi
        [[ -n "$package" ]] || { printf 'Missing license provenance: %s\n' "$file" >&2; return 1; }
        dpkg-query -W -f='${binary:Package} ${Version} source=${source:Package} ${source:Version}\n' "$package" >> "$notices_dir/PACKAGES.txt"
        cp "/usr/share/doc/${package%%:*}/copyright" "$notices_dir/licenses/${package//:/_}.txt"
    done < <(find "$appdir/usr/lib" -maxdepth 2 -type f -name '*.so*' -print0)
    sort -u -o "$notices_dir/PACKAGES.txt" "$notices_dir/PACKAGES.txt"
}

fetch_tools
appdir="$(mktemp -d "$project_root/target/linux/appimage-work/AppDir.XXXXXX")"
mkdir -p "$appdir/usr/bin"
install -m 755 packaging/linux/AppRun "$appdir/AppRun"
cp crates/noryx-ui/assets/noryx-icon.svg "$appdir/noryx-uptime-tools.svg"
bundle
notices
# Record the highest imported glibc symbol across the actual AppImage inputs.
glibc_requirement="$(
    find "$appdir/usr/bin" "$appdir/usr/lib" -type f \( -name 'noryx-uptime-tools' -o -name '*.so*' \) \
        -exec readelf -W --version-info {} + |
        grep -oE 'Name: GLIBC_[0-9]+(\.[0-9]+)+' | sort -Vu | tail -n 1
)"
printf 'AppImage highest glibc requirement: %s\n' "${glibc_requirement#Name: }"
ARCH=x86_64 "$cache/appimagetool-x86_64.AppImage" --appimage-extract-and-run --runtime-file "$cache/runtime-x86_64" "$appdir" "$output"
chmod 755 "$output"
printf '%s\n' "$appdir" > target/linux/appimage-appdir.txt
"$output" --appimage-extract-and-run --verify-assets > target/linux/appimage-verification.json
sha256sum "$output"
