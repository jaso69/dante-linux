#!/usr/bin/env bash
# dist/patchred_VERSIÓN_amd64.deb, compilado en un contenedor de Ubuntu. Sirve para esa
# versión de Ubuntu y las siguientes.
#
#   scripts/deb.sh          # para Ubuntu 24.04
#   sudo apt install ./dist/patchred_VERSIÓN_amd64.deb
set -euo pipefail
cd "$(dirname "$0")/.."
[ "${1:-}" = --dentro ] || exec scripts/contenedor.sh ubuntu "${1:-24.04}" scripts/deb.sh

version=$(scripts/version.sh)
arch=$(dpkg --print-architecture)
work=$CARGO_TARGET_DIR/deb
root=$work/patchred
rm -rf "$work"
scripts/instalar-en.sh "$root"

cat > "$root/usr/share/doc/patchred/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: PatchRed
Source: https://github.com/jaso69/dante-linux

Files: *
Copyright: 2026 jaso69
License: GPL-3.0+
 El texto completo está en /usr/share/common-licenses/GPL-3.
 Las bibliotecas incluidas, en licencias-de-terceros.txt.
EOF

# Las bibliotecas enlazadas las deduce dpkg-shlibdeps; las que se cargan en marcha van a mano.
mkdir -p "$work/shlibs/debian"
printf 'Source: patchred\n\nPackage: patchred\nArchitecture: any\n' > "$work/shlibs/debian/control"
libs=$(cd "$work/shlibs" && dpkg-shlibdeps -O ../patchred/usr/bin/patchred | sed -n 's/^shlibs:Depends=//p')

mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: patchred
Version: $version
Architecture: $arch
Maintainer: jaso69 <47602096+jaso69@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: $libs, libegl1, libgl1, libwayland-client0, libwayland-egl1, libwayland-cursor0, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6
Section: sound
Priority: optional
Homepage: https://github.com/jaso69/dante-linux
Description: routing matrix for Dante audio networks
 PatchRed finds the devices of a Dante audio network, shows where each channel
 receives from and changes it with a click. It is not an Audinate product.
 .
 PatchRed encuentra los equipos de una red de audio Dante, enseña de dónde
 recibe cada canal y lo cambia con un clic. No es un producto de Audinate.
EOF
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$root/DEBIAN/md5sums"
chmod -R u=rwX,go=rX "$root"
mkdir -p dist
out=dist/patchred_${version}_$arch.deb
dpkg-deb --root-owner-group --build "$root" "$out" >/dev/null
echo "$out: $(du -h "$out" | cut -f1)"
