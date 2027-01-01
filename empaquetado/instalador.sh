#!/usr/bin/env bash
# Instalador de PatchRed @VERSION@ para Fedora y Ubuntu/Kubuntu. Lleva dentro los dos paquetes.
#
#   bash patchred-@VERSION@-instalador.run                  # instala o actualiza
#   bash patchred-@VERSION@-instalador.run --desinstalar     # o --uninstall
set -euo pipefail

version=@VERSION@
suma=@SUMA@

# di ESPAÑOL INGLÉS: en español si el sistema está en español; si no, en inglés.
idioma=${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}
di() { case $idioma in es*|ca*|gl*|eu*) echo "$1" ;; *) echo "$2" ;; esac; }
falla() { echo "PatchRed: $(di "$@")" >&2; exit 1; }
uso() {
    di "Instalador de PatchRed $version para Fedora 44+ y Ubuntu/Kubuntu 22.04+" "PatchRed $version installer for Fedora 44+ and Ubuntu/Kubuntu 22.04+"
    echo
    di "  bash $(basename "$0")                  instala o actualiza" "  bash $(basename "$0")                install or update"
    di "  bash $(basename "$0") --desinstalar    lo quita (los presets guardados se quedan)" "  bash $(basename "$0") --uninstall    remove it (saved presets are kept)"
}
raiz() {
    if [ "$(id -u)" = 0 ]; then "$@"
    elif command -v sudo >/dev/null; then sudo "$@"
    else falla "hace falta sudo, o ejecutarlo como root" "sudo is needed, or run it as root"; fi
}

accion=instalar
case "${1:-}" in
    '') ;;
    --desinstalar|--uninstall) accion=desinstalar ;;
    -h|--help|--ayuda) uso; exit 0 ;;
    *) uso >&2; exit 2 ;;
esac

[ "$(uname -m)" = x86_64 ] || falla "solo hay paquetes para x86_64, y este equipo es $(uname -m)" "there are only packages for x86_64, and this computer is $(uname -m)"
[ -r /etc/os-release ] || falla "no se sabe qué distribución es esta" "cannot tell which distribution this is"
distro=$(. /etc/os-release && echo "${ID:-} ${ID_LIKE:-}")
nombre=$(. /etc/os-release && echo "${PRETTY_NAME:-$ID}")
numero=$(. /etc/os-release && echo "${VERSION_ID:-0}")

case " $distro " in
    *" ubuntu "*)
        familia=ubuntu
        # Por glibc y no por versión: las derivadas (Mint, Neon...) llevan otra numeración.
        glibc=$(getconf GNU_LIBC_VERSION | cut -d' ' -f2)
        [ "$(printf '%s\n' 2.35 "$glibc" | sort -V | head -1)" = 2.35 ] ||
            falla "hace falta Ubuntu/Kubuntu 22.04 o posterior, y esto es $nombre" "Ubuntu/Kubuntu 22.04 or later is needed, and this is $nombre" ;;
    *" fedora "*)
        familia=fedora
        [ ! -e /run/ostree-booted ] || falla "las Fedora atómicas (Silverblue, Kinoite) no están contempladas" "atomic Fedoras (Silverblue, Kinoite) are not supported"
        [ "${numero%%.*}" -ge 44 ] 2>/dev/null || falla "hace falta Fedora 44 o posterior, y esto es $nombre" "Fedora 44 or later is needed, and this is $nombre" ;;
    *) falla "solo vale para Fedora y Ubuntu/Kubuntu, y esto es $nombre" "it only works on Fedora and Ubuntu/Kubuntu, and this is $nombre" ;;
esac

if [ $accion = desinstalar ]; then
    if [ $familia = ubuntu ]; then
        dpkg-query -W -f '${Status}' patchred 2>/dev/null | grep -q 'ok installed' || falla "no está instalado" "it is not installed"
        raiz apt-get remove -y patchred
    else
        rpm -q patchred >/dev/null || falla "no está instalado" "it is not installed"
        raiz dnf remove -y patchred
    fi
    di "PatchRed desinstalado." "PatchRed removed."
    exit 0
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
chmod 755 "$tmp" # apt lee el paquete con otro usuario
inicio=$(($(grep -anm1 '^__PAQUETES__$' "$0" | cut -d: -f1) + 1))
tail -n "+$inicio" "$0" > "$tmp/paquetes.tar"
echo "$suma  $tmp/paquetes.tar" | sha256sum --check --status || falla "el fichero está incompleto o dañado; hay que volver a copiarlo" "the file is incomplete or damaged; copy it again"
tar -xf "$tmp/paquetes.tar" -C "$tmp" --no-same-owner
chmod 644 "$tmp"/patchred.*

di "Instalando PatchRed $version en $nombre..." "Installing PatchRed $version on $nombre..."
if [ $familia = ubuntu ]; then
    raiz apt-get update || di "Sin lista de paquetes al día; se sigue con la que hay." "No up-to-date package list; carrying on with the existing one." >&2
    raiz env DEBIAN_FRONTEND=noninteractive apt-get install -y --reinstall "$tmp/patchred.deb"
else
    orden=install
    # Con la misma versión ya puesta, «install» no haría nada.
    [ "$(rpm -q patchred 2>/dev/null)" != "$(rpm -qp "$tmp/patchred.rpm" 2>/dev/null)" ] || orden=reinstall
    raiz dnf $orden -y "$tmp/patchred.rpm"
fi
echo
di "Listo. Está en el menú de aplicaciones, o con la orden: patchred" "Done. It is in the applications menu, or run: patchred"
exit 0
__PAQUETES__
