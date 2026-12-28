#!/usr/bin/env bash
# Repite un guion dentro de un contenedor de otra distribución. Lo usan deb.sh y rpm.sh.
#
#   scripts/contenedor.sh ubuntu|fedora VERSIÓN GUION
set -euo pipefail
cd "$(dirname "$0")/.."
distro=$1 version=$2 guion=$3
motor=$(command -v podman || command -v docker) || { echo "Hace falta docker o podman" >&2; exit 1; }
imagen=patchred-$distro$version
"$motor" build -q --network host -t "$imagen" --build-arg "VERSION=$version" - < "empaquetado/$distro.Dockerfile" >/dev/null
# Con el usuario de fuera, para que lo que se crea sea suyo.
quien=(--user "$(id -u):$(id -g)")
[[ $motor == *podman ]] && quien=(--userns keep-id)
salida=target/$distro$version
mkdir -p "$salida"
exec "$motor" run --rm --network host "${quien[@]}" --security-opt label=disable -v "$PWD:/src" -w /src \
    -e HOME=/tmp -e "CARGO_HOME=/src/$salida/cargo" -e "CARGO_TARGET_DIR=/src/$salida" -e CARGO_BUILD_JOBS \
    "$imagen" "$guion" --dentro
