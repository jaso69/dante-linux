#!/usr/bin/env bash
# dist/patchred-VERSIÓN-instalador.run: un solo fichero para Fedora y Ubuntu/Kubuntu, con el .deb y
# el .rpm dentro. Compila los dos antes.
#
#   scripts/instalador.sh
#   bash dist/patchred-VERSIÓN-instalador.run
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(scripts/version.sh)
deb=patchred_${version}_amd64.deb
rpm=patchred-$version-1.fc44.x86_64.rpm
run=patchred-$version-instalador.run
# A la vez, con la mitad de los núcleos cada uno.
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-$((($(nproc) + 1) / 2))}
scripts/deb.sh & uno=$!
scripts/rpm.sh & otro=$!
mal=0
wait $uno || mal=1
wait $otro || mal=1
[ $mal = 0 ] || { echo "No se ha podido hacer algún paquete" >&2; exit 1; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp "dist/$deb" "$tmp/patchred.deb"
cp "dist/$rpm" "$tmp/patchred.rpm"
tar -cf "$tmp/paquetes.tar" -C "$tmp" --owner=0 --group=0 patchred.deb patchred.rpm
suma=$(sha256sum "$tmp/paquetes.tar" | cut -d' ' -f1)
sed "s/@VERSION@/$version/g; s/@SUMA@/$suma/" empaquetado/instalador.sh | cat - "$tmp/paquetes.tar" > "dist/$run"
chmod +x "dist/$run"
(cd dist && sha256sum "$deb" "$rpm" "$run" > SHA256SUMS)
echo "dist/$run: $(du -h "dist/$run" | cut -f1)"
