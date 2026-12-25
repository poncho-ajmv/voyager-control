#!/usr/bin/env bash
# Debian and Ubuntu: installs the build tools, then tests, builds and installs
# the app from this checkout. Run it again after each change.
set -euo pipefail
cd "$(dirname "$0")/../.."

[[ $EUID -ne 0 ]] || { echo "Run it without sudo; it asks for the password when needed." >&2; exit 1; }

sudo apt-get update
sudo apt-get install -y build-essential curl git libxkbcommon-x11-0 squashfs-tools
# Only the thermal modes need the module, so a failure here does not stop the build.
sudo apt-get install -y acpi-call-dkms || echo "acpi_call was not installed: thermal modes will not work." >&2

[[ -f $HOME/.cargo/env ]] && . "$HOME/.cargo/env"
if ! command -v cargo >/dev/null; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
  . "$HOME/.cargo/env"
fi

cargo test --locked
bash packaging/linux/build.sh
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
sudo apt-get install -y --reinstall "./dist/voyager-control_${version}_amd64.deb"
voyager-control --report > dist/report.txt
echo "Installed. Open Voyager Control from the menu. Report: dist/report.txt"
