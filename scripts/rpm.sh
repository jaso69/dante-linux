#!/usr/bin/env bash
# dist/patchred-VERSIÓN-1.fcNN.x86_64.rpm, compilado en un contenedor de Fedora.
#
#   scripts/rpm.sh          # para Fedora 44 y siguientes
#   scripts/rpm.sh 45       # compilado en otra
#   sudo dnf install ./dist/patchred-VERSIÓN-1.fc44.x86_64.rpm
set -euo pipefail
cd "$(dirname "$0")/.."
[ "${1:-}" = --dentro ] || exec scripts/contenedor.sh fedora "${1:-44}" scripts/rpm.sh

version=$(scripts/version.sh)
top=$CARGO_TARGET_DIR/rpm
rm -rf "$top"
mkdir -p "$top" dist
scripts/instalar-en.sh "$top/stage"
desktop-file-validate "$top/stage/usr/share/applications/patchred.desktop"
appstream-util validate-relax --nonet "$top/stage/usr/share/metainfo/io.github.jaso69.patchred.metainfo.xml"
cp LICENSE "$top/"

# Las bibliotecas enlazadas las deduce rpmbuild; las que se cargan en marcha van a mano.
cat > "$top/patchred.spec" <<EOF
%global debug_package %{nil}
%global __strip /bin/true
Name:           patchred
Version:        $version
Release:        1%{?dist}
Summary:        Routing matrix for Dante audio networks
Summary(es):    Matriz de conexiones para redes de audio Dante
License:        GPL-3.0-or-later
URL:            https://github.com/jaso69/dante-linux
Requires:       libglvnd-egl libglvnd-glx libwayland-client libwayland-egl libwayland-cursor
Requires:       libxkbcommon libxkbcommon-x11 libX11 libX11-xcb libXcursor libXi hicolor-icon-theme

%description
PatchRed finds the devices of a Dante audio network, shows where each channel
receives from and changes it with a click. It is not an Audinate product.

%description -l es
PatchRed encuentra los equipos de una red de audio Dante, enseña de dónde
recibe cada canal y lo cambia con un clic. No es un producto de Audinate.

%install
cp -a $top/stage/. %{buildroot}/
install -Dm644 $top/LICENSE %{buildroot}/usr/share/licenses/patchred/LICENSE

%files
%license /usr/share/licenses/patchred/LICENSE
%doc /usr/share/doc/patchred
/usr/bin/patchred
/usr/share/applications/patchred.desktop
/usr/share/icons/hicolor/scalable/apps/patchred.svg
/usr/share/metainfo/io.github.jaso69.patchred.metainfo.xml
EOF
rpmbuild -bb --quiet --define "_topdir $top" "$top/patchred.spec"
for f in "$top"/RPMS/*/*.rpm; do
    cp "$f" dist/
    echo "dist/$(basename "$f"): $(du -h "$f" | cut -f1)"
done
