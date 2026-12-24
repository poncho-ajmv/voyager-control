#!/usr/bin/env bash
# Builds the Linux .deb and AppImage into dist/. The oldest supported glibc is
# the one of the system that runs this script; releases use Ubuntu 22.04.
set -euo pipefail
cd "$(dirname "$0")/../.."

RUNTIME_URL=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
# Loaded with dlopen and missing on some desktops, so the AppImage carries them.
BUNDLED_LIBS=(libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1)

[[ $(uname -m) == x86_64 ]] || { echo "Only x86_64 is supported." >&2; exit 1; }
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --locked
binary=${CARGO_TARGET_DIR:-target}/release/voyager-control
glibc=$(objdump -T "$binary" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p dist

install_tree() {
  install -Dm755 "$binary" "$1/usr/bin/voyager-control"
  install -Dm644 packaging/linux/voyager-control.desktop "$1/usr/share/applications/voyager-control.desktop"
  install -Dm644 assets/voyager-logo.png "$1/usr/share/icons/hicolor/128x128/apps/voyager-control.png"
  install -Dm644 packaging/linux/70-voyager-control.rules "$1/usr/lib/udev/rules.d/70-voyager-control.rules"
  install -Dm644 packaging/linux/voyager-control.policy "$1/usr/share/polkit-1/actions/io.github.poncho-ajmv.voyager-control.policy"
  install -Dm644 LICENSE "$1/usr/share/doc/voyager-control/copyright"
}

deb=$work/deb
install_tree "$deb"
mkdir "$deb/DEBIAN"
cat > "$deb/DEBIAN/control" <<EOF
Package: voyager-control
Version: ${version/-/\~}
Architecture: amd64
Maintainer: poncho-ajmv <poncho-ajmv@users.noreply.github.com>
Installed-Size: $(du -sk "$deb/usr" | cut -f1)
Depends: libc6 (>= ${glibc#GLIBC_}), libgcc-s1, libgl1, libegl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrender1, libxkbcommon0, libxkbcommon-x11-0, pkexec | policykit-1, udev
Recommends: zenity | kdialog
Suggests: acpi-call-dkms
Section: utils
Priority: optional
Homepage: https://github.com/poncho-ajmv/voyager-control
Description: Control for the Corsair Voyager a1600 (Linux beta)
 S keys, LCD, keyboard lighting, profiles, sensors and thermal modes.
 Thermal modes also need the acpi_call kernel module (acpi-call-dkms).
EOF
cat > "$deb/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
# Applies the device rules without a reboot. There is no udev inside containers.
if command -v udevadm >/dev/null; then
  udevadm control --reload || true
  udevadm trigger --subsystem-match=hidraw || true
fi
EOF
chmod 755 "$deb/DEBIAN/postinst"
dpkg-deb --root-owner-group -Zxz --build "$deb" "dist/voyager-control_${version}_amd64.deb"

app=$work/AppDir
install_tree "$app"
mkdir -p "$app/usr/lib"
for lib in "${BUNDLED_LIBS[@]}"; do
  source=$(ldconfig -p | awk -v lib="$lib" '$1 == lib && /x86-64/ { print $NF; exit }')
  [[ -n $source ]] || { echo "Missing $lib (install libxkbcommon-x11-0)." >&2; exit 1; }
  cp -L "$source" "$app/usr/lib/"
  package=${lib%.so.*}${lib##*.so.}
  [[ $lib == *-x11.so.0 ]] && package=libxkbcommon-x11-0
  install -Dm644 "/usr/share/doc/$package/copyright" "$app/usr/share/doc/$package/copyright"
done
cp packaging/linux/voyager-control.desktop assets/voyager-logo.png "$app/"
mv "$app/voyager-logo.png" "$app/voyager-control.png"
ln -s voyager-control.png "$app/.DirIcon"
cat > "$app/AppRun" <<'EOF'
#!/bin/sh
here=$(dirname "$(readlink -f "$0")")
export LD_LIBRARY_PATH="$here/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$here/usr/bin/voyager-control" "$@"
EOF
chmod 755 "$app/AppRun"

curl -fsSL "$RUNTIME_URL" -o "$work/runtime"
echo "$RUNTIME_SHA256  $work/runtime" | sha256sum --check --quiet
mksquashfs "$app" "$work/app.squashfs" -root-owned -noappend -comp zstd -quiet -no-progress
image=dist/VoyagerControl-v$version-linux-x86_64.AppImage
cat "$work/runtime" "$work/app.squashfs" > "$image"
chmod 755 "$image"
ls -l dist
