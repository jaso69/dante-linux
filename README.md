# PatchRed

Matriz de conexiones para redes de audio Dante, en Linux: encuentra los equipos, enseña de
dónde recibe cada canal y lo cambia con un clic.

No es un producto de Audinate ni tiene su visto bueno; Dante es una marca suya. El protocolo de
control no es público: se usa [netaudio-core](https://github.com/chris-ritsen/network-audio-controller),
que lo ha averiguado por ingeniería inversa.

> La primera vez, úsalo fuera de un acto y con Dante Controller a mano. Si algo falla con tus equipos,
> cuéntalo en [Issues](https://github.com/jaso69/dante-linux/issues) con el modelo.

## English

PatchRed is a routing matrix for Dante audio networks on Linux: it finds the devices, shows where each channel receives
from and changes it in one click. It opens in view-only mode, saves presets and also works from the terminal. Free and
open source, GPL-3.0.

- **Download:** `.deb` for Ubuntu and `.rpm` for Fedora, in [Releases](https://github.com/jaso69/dante-linux/releases/latest).
- **More information and screenshots:** [studioav-os.com/en/patchred](https://studioav-os.com/en/patchred/)
- **Language:** English and Spanish. It follows the system language, and a button in the window changes it. The rest of
  this README is in Spanish.
- **Terminal:** `patchred list`, `patchred connect Stagebox-1 Vox-1 FOH 1` and `patchred disconnect FOH 1`.
- **Before you start:** Dante's control protocol is not public. The first time, try it outside an event and with Dante
  Controller at hand. PatchRed is not an Audinate product and is not endorsed by Audinate; Dante is its trademark.

Part of [StudioAV-OS](https://studioav-os.com/en/), a Linux distribution for auditoriums and control rooms. Issues in English are welcome.

## Instalar

Un solo fichero para Fedora 44 y Ubuntu/Kubuntu 22.04, o posteriores (x86_64). Reconoce la distribución y
pone el paquete que toca, con lo que necesite de sus repositorios:

```sh
bash patchred-0.2.0-instalador.run                  # instala o actualiza
bash patchred-0.2.0-instalador.run --desinstalar
```

Se hace con `scripts/instalador.sh`, en cualquier Linux con docker o podman, y queda en `dist/` junto a los
paquetes sueltos, que también valen con `apt install ./…deb` y `dnf install ./…rpm`. Para compilar sin
contenedores hace falta Rust 1.95.

## Usar

```sh
patchred                        # la ventana
patchred --interfaz enp3s0      # solo por esa tarjeta de red
```

- Se abre en **SOLO VER**. Un clic en ese botón permite los cambios, y otro los impide.
- **Matriz:** emisores en columnas, receptores en filas. Un clic en el nombre de un equipo lo abre o lo
  cierra; en un cruce de canales, conecta o desconecta; en el de dos equipos, canal a canal.
- Verde, conectado; amarillo, en ello; rojo con «!», fallo. El motivo sale abajo al pasar por encima.
- **Equipos:** datos de cada uno y nombres de los canales.
- **Presets:** guardan todas las conexiones. Antes de cargar uno se ve qué cambiaría.
- **English** o **Español**, arriba: cambia el idioma. Sin elegirlo, es el del sistema.

Desde el terminal, sin el seguro de «SOLO VER»:

```sh
patchred lista
patchred conectar Stagebox-1 Voz-1 Mesa-FOH 1
patchred desconectar Mesa-FOH 1
```

## Lo que no hace

Audio (ni lo recibe ni lo envía), frecuencia de muestreo, latencia, reloj, flujos multicast, nombres de
los equipos, bloqueo con PIN ni redes con Dante Domain Manager.

## Desarrollar sin equipos

```sh
cargo run --bin patchred-sim            # cinco equipos de mentira, solo en este ordenador
cargo run --bin patchred -- --simulado
cargo test
```

| Carpeta | Qué es |
|---|---|
| `crates/red` | Descubrimiento, conversación con los equipos y presets |
| `crates/ui` | La ventana y las órdenes de terminal |
| `crates/sim` | Los equipos simulados |
