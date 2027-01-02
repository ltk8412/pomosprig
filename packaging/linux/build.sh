#!/usr/bin/env bash
set -euo pipefail

if [[ $(uname -sm) != "Linux x86_64" ]]; then
    echo "PomoSprig AppImage packaging requires x86-64 Linux." >&2
    exit 1
fi

mkdir -p target/tools
work=$(mktemp -d "$PWD/target/appimage.XXXXXXXX")
trap 'rm -rf "$work"' EXIT

if ! deploy=$(command -v linuxdeploy); then
    release=1-alpha-20251107-1
    checksum=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
    url="https://github.com/linuxdeploy/linuxdeploy/releases/download/$release/linuxdeploy-x86_64.AppImage"
    deploy="$PWD/target/tools/linuxdeploy-$release"
    verify() {
        printf '%s  %s\n' "$checksum" "$1" | sha256sum --check --status
    }
    if [[ ! -f "$deploy" ]] || ! verify "$deploy"; then
        echo "Downloading linuxdeploy $release for AppImage packaging..."
        if ! curl -fsSL --retry 3 "$url" -o "$work/linuxdeploy"; then
            echo "Could not download $url. Install linuxdeploy on PATH or retry with GitHub access." >&2
            exit 1
        fi
        if ! verify "$work/linuxdeploy"; then
            echo "linuxdeploy checksum mismatch. Refusing to run the download." >&2
            exit 1
        fi
        mv "$work/linuxdeploy" "$deploy"
    fi
    chmod +x "$deploy"
fi

version=$(awk -F '"' '/^version =/ {print $2; exit}' desktop/Cargo.toml)
name="PomoSprig-$version-x86_64.AppImage"
export LDAI_OUTPUT="$work/$name"
export APPIMAGE_EXTRACT_AND_RUN=1
install -Dm644 desktop/vendor/gpui-component/LICENSE-APACHE "$work/AppDir/usr/share/licenses/pomosprig/gpui-component-LICENSE"
install -Dm644 desktop/assets/icons/LICENSE "$work/AppDir/usr/share/licenses/pomosprig/tabler-icons-LICENSE"
"$deploy" --appdir "$work/AppDir" --executable desktop/target/release/pomosprig \
    --desktop-file packaging/linux/pomosprig.desktop --icon-file packaging/linux/pomosprig.png \
    --output appimage
test -x "$LDAI_OUTPUT"
mv "$LDAI_OUTPUT" "target/$name"
echo "Built target/$name"
