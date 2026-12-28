#!/usr/bin/env bash
# Compila y deja en una carpeta lo que llevan los dos paquetes. Lo usan deb.sh y rpm.sh.
#
#   scripts/instalar-en.sh CARPETA
set -euo pipefail
root=$(realpath -m "$1")
cd "$(dirname "$0")/.."
cargo build --release --locked -p patchred-ui
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/patchred" "$root/usr/bin/patchred"
strip "$root/usr/bin/patchred"
install -Dm644 empaquetado/patchred.desktop -t "$root/usr/share/applications"
install -Dm644 empaquetado/patchred.svg -t "$root/usr/share/icons/hicolor/scalable/apps"
install -Dm644 empaquetado/io.github.jaso69.patchred.metainfo.xml -t "$root/usr/share/metainfo"
install -Dm644 README.md -t "$root/usr/share/doc/patchred"
python3 scripts/licencias.py > "$root/usr/share/doc/patchred/licencias-de-terceros.txt"
