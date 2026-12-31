# Veeet

Visualizador de audio reactivo para Windows, y en beta para Mac y Linux, escrito en Rust. Captura con WASAPI
el audio de la app que esté sonando (Spotify, el navegador…) y dibuja treinta y
ocho presets sobre wgpu, con el bloom real de
UnrealBloomPass: **Cuerda**, **Anillo**, **Membrana**,
recreaciones originales estilo Windows Media Player y muchas más.

**Versión 0.9.2** · Descarga: [veeet.staytruemx.com](https://veeet.staytruemx.com)

![Veeet · Cuerda](docs/screenshot.png)

![Veeet · Anillo](docs/ring.png)

![Veeet · Alquimia](docs/alchemy.png)

![Veeet · Ambiente](docs/ambience.png)

![Veeet · Niagara](docs/niagara.png)

![Veeet · Windmill](docs/windmill.png)

![Veeet · Scope](docs/scope.png)

![Riel derecho con el cajón de ajustes](docs/dock.png)

## Mac y Linux (beta)

Los instaladores están en [Releases](https://github.com/stkabir/veeet/releases), en las
versiones marcadas como beta:

| Sistema | Archivo |
|---|---|
| macOS 14.6 o posterior, Intel y Apple Silicon | `Veeet-mac.dmg` |
| Ubuntu 24.04, Debian 13 o posterior, de 64 bits | `Veeet-linux.deb` o `Veeet-linux.AppImage` |

**Mac.** Arrastra Veeet a Aplicaciones. Todavía no tiene la firma de Apple, así que la
primera vez macOS lo bloquea: ábrelo, cierra el aviso y ve a Ajustes del Sistema →
Privacidad y seguridad → Abrir de todos modos. Luego pide permiso para grabar el audio
del sistema. Sin él la escena no reacciona; se cambia en Privacidad y seguridad →
Grabación de pantalla y audio del sistema. Tras instalar una versión nueva puede volver
a pedirlo.

**Linux.** Instala el .deb con `sudo apt install ./Veeet-linux.deb`. El AppImage no se
instala: dale permiso de ejecución y ábrelo. El audio llega por PulseAudio o PipeWire.

Diferencias con Windows:

- Escucha todo lo que suena. No se puede elegir una app ni seguir a la que suena.
- En Mac, si la salida de audio también tiene micrófono (algunas interfaces USB), no se
  puede escuchar: hay que elegir otra salida.
- En Linux con Wayland no funcionan los atajos globales, y «Siempre visible» depende del
  escritorio.
- No se actualiza solo. En Ajustes › Ventana, «Ver versiones» abre la página de descargas.

## Qué hace

- Abre como una **ventana normal de Windows**, con barra de título, botones estándar
  y tamaño redimensionable. Recuerda posición y tamaño.
- Captura el audio **por aplicación** con *process loopback* de WASAPI. En modo
  **Automático** (el predeterminado) sigue a la app que esté sonando: si pausas
  Spotify y sigues con YouTube en el navegador, cambia sola en ~1,5 s. También se
  puede fijar una app concreta o escuchar todo el sistema (ver
  [Fuente de audio](#fuente-de-audio)).
- Analiza el audio en tiempo real con FFT de 2048 muestras.
- 48 presets visuales:
  - **Cuerda**: la onda de Vizz (Wavy Form Variant #3), con 2 líneas de 1 px superpuestas, color HSL,
    Grid Tile y bloom exacto.
  - **Anillo**: anillos de onda concéntricos, uno por rango de frecuencia, con estela
    líquida.
  - **Membrana**: una malla de puntos que reacciona junta: los graves hinchan el
    centro, los agudos la hacen vibrar y en cada golpe una onda de choque la recorre.
  - **Corona**: rayos desde el centro que laten con el espectro; en cada golpe un
    fogonazo empuja la estela hacia afuera. El color recorre la rueda HSL. Dos
    formas: **sol** (rayos triangulares con núcleo) y **espigas** (líneas finas
    que giran con los graves, Bass Spin).
  - **Burbuja**: hilos de luz que corren por una burbuja; el golpe la
    salpica y manda una ola por la superficie.
  - **Pulso**: un corazón de partículas que cada golpe avienta desde el
    centro y la esfera jala de vuelta; cada zona lanza un chorro con su banda.
  - **Gravedad**: cada golpe abre un pozo que arranca partículas de la esfera,
    las hace orbitar y las deja caer. Un solo color, que salta con el golpe.
    Texturas: partículas o membrana líquida.
  - **Círculos**, **Líneas** y **Plenóptico** (barras): recreación del Plenoptic
    de WMP, un preset por modo. El de barras va en el grupo Barras del menú.
  - **Espiral**, **Flor** y **Fuente**: escenas propias con el mismo
    humo. La onda se enrolla y el humo entra al centro, abre pétalos con los
    graves o sale en chorros que caen a los lados.
  - **Atractor**: un sistema caótico dibujándose en vivo (Lorenz, Rössler,
    Aizawa o Thomas) con estela y trayectorias que se trenzan.
  - Recreaciones estilo Windows Media Player: **Alquimia** (Alchemy), **Ambiente**
    (Ambience), **Scope**, **Niagara**, **Windmill** (Ambience · Niagara y Windmill)
    y **X Marca** (inspirada en X Marks the Spot).
  - **Túnel**, **Terreno**, **Fuegos artificiales**, **Galaxia**, **Cimática**,
    **Metaballs**, **Aurora**, **Fractal**, **Tinta**, **Seda**, **Formas** y
    **Parvada**.
  - **Espectro**: barras, puntos, línea o relleno, en recta, al centro o en
    círculo, con picos que caen.
  - **Ecualizador LED**: columnas de segmentos verde, ámbar y rojo con el pico
    retenido, como un estéreo de los 80.
  - **Fuego**: una llama por banda; la estela sube y el golpe suelta chispas.
  - **Panal**: columnas hexagonales en 3D, graves al centro y agudos en la orilla;
    cada golpe manda una ola hacia afuera.
  - **Espirógrafo**: una curva de engranes o de péndulos que se dibuja en vivo; el
    golpe la transforma en otra.
  - **Rayos**: relámpagos ramificados en cada golpe; los agudos sacan chispas.
  - **Tuberías**: el laberinto de tubos en 3D de los protectores de pantalla de
    Windows, hecho desde cero.
  - **Stay True**: el logo apilado de Stay True. El golpe abre la cuña y separa las
    tablas; entero, en barras, con contornos que crecen adentro como una gota en el
    agua, con anillos de sonido que salen de su orilla o en partículas.
  - **Imagen**: tu foto o logo hecho de puntos de luz (ver
    [Escena Imagen](#escena-imagen)).
  - **Gelatina**, **Coraza**, **Red** y **Metamorfosis**: mallas de alambre,
    sólidas o en facetas (ver [Mallas](#mallas)).
- **UnrealBloomPass real**: 5 mips, kernels personalizados de Vizz, high-pass,
  composición y mezcla aditiva.
- Panel de ajustes rediseñado con tarjetas de preset, tipografía propia y pie fijo.

## Requisitos

- Windows 10/11 de 64 bits, o los sistemas de [Mac y Linux](#mac-y-linux-beta).
- Rust 1.95 o superior (solo para compilar).
- Algo sonando: Spotify, un navegador, un reproductor… cualquier app que use el
  modo compartido de Windows.

## Compilar y ejecutar

En Linux hacen falta antes `pkg-config` y `libasound2-dev`. En Mac basta con las
herramientas de Xcode.

```powershell
cargo build --release
.\target\release\veeet.exe
```

Para probar sin Spotify:

```powershell
cargo run -- --fake
```

Para arrancar directamente en otro preset (`ring`, `alchemy` o `ambience`):

```powershell
$env:VEEET_PRESET = "ring"
.\target\release\veeet.exe
```

El binario de release no abre consola. Para ver el HUD de diagnóstico y los logs usa
el binario de desarrollo con `cargo run -- --debug`.

### Instaladores de Mac y Linux

El workflow **Beta Mac y Linux** los compila y los prueba al subir la rama `mac-linux` o
a mano desde la pestaña Actions, y los deja como archivos de la ejecución. Una etiqueta
`beta-X.Y.Z`, con la versión de `Cargo.toml`, crea además un prerelease. El actualizador
de Windows no lo ve.

### Como biblioteca

Veeet es el editor de las escenas; otra app (Rust'n'Roll) las pinta con el núcleo
del crate. Sin el feature `editor` quedan solo el análisis, el render y los presets,
sin nada propio de un sistema (captura de audio, atajos, actualizaciones):

```toml
veeet = { path = "../veeet", default-features = false }
```

`veeet::viz` reúne lo necesario: `Analyzer`, `WaveRenderer` y
`preset::list(&preset::presets_dir())`, que lee las escenas sin escribir nada.

## Controles

| Atajo | Acción |
|---|---|
| `Ctrl+Alt+P` | Abrir/cerrar el menú (riel derecho) |
| `F11` | Entrar/salir de pantalla completa |
| Clic derecho en la escena | Menú rápido (también en el botón `⋯` de la barra de título) |
| `Esc` | Cierra el menú desplegado, luego el panel y, en pantalla completa, sale de ella |
| `Ctrl+Alt+Shift+M` | Alternar ventana ↔ pantalla completa |
| `Ctrl+Alt+D` | Mostrar/ocultar el HUD de diagnóstico |
| `Ctrl+Alt+V` | Mostrar/ocultar la ventana |
| `Ctrl+Alt+Q` | Guardar la configuración y salir |
| `←` / `→` | Escena anterior / siguiente (con la ventana enfocada) |
| `R` | Escena al azar |
| Mantener `C` | Ver la escena con sus valores de fábrica (comparar) |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Deshacer / rehacer |
| `Ctrl+S` | Guardar ya (todo se guarda solo al dejar de mover un ajuste) |

Doble clic en el riel de un slider lo devuelve a su valor de fábrica. «Sorpréndeme»
(pestaña de la escena) varía sus ajustes al azar; `Ctrl+Z` lo deshace. Las escenas
propias guardan una miniatura (`user/<id>.png`) que viaja al exportarlas.

El **menú rápido** cambia de escena, modo aleatorio, fuente de audio y «Siempre visible»
sin abrir el panel; cada grupo dice a la derecha lo que tiene elegido. «Todos los
ajustes…» abre el panel, igual que la **píldora de ajustes** del borde derecho. El
panel separa lo que guarda cada **Escena** de lo que es de la **App**, y en «Mis
presets» y «Galería» cada preset tiene su menú `⋯` (también con clic derecho) para
usarlo, duplicarlo, exportarlo o borrarlo. El centro de la pantalla queda siempre
libre. En pantalla completa el cursor y la interfaz se ocultan después de 2.5 s de
inactividad; aparecen al mover el mouse.

## Ventana y modos

- **Ventana (predeterminado)**: ventana normal, decorada, redimensionable y sin
  “siempre encima” por defecto.
- **Pantalla completa**: F11. `Esc` sale y devuelve la ventana a
  su geometría anterior.

## Configuración

Se guarda en:

```
%APPDATA%\veeet\config.toml
```

En Mac, en `~/Library/Application Support/veeet`; en Linux, en `~/.config/veeet` (o en
`XDG_CONFIG_HOME`).

Si no existe y hay una config de cuando la app se llamaba Aurora Wave
(`%APPDATA%\aurora-wave\config.toml`), se lee esa y se guarda en la ruta nueva.

Se crea al salir, al pulsar **Guardar** o al cerrar el dock. Solo guarda lo
global (ventana, fuente de audio y atajos) y el preset activo. Los ajustes visuales
van en cada preset (ver [Presets](#presets)):

```toml
mode = "windowed"        # windowed | fullscreen
active_preset = "builtin-wavy_form3"

[window]
always_on_top = false
windowed_width = 1100.0
windowed_height = 650.0
windowed_x = 0.0
windowed_y = 0.0
ui_auto_hide = true

[audio]
process = "Spotify.exe"    # app fija en modo "app"; preferida en modo "auto"
mode = "auto"              # auto | app | device  ("process" de configs viejas = auto)

[hotkeys]
toggle_visible = "ctrl+alt+v"
cycle_mode = "ctrl+alt+shift+m"
toggle_debug = "ctrl+alt+d"
toggle_menu = "ctrl+alt+p"
quit = "ctrl+alt+q"
```

Los atajos usan el formato de `global-hotkey` (por ejemplo, `ctrl+alt+shift+m`). Si
un atajo ya está ocupado por otra aplicación, se omite y aparece un aviso en el log;
puedes cambiarlo en el archivo.

## Presets

Cada preset guarda **todos** sus ajustes: luz, color, mosaico, estela, grosor y
también la reacción al audio (suavizado del espectro, sensibilidad a
golpes). No hay ajustes visuales globales, así que tocar un preset nunca cambia
otro.

Hay tres clases de presets, cada una en su carpeta de `%APPDATA%\veeet\presets`:

| Carpeta    | Qué guarda                                                                 |
|------------|----------------------------------------------------------------------------|
| `builtin\` | Los 48 de fábrica, solo si los cambiaste. **Restablecer** vuelve a fábrica. |
| `user\`    | Los tuyos: se crean desde **Mis presets** eligiendo un motor, o duplicando. |
| `market\`  | Los importados (el marketplace local). Son de solo lectura: duplícalos para editarlos. |

Los cambios se guardan solos un segundo después de soltar el control.

Las escenas van en once grupos: Ondas, Barras, Clásicos, Líquidos, Esferas,
Plenóptico, Atractores, Partículas, Mallas, Cielo y Viajes. El grupo sale del motor (`SceneGroup` en
`src/visual.rs`) y no se guarda en el archivo. Rust'n'Roll usa los mismos, así que una
escena exportada cae ahí en su grupo.

### Compartir presets

1. En **Mis presets**, pulsa **Exportar…**: se guarda un archivo `nombre.veeet.toml`.
2. Pásalo como quieras (chat, nube, USB).
3. Quien lo recibe lo instala desde **Marketplace → Importar…**, arrastrando el archivo
   a la ventana, o copiándolo en `presets\market\` y pulsando **Recargar**.

Si el archivo trae el mismo `id` que uno instalado y un `version` mayor, lo
reemplaza; con la misma versión o una menor, no hace nada. Los archivos de más de
64 KB o que no son TOML válido se rechazan, y cada valor se limita a su rango, así
un preset nunca rompe el render.

Formato. El archivo solo guarda los ajustes que usa su motor; los que falten
toman el valor de fábrica **de ese motor**:

```toml
id = "nebula-violeta"
name = "Nébula violeta"
author = "ana"
description = "Ambiente lento con tinte violeta"
tags = ["chill", "violeta"]
version = 1

[params]
preset = "ambience"        # motor: wavy_form3 | wave_ring | alchemy | ambience | scope
                           # | niagara | windmill | xmarks | particles | corona
ambience_speed = 0.4
ambience_scale = 2.0
ambience_brightness = 1.3
ambience_glow = 1.1
exposure = 1.1

# Reacción al audio
spectrum_smoothing = 0.8
beat_sensitivity = 0.5
smoothing = 0.95

# Colores del motor: "original" o un degradado propio de 3 colores
color_mode = "custom"
color_a = [40, 20, 120]
color_b = [200, 60, 200]
color_c = [255, 200, 120]
color_cycle = 0.5          # velocidad con la que recorre la paleta

# Encuadre
scene_scale = 1.0          # 2 = el doble, 0.5 = la mitad
offset_x = 0.0             # -0.5..0.5
offset_y = 0.0

# Luz
bloom_threshold = 0.2
bloom_radius = 0.3
contrast = 1.0
vignette = 0.3

# Color
hue_shift = 0.75           # vueltas de tono (0..1)
saturation = 1.2
tint = [170, 120, 255]
tint_amount = 0.35
background = [6, 2, 14]
mirror_x = false
mirror_y = false
time_scale = 0.8           # 0 congela, 2 al doble

# Mosaico
grid_tile = false
```

Ajustes propios de cada motor (además de los comunes de arriba):

| Motor     | Ajustes |
|-----------|---------|
| Cuerda    | `sensitivity`, `freq_influence`, `glow`, `line_width`, `line_count` y `variation_speed` (solo con variación > 0), `line_variation`, `camera_z`, `wave_width` |
| Anillo    | `sensitivity`, `freq_influence`, `fx_glow`, `line_width`, `ring_radius` (hasta 1.5), `ring_inner`, `ring_amplitude`, `ring_bands` (1–16), `ring_rotation` (negativo gira al revés), `ring_trail`, `ring_flow`, `ring_steps` |
| Alquimia  | `alchemy_trail`, `alchemy_speed`, `alchemy_complexity` (1–12), `alchemy_kaleido`, `alchemy_glow`, `alchemy_size`, `alchemy_particles`, `alchemy_star`, `alchemy_mode_time`, `alchemy_motion` |
| Ambiente  | `ambience_speed`, `ambience_scale`, `ambience_glow`, `ambience_brightness`, `ambience_morph` (cuánto cambia de forma en cada golpe), `ambience_density`, `ambience_warp`, `ambience_ink` (0–1, cuánto fluye como tinta; 0 lo quita) |
| Trazo     | `sensitivity`, `freq_influence`, `fx_glow`, `fx_trail`, `line_width`, `scope_height`, `scope_expand`, `scope_blur` |
| Niagara   | `sensitivity`, `freq_influence`, `fx_glow`, `fx_trail`, `niagara_speed`, `niagara_emit`, `niagara_squeeze`, `niagara_steps`, `niagara_line`, `niagara_continuous` |
| Molino    | `sensitivity`, `freq_influence`, `fx_glow`, `fx_trail`, `windmill_speed` (negativo gira al revés), `windmill_width` (0 pega las aspas), `windmill_join` (1 = las dos ondas van juntas, sin franja negra), `windmill_edge_lines`, `windmill_edge_gap`, `windmill_blur`, `windmill_amplitude`, `windmill_ink` (0–1, cuánto fluye la nube como tinta; 0 lo quita) |
| X Marca   | `sensitivity`, `freq_influence`, `fx_glow`, `fx_trail`, `line_width`, `xmarks_spin` (escala el giro del original; negativo al revés), `xmarks_amplitude` (fracción del alto; el original usa ¼), `xmarks_zoom` (empuje del líquido por cuadro), `xmarks_sparkles` (densidad de cruces en cada golpe) |
| Membrana  | `sensitivity`, `fx_glow`, `fx_trail`, `particles_grid` (24–128 puntos en el lado corto), `particles_tilt` (0 de frente, 1 casi acostada), `particles_tension` (qué tan rápido se calma), `particles_shock` (fuerza del golpe; 0 lo apaga), `particles_size` (tamaño del punto), `particles_links` (líneas entre vecinos; en 0 caben más puntos) |
| Corona    | `sensitivity`, `fx_glow`, `fx_trail`, `corona_shape` (0 sol, 1 espigas), `line_width` (solo en espigas), `corona_rays` (8–128), `corona_speed` (giro; negativo al revés), `corona_amplitude` (estiramiento), `corona_flare` (fogonazo en el golpe) |
| Burbuja / Pulso | `sensitivity`, `fx_glow`, `fx_trail`, `sphere_rings` (6–20 zonas), `sphere_density` (0.3–2.5 densidad de puntos), `sphere_speed` (giro), `sphere_bulge` (0–2, montañas con los graves), `sphere_tip` (0.1–1.2 ancho de la punta; solo en Pulso), `sphere_shuffle` (botón «barajar zonas» del panel: rearma zonas y bandas), `particles_size` (tamaño de la partícula) |
| Gravedad  | `sensitivity`, `fx_glow`, `fx_trail`, `pull_radius` (0.15–0.6 radio de la esfera), `sphere_density` (0.3–2.5 densidad de puntos), `sphere_speed` (giro), `sphere_bulge` (0–2 «altura del pico»), `sphere_tip` (0.1 aguja – 1.2 montaña, agudeza del pico), `pull_peaks` (1–6 picos vivos a la vez), `pull_slide` (0–1.5 fuerza del jalón tangencial), `pull_texture` (0 partículas, 1 líquida), `particles_size` (tamaño de la partícula) |
| Círculos / Líneas / Plenóptico (barras) | `sensitivity`, `freq_influence`, `fx_glow`, `fx_trail`, `line_width` (no en barras); la velocidad del ciclo de color es `color_cycle` |
| Espiral   | `sensitivity`, `freq_influence`, `fx_glow`, `fx_trail`, `line_width`, `plen_turns` (1–8 vueltas), `plen_spin` (negativo al revés) |
| Flor      | `sensitivity`, `freq_influence`, `fx_glow`, `fx_trail`, `line_width`, `plen_petals` (2–16), `plen_spin` (negativo al revés) |
| Fuente    | `sensitivity`, `freq_influence`, `fx_glow`, `fx_trail`, `line_width`, `plen_jets` (1–8 por lado), `plen_height` (0.3–1.5) |
| Lorenz, Rössler, Aizawa, Thomas | `fx_glow`, `fx_trail`, `line_width`, `attractor_trails` (1–3 colas), `attractor_speed` (pasos por frame), `attractor_scale` (tamaño) y su caos propio: `lorenz_rho` (20–60), `rossler_c` (3–8), `aizawa_d` (2.5–4.5), `thomas_b` (0.08–0.30) |
| Túnel     | `sensitivity`, `fx_glow`, `fx_trail`, `line_width`, `tunnel_speed`, `tunnel_sides` (3–96), `tunnel_curve` (0 recto) |
| Terreno   | `sensitivity`, `fx_glow`, `line_width`, `terrain_speed`, `terrain_height`, `terrain_sun` |
| Fuegos artificiales | `fx_glow`, `fx_trail`, `particles_size`, `fireworks_sparks` (40–600), `fireworks_size`, `fireworks_gravity` (0 flotan) |
| Galaxia   | `sensitivity`, `fx_glow`, `fx_trail`, `particles_size`, `galaxy_stars` (1000–16000), `galaxy_arms` (1–6), `galaxy_twist`, `galaxy_speed` (negativo al revés), `galaxy_tilt` (0.05 de canto, 1 de frente) |
| Cimática  | `sensitivity`, `fx_glow`, `fx_trail`, `particles_size`, `cymatics_mode` (0 figuras fijas según la nota, 1 una al azar en cada golpe, 2 cambio continuo), `cymatics_grains` (2000–18000), `cymatics_detail`, `cymatics_shake` |
| Metaballs | `sensitivity`, `fx_glow`, `metaballs_count` (2–12), `metaballs_size`, `metaballs_speed` |
| Aurora    | `sensitivity`, `fx_glow`, `aurora_speed`, `aurora_height`, `aurora_curtains` (1–5) |
| Fractal   | `sensitivity`, `fx_glow`, `fractal_speed`, `fractal_zoom`, `fractal_detail` (24–200 iteraciones) |
| Tinta     | `sensitivity`, `fx_glow`, `fx_trail`, `ink_flow`, `ink_swirl`, `ink_jets` (1–8) |
| Seda      | `sensitivity`, `fx_glow`, `fx_trail`, `particles_size`, `silk_threads` (2000–18000), `silk_speed`, `silk_curl` (más, curvas más cerradas), `silk_burst` (estallido en el golpe; 0 lo apaga) |
| Formas    | `sensitivity`, `fx_glow`, `fx_trail`, `particles_size`, `shapes_points` (2000–18000), `shapes_spin` (negativo al revés), `shapes_hold` (segundos mínimos por figura), `shapes_scatter` |
| Parvada   | `sensitivity`, `fx_glow`, `fx_trail`, `particles_size`, `flock_birds` (200–5000), `flock_speed`, `flock_cohesion`, `flock_scare` (susto en el golpe; 0 lo apaga) |
| Espectro  | `sensitivity`, `fx_glow`, `line_width` (en línea y relleno), `spectrum_shape` (0 barras, 1 puntos, 2 línea, 3 relleno), `spectrum_layout` (0 recta, 1 al centro, 2 círculo), `spectrum_bars` (8–160), `spectrum_height`, `spectrum_gap` (en barras y puntos), `spectrum_mirror`, `spectrum_peaks`, `spectrum_spin` (solo en círculo; negativo al revés) |
| Ecualizador LED | `sensitivity`, `fx_glow`, `spectrum_bars` (8–160 columnas), `leds_rows` (8–40 segmentos), `spectrum_height`, `spectrum_gap`, `spectrum_peaks` |
| Fuego     | `sensitivity`, `fx_glow`, `fx_trail`, `spectrum_bars` (8–160 llamas), `spectrum_height`, `flames_rise`, `flames_sway`, `flames_sparks` (0 las quita) |
| Panal     | `sensitivity`, `fx_glow`, `spectrum_height`, `spectrum_gap`, `honeycomb_rings` (3–9), `honeycomb_tilt` (0 de lado, 1 desde arriba), `honeycomb_spin` (negativo al revés), `honeycomb_wave` (0 la quita) |
| Espirógrafo | `sensitivity`, `fx_glow`, `fx_trail`, `line_width`, `spirograph_figure` (0 engranes, 1 péndulos), `spirograph_ratio`, `spirograph_petals` (3–24), `spirograph_offset` (0 deja un solo trazo), `spirograph_speed` (0 la deja quieta), `spirograph_change` (cambia de figura con el golpe) |
| Rayos     | `sensitivity`, `fx_glow`, `fx_trail`, `line_width`, `bolts_origin` (0 arriba, 1 centro, 2 lados), `bolts_branches` (0–16), `bolts_jag`, `bolts_life` (segundos), `bolts_sparks` |
| Tuberías  | `sensitivity`, `fx_glow`, `pipes_count` (1–8), `pipes_speed`, `pipes_size`, `pipes_joints` (0 codos, 1 esferas, 2 mixtas), `pipes_fill`, `pipes_spin` (negativo al revés) |
| Stay True | `sensitivity`, `fx_glow`, `line_width` (en contorno y ondas), `staytrue_style` (0 logo, 1 barras, 2 contorno, 3 ondas, 4 partículas), `staytrue_size`, `staytrue_flap`, `staytrue_waves` (0 las apaga), `staytrue_speed` |
| Imagen    | `sensitivity`, `fx_glow`, `fx_trail`, `particles_size`, `image` (PNG en base64), `image_points` (1000–18000), `image_size`, `image_scatter`, `image_effect` (0 onda, 1 explosión, 2 profundidad), `image_colors` (0 los de la imagen, 1 la paleta) |
| Gelatina  | `sensitivity`, `fx_glow`, `line_width`, `mesh_style` (0 alambre, 1 sólida, 2 facetas), `mesh_detail` (5–20), `sphere_rings`, `sphere_speed`, `sphere_bulge`, `sphere_shuffle` |
| Coraza    | Los de Gelatina y `sphere_tip`; el detalle topa en 16 |
| Red       | `sensitivity`, `fx_glow`, `line_width`, `mesh_style`, `mesh_detail`, `particles_tilt`, `particles_tension`, `particles_shock` (0 lo apaga) |
| Metamorfosis | `sensitivity`, `fx_glow`, `line_width`, `mesh_style`, `mesh_detail`, `shapes_spin`, `shapes_hold`, `shapes_scatter` |

Las escenas guardadas con los motores `attractor`, `sphere` y `plenoptic` cargan como la variante que tenían.
Las de `spikes` (Espigas) cargan como Corona en forma de espigas.

Los presets guardados con el motor `hurricane` (Huracán, retirado) cargan como
Ambiente.

Al actualizar desde una versión anterior, la sección `[visual]` de `config.toml`
se copia a cada uno de los presets de fábrica.

### Escena Imagen

«Elegir imagen…», en la pestaña de la escena, acepta PNG, JPG o WebP; también se
puede soltar el archivo en la ventana. Si la escena activa no es una Imagen que se
pueda editar, se crea una nueva con ella.

La imagen se reduce a 128 px por lado, conserva la transparencia, pierde los
metadatos (una foto no se lleva su ubicación) y se guarda dentro de la escena: al
exportarla viaja en el mismo `.veeet.toml` y Rust'n'Roll la abre tal cual.
Restablecer la escena no la borra.

### Modo aleatorio

El dado del menú de escenas (o la pestaña **Aleatorio**) va cambiando de preset
solo. Cuando se cumple el intervalo espera al próximo golpe (como mucho 4 s), funde
a negro, cambia y vuelve a encender. En la pestaña se eligen las escenas que entran:
todas (también las que crees después) o una lista. Es un ajuste global, en
`config.toml`:

```toml
[shuffle]
enabled = true
interval_secs = 45.0
wait_for_beat = true
fade_secs = 0.5
all = false
presets = ["builtin-alchemy", "builtin-wave_ring", "nebula-violeta"]
```

## Diseño del menú

El menú es un **riel vertical pegado al borde derecho** —la barra de escena arriba,
los ajustes rápidos debajo y el cajón de pestañas creciendo hacia abajo—, pensado
para no tapar nunca el centro de la pantalla. Su dirección de diseño original está
en [`docs/menu-design.md`](docs/menu-design.md). Usa las fuentes
**Outfit**, **Instrument Sans** y **Geist Mono**; las licencias OFL están en
`assets/fonts/`.

- **Handle**: una píldora vertical discreta en el borde derecho, a media altura,
  abre el riel.
- **Barra de escena** (arriba del riel):
  - Un **selector** con el icono y el nombre de la escena activa despliega los
    tipos de escena; cada tipo abre un submenú con sus escenas, icono y nombre.
  - **Deshacer**, la flecha del cajón y cerrar, a la derecha.
- **Ajustes rápidos**: los cuatro que más se tocan (el principal del preset, glow,
  uno secundario del preset y exposición), apilados uno por fila.
- **Cajón**: pestañas Escena (Preset · Luz · Color · Mosaico · Reacción) y
  General, en una sola columna vertical. Pie con el estado de la app y los botones
  Guardar, Restablecer, Deshacer, Ocultar y Salir (se envuelven si no caben).
  - **Restablecer** solo devuelve a sus valores por defecto los ajustes de la
    pestaña abierta.
  - **Deshacer** revierte el último cambio (un arrastre completo de slider cuenta
    como uno; se recuerdan 50). No toca la posición ni el tamaño de la ventana.
- Acento por preset: cian (Cuerda), ámbar (Anillo), verde (Alquimia), violeta
  (Ambiente), lima (Scope), turquesa (Niagara), coral
  (Windmill), oro (X Marca), rosa (Membrana), naranja (Corona),
  azul (Esfera), violeta eléctrico (Gravedad), celeste
  (Plenóptico) y esmeralda (Atractor).

## Algoritmo de Vizz #3

Estos son los valores y fórmulas exactas extraídos del preset
`config-1742751498260-29` y del renderer WebGL de vizz.fm.

### Analizador

```
fftSize = 2048
frequencyBinCount = 1024
minDecibels = -110
maxDecibels = -20
smoothingTimeConstant = 0.8
```

La onda usa 1024 puntos. Cada muestra de tiempo se cuantiza a 8 bits y se escala:

```text
t = (byte_tiempo / 128 - 1) * 0.7
n = n_anterior + (t - n_anterior) * (1 - 0.95^(dt * 120))
```

El espectro se espeja desde el centro hacia los bordes:

```text
a = |i - 512|
freq = espectro[a] / 255 * freq_influence
d = n * (1 + freq)
```

La posición vertical aplica el refuerzo de bordes:

```text
edge = 1 + (1 - 2 * |i / 1024 - 0.5|)^2
y = d * sensitivity * edge
```

### Color

```text
v = |d|
g = 1.4 * freq

hue   = 1 - min((v + g) * 1.2, 1)
sat   = min(0.85 + 0.15 * g, 1)
light = min(0.4 + 0.4 * max(v, g), 0.8)

color = HSL(hue, sat, light) * 1.3
```

No existe ningún `mix` a blanco. El resaltado casi blanco de los picos más altos es
consecuencia de la *lightness* 0.8, el multiplicador 1.3 y el bloom.

### Geometría

- Cámara perspectiva de 50°, Z = 1.564709 y grupo con `scale.x = R`, `scale.y = 2`.
  La app reproduce esa proyección en 2D.
- 2 líneas de 1 px, separadas 0.002 en Z. En 2D se dibujan superpuestas; el resultado
  visible es una sola línea.
- **Grid Tile**: 1 columna × 3 filas autoradas, `overlap = 0.34`, `opacity = 0.10`.
  Las filas efectivas se adaptan a la altura de la ventana, igual que en Vizz.

### UnrealBloomPass

El bloom es el `UnrealBloomPass` real, no una aproximación:

1. **High-pass** con umbral 0.2, `smoothWidth = 0.01` y luminancia
   `0.2126 R + 0.7152 G + 0.0722 B`.
2. **5 mips** a mitad, cuarto, octavo, dieciseisavo y treintaidosavo de resolución.
3. **Kernels personalizados de Vizz**: radios `[3, 5, 7, 9, 11]` y coeficientes
   `0.39894 * exp(-0.5*i²/R²) / R`, normalizados en el shader.
4. **Composición** con `strength`, `radius = 0.3` y factores
   `[1, 0.8, 0.6, 0.4, 0.2]`.
5. **Mezcla aditiva** sobre la escena, equivalente al blend material de Vizz.
6. **Grid Tile** se aplica después del bloom y antes del recorte final.

## Bandas del espectro

El analizador entrega 64 bandas logarítmicas de 30 Hz a 16 kHz. Alquimia y Ambiente
las agrupan en graves, medios y agudos. El movimiento sigue el modelo de la onda de
Vizz, con la autosens de [cava](https://github.com/karlstav/cava) encima:

1. **Nivel**: potencia media de cada banda en dB (−82 a −37 dB), con una
   compensación de **+4.5 dB/oct** para que los agudos no queden apagados.
2. **Suavizado de Vizz**: exponencial simétrico, `1 − smoothing^(dt·120)`. Usa el
   mismo slider *motion smoothing* que la onda.
3. **Piso dinámico**: se resta el 75 % de la media de las bandas (seguida en ~2 s).
4. **Autosens de cava**: una ganancia global que baja un 2 % por frame cuando alguna
   banda pasa de 0.95 y sube un 0.1 % por frame cuando no.

El **beat** se detecta con dos detectores en paralelo (el mismo par que el original
de WMP usa en Ambience):

1. **Detector de bombo** (estilo `beatA`): dos sub-bandas graves angostas
   (40–70 y 70–110 Hz) contra picos con decaimiento lento; dispara cuando ambas
   alcanzan su pico a la vez, y el pico exige que el próximo golpe sea más fuerte.
2. **Spectral flux** (estilo `beatB`): flujo positivo de graves (30–150 Hz) y
   medios-altos (1.5–5 kHz) con umbral adaptativo sobre ~2 s de historia usando la
   **mediana** (no se deja arrastrar por los golpes), refractario corto que solo
   deja dobles golpes si son claramente más fuertes.

Cada golpe llega con `beat_strength` (0..1), la fuerza con la que superó el umbral,
que las escenas usan para escalar sus efectos.

## Preset Anillo

Anillos de onda concéntricos, uno por rango de frecuencia, con estela líquida.

- `ring_bands` anillos (16 por defecto, de 1 a 16): graves al centro, agudos afuera.
  Cada anillo toma la energía de su rango; los graves además hacen respirar su radio.
- La deformación sale de la forma de onda (ida y vuelta, sin costura). Cada anillo
  empieza en otra zona de la onda y gira en sentido alterno.
- Color por banda: magenta en graves y cian en agudos.
- **Estela líquida**: feedback suave (zoom leve, remolino y ondulación), como tinta
  en agua. `ring_trail` (0.88) controla cuánto dura.
- Radio (`ring_radius`) y rotación (`ring_rotation`). Glow con `fx_glow`.
- `VEEET_PRESET=ring` arranca directo en este preset.

## Preset Alquimia

Recreación **original** inspirada en Alchemy de Windows Media Player. No usa código
ni recursos de Microsoft.

- **Feedback en GPU** (`render/alchemy.wgsl`): cada frame, la imagen anterior se
  transforma (zoom, rotación, remolino, ondulación o caleidoscopio). Luego se
  difumina con 5 taps, se apaga según la **estela** (`alchemy_trail`) y rota de tono.
  Encima se suman los trazos nuevos. El resultado reemplaza la escena antes del bloom.
- **Ciclo de modos**: remolino, zoom hacia afuera, caleidoscopio de 6 segmentos
  (`alchemy_kaleido`), smear ondulante y estrella. Cambia cada 10–14 s, o en un beat
  fuerte tras 6 s, con un crossfade de 1.5 s.
- **Trazos**: `alchemy_complexity` curvas tipo rosa/Lissajous moduladas por graves,
  medios y agudos, una estrella de rayos en cada beat y partículas en órbita.
- **Audio**: los graves y el beat empujan el zoom, los medios la rotación y los
  agudos el giro de tono. En silencio la imagen se apaga a negro.
- `alchemy_speed` controla la velocidad y `alchemy_glow` (0.6) el glow propio.
- `VEEET_PRESET=alchemy` arranca directo en este preset.

## Preset Ambiente

Recreación **original** inspirada en Ambience de Windows Media Player. No usa código
ni recursos de Microsoft.

- **Shader de pantalla completa** (`render/ambience.wgsl`): ruido fbm de 5 octavas con
  triple *domain warping* (técnica de Íñigo Quílez) y advección del dominio y una paleta coseno cuyo tono
  deriva con el tiempo. El hash es entero (estilo PCG), así no aparecen bloques con
  coordenadas grandes.
- **Audio**, suavizado a ~250 ms para que las nubes respiren y no tiemblen:
  - los graves aumentan la deformación;
  - los agudos agregan detalle y aceleran el cambio de tono;
  - la energía acelera el flujo y sube el brillo.
- **Gas que cambia con el beat**: una fase de forma (`morph`) avanza despacio y da
  un salto en cada golpe; entra en los tres niveles del warping, así la silueta
  se reorganiza con la música. Un umbral que baja con los graves deja huecos y
  jirones. `ambience_morph` regula cuánto cambia (0 = solo el latido).
- **Pulso en el beat**: el golpe también acerca la imagen (10 %) y sube el brillo.
- **Tinta** (`ambience_ink`): doce remolinos arrastran el gas y lo enrollan como
  tinta en agua. Mueven las coordenadas del gas y no la imagen, así sigue nítido.
- `ambience_speed` (0.6) controla el flujo, `ambience_scale` (1.4) el tamaño de las
  nubes y `ambience_glow` (0.8) el glow propio.
- `VEEET_PRESET=ambience` arranca directo en este preset.

## Preset Scope

Recreación **original** inspirada en Scope (Bars and Waves) de Windows Media Player.
Osciloscopio de la forma de onda a lo ancho de la pantalla; con el feedback de
Alquimia, las copias anteriores se abren hacia afuera y se apagan (`fx_trail`).
`VEEET_PRESET=scope`.

## Preset X Marca

Recreación fiel del original de Windows Media Player (Ambience · X Marks the Spot,
medida cuadro a cuadro sobre el port byte-exacto de
[wmp-legacy-visualizers](https://github.com/ryancircelli/wmp-legacy-visualizers)),
renderizada en HD sobre el pipeline de wgpu.

- **Líquido**: un zoom hacia adentro constante (`xmarks_zoom`, el `amt = w*0.01 px`
  por cuadro del original en la mitad de la diagonal) más una rotación de
  ±0.03 rad/cuadro. En cada golpe, 1 de cada 5 veces la rotación **voltea** de
  dirección: el líquido enrosca la estela hacia un lado y luego hacia el otro.
- **La X solo se dibuja en los golpes**: dos spinScopes cruzados a 90° (la onda a
  lo largo de dos líneas que giran), amplitud ¼ del alto (`xmarks_amplitude`).
  Gira a ±0.01 rad/cuadro **en contra** del líquido, así la estela que deja se
  enrosca por donde el líquido ya no está. La vibración de cada golpe queda
  pintada en la estela y el warp la convierte en líquido.
- **Sparkles** (`xmarks_sparkles`): en 1 de cada 5 golpes, cruces dispersas
  alrededor del centro (la misma regla del original). Y 1 de cada 20 golpes, un
  **flash blanco** a pantalla completa.
- **Paleta de Ambience**: los 26 sets de 4 colores de WMP con su crossfade
  (cada `rand()%500+100` cuadros se funde a otro set en 200–1000 cuadros); el
  trazo es casi blanco, el borde va en el color oscuro del set.
- `VEEET_PRESET=xmarks`.

## Preset Membrana

Una **malla elástica** de puntos que flota frente a la cámara. Es una membrana
que cumple la ecuación de onda: lo que la empuja viaja, se cruza y se apaga.

- Cada **golpe** la empuja en un punto distinto y las olas salen de ahí
  (`particles_shock`); su fuerza escala con la intensidad del golpe
  (`beat_strength`). Las orillas se tragan las olas: no rebotan.
- Los **graves** levantan el centro y las **notas** la hacen vibrar con seis dedos
  que pasean por ella, uno por grupo de bandas.
- El color sigue al relieve: valles azules, crestas rosas y ámbar. La luz viene de
  arriba a la izquierda, así se lee la profundidad.
- `particles_tilt` la inclina, `particles_tension` decide cuánto duran las olas y
  `particles_grid` cuántos puntos tiene. Con `particles_links` en 0 quedan solo los
  puntos y caben hasta ~19 mil; con enlaces, ~6 mil.
- `VEEET_PRESET=particles`.

## Preset Esfera

Burbuja y Pulso (grupo Esferas) son partículas libres (`render/wave/stage/orbs.rs`): cada una
tiene posición y velocidad, y las fuerzas arman la esfera. `sphere_density` dice
cuántas son (hasta 18 750) y `sphere_speed` cuánto gira.

- La superficie se reparte en `sphere_rings` zonas (6–20), cada una con una banda
  del espectro; «barajar zonas» las rearma. `sphere_bulge` es cuánto se levantan.
- **Burbuja**: las partículas siguen corrientes sobre la superficie y se juntan en
  hebras, como en Seda. El golpe revienta un punto: salpica y manda una ola.
- **Pulso**: el golpe avienta las partículas desde el centro y luego la esfera las
  jala. Cada zona lanza un chorro con su banda; `sphere_tip` es el ancho de la
  punta. Los golpes seguidos no se suman, así no se sale de la pantalla.
- `VEEET_PRESET=sphere_bubble` o `sphere_pulse`.

## Mallas

Cuatro escenas de superficie (`render/wave/stage/mesh.rs`), hermanas de Burbuja,
Pulso, Membrana y Formas. `mesh_style` elige el acabado: alambre (se ve a
través), sólida (lo de enfrente tapa lo de atrás) o facetas con luz.

- **Gelatina** (`mesh_bubble`): una esfera de triángulos. Cada zona se hincha con
  su banda; el golpe jala un punto y la ola recorre la malla.
- **Coraza** (`mesh_pulse`): paneles sueltos alrededor de un corazón. El golpe los
  avienta girando y vuelven a su lugar.
- **Red** (`mesh_sheet`): una red tensa que se estira en 3D. El golpe estalla y
  abre las líneas; seis pesos, uno por grupo de notas, las jalan.
- **Metamorfosis** (`mesh_shapes`): una sola malla que en el golpe se vuelve esfera,
  dona, cubo, nudo, diamante, disco, cinta o estrella.

## Preset Gravedad

- Cada golpe abre un **pozo** cerca de la orilla de la esfera. Las partículas de
  ese lado se desprenden, lo orbitan y al apagarse (~1 s) caen de regreso.
- `pull_peaks` (1–6) es cuántos pozos viven a la vez, `sphere_bulge` qué tan lejos
  nacen, `pull_slide` su fuerza y `sphere_tip` cuánta superficie se desprende.
  `pull_radius` (0.15–0.6) es el tamaño de la esfera.
- Toda la esfera es de un solo color, que salta un ángulo áureo en cada golpe.
- **Textura (`pull_texture`)**: `partículas` es lo de arriba; **líquida** conserva
  la malla con resortes y rellena cada celda como una membrana
  mojada y reflectante — ya no luz pareja de plástico, sino un falso reflejo
  del entorno (hondo abajo, brillo arriba) con el horizonte que se mece lento,
  un especular amplio que barre la superficie, ribete tenue en el contorno y
  destellos en las crestas de los picos (algoritmo del pintor por profundidad,
  mismo tono en toda la esfera).
- Entre golpes la esfera respira con el nivel general.
- `VEEET_PRESET=gravity` (o `gravedad`).

## Preset Plenóptico

Recreación HD del Plenoptic de Windows Media Player (mecánica medida sobre el
port MIT wmp-legacy-visualizers; sin código de Microsoft).

- **Modo Círculos** (`plen_mode` 0, el clásico "Smokey Circles"): dos pares de
  círculos de onda (canal L y R) que la estela convierte en humo; la paleta
  cicla **azul↔amarillo** y **verde↔naranja** en 120 s (medidos), con zoom de
  retorno 1.05 y decaimiento 4/255 por cuadro, también medidos.
- **Modo Líneas** (1): trazos de onda naranja y azul en espejo, zoom 1.03.
- **Modo Barras** (2): el espectro espejado sobre la fila media, solo blur con
  decaimiento.
- Con color personalizado (`ColorMode::Custom`) las parejas de color del
  original se sustituyen por la paleta propia.
- **Espiral**, **Flor** y **Fuente** no son del original: usan su humo y sus
  colores con otras figuras.
- `VEEET_PRESET=plenoptic` (o `plen_lines`, `plen_bars`, `plen_spiral`,
  `plen_flower`, `plen_fountain`).

## Preset Atractor

- Un **sistema caótico** integrándose en vivo (RK2): una línea que nunca se
  repite, dibujada con su cola como estela. El slider **sistema** elige entre
  Lorenz (la mariposa, con su espejo), Rössler (cascada), Aizawa (toro) y
  Thomas (giro lento y sinuoso).
- `attractor_trails` teje **1–3 trayectorias** con semillas desfasadas; el caos
  las trenza y cada una lleva su tono.
- El caos (`lorenz_rho`, `rossler_c`, `aizawa_d`, `thomas_b`): los **graves lo estiran** y el atractor
  respira con el bombo; el golpe **empuja la trayectoria** y salta de tono; los
  medios giran la cámara.
- `attractor_speed` son los pasos por frame y `attractor_scale` el tamaño en
  pantalla; el giro levemente en perspectiva da el volumen.
- `VEEET_PRESET=attractor`.

## Preset Corona

- **Rayos desde el centro**: uno por banda del espectro (`corona_rays`, 8–128),
  suavizados con sus vecinos; su largo, brillo y ancho crecen con la energía de su
  banda (`corona_amplitude`). Graves al núcleo, agudos en los rayos rápidos.
- En cada **golpe** un fogonazo late en el núcleo, alarga los rayos y empuja la
  estela hacia afuera (`corona_flare`); 0 lo apaga.
- La corona gira despacio (`corona_speed`) y la estela queda flotando como un halo
  que respira con la música.
- Con `corona_shape = 1` los rayos son **espigas**: líneas finas (`line_width`),
  de verde-lima clásico, que giran más rápido con los graves (Bass Spin) y
  destellan en el golpe mientras la estela contra-rota.
- `VEEET_PRESET=corona` (`spikes` también lleva aquí).

## Preset Niagara

Recreación **original** inspirada en Ambience · Niagara de Windows Media Player.
Se midió cuadro a cuadro sobre la demo de
[wmp-legacy-visualizers](https://wmp.ryancircelli.com), sin usar su código.

- **Modo paleta**: el feedback guarda solo la *intensidad* (en el alfa) y la
  colorea con una paleta `fondo → medio → claro`, como las visualizaciones
  Ambience. Paleta en contraste: fondo oscuro de un tono y líneas del tono opuesto
  con núcleo casi blanco; el tono rota muy lento.
- En cada **beat** nace una línea gruesa a cada lado, en espejo, a 40.6 % del ancho
  desde el centro (valor medido). Su forma es la forma de onda en **escalones**
  (tramos verticales unidos por saltos horizontales).
- Cada cuadro el feedback **contrae la imagen en horizontal hacia el centro**
  (×0.93 por cuadro a 30 fps, medido), así las líneas viajan hacia adentro, se
  juntan y se apagan (decaimiento ~0.95 por cuadro) sin llegar a tocarse.
- **Con el beat**: la contracción se acelera en el golpe y casi se detiene entre
  golpes (las líneas avanzan a pulsos), y una ondulación horizontal que se apaga
  con el golpe hace vibrar las líneas.
- `niagara_speed` cambia la velocidad de la contracción; `fx_trail`, la estela.
- `VEEET_PRESET=niagara` (las configs con `lightning` cargan como Niagara).

## Preset Windmill

Recreación **original** inspirada en Ambience · Windmill de Windows Media Player,
medida sobre la misma demo.

- Una **franja** de ~19 % del alto cruza el centro y gira despacio en sentido
  antihorario (~8 °/s, medido; el beat la acelera, `windmill_speed`). La franja
  **borra** la intensidad a su paso y queda del color de fondo.
- Sus **bordes** inyectan la forma de onda en líneas dobles. Con el beat la franja
  **respira** (se abre hasta 45 %) y la amplitud de la onda se triplica.
- La ondulación del feedback sube con el golpe, así los bordes de la nube se rompen
  en jirones y remolinos en vez de quedar lisos al separarse de la franja.
- El resto se difunde (blur y ondulación) y casi no decae: forma una **nube** de
  manchas en una paleta de un solo tono (fondo oscuro → medio → casi blanco).
- **Tinta** (`windmill_ink`): los remolinos de la escena Tinta mueven la nube antes
  del feedback; la franja y las aspas quedan nítidas.
- `VEEET_PRESET=windmill`.

## Fuente de audio

```
app que suena → WASAPI process loopback → mono 48 kHz → FFT/waveform → wgpu
```

Se elige en el menú, pestaña **Audio**:

- **Automático** (predeterminado): cada 400 ms se leen las sesiones de audio de
  todas las salidas activas, con su nivel de pico. Veeet se queda con la app actual
  mientras suene. Si lleva 1,2 s en silencio y otra app suena de forma sostenida
  (350 ms), cambia a esa. Si suenan varias, gana `audio.process` (Spotify).
- **Una app concreta**: la lista *Apps con audio* muestra cada app con sesión de
  audio, un punto encendido si está sonando y el título de su ventana (en un
  navegador, la pestaña activa). Al pulsar una fila, Veeet escucha solo esa app
  aunque otras suenen.
- **Todo el sistema**: loopback del dispositivo de salida predeterminado, con todo
  mezclado.

Detalles:

- Las sesiones de los subprocesos (Chrome, Edge y Firefox reproducen desde un
  proceso hijo) se agrupan en el proceso raíz del mismo ejecutable. El loopback
  se abre sobre ese árbol completo.
- **FxSound, Voicemeeter y similares** reproducen el audio de las demás apps, así
  que siempre "suenan". En automático solo se eligen si no suena ninguna otra app.
  Como se miran todas las salidas, también se encuentra la música que va a un
  dispositivo virtual.
- Si la app capturada se cierra, la captura se reinicia y vuelve a elegir.
- Variables de entorno: `VEEET_AUDIO_MODE=auto|app|device` y
  `VEEET_AUDIO_PROCESS=chrome.exe` (fija esa app y pone el modo en `app`).

Limitaciones:

- El audio en modo exclusivo no se puede capturar.
- El visualizador no controla los reproductores: solo escucha.

## Herramientas de desarrollo

```powershell
# Tono de prueba por WASAPI en el dispositivo predeterminado
cargo run --example play_tone

# Diagnóstico de captura loopback del dispositivo (12 segundos)
cargo run --example audio_probe

# Pasa a src/factory las escenas de fábrica que ajustaste y guardaste en Veeet
cargo run --example factory
```

Los valores de fábrica de cada motor viven en `src/factory/<motor>.toml` y van
dentro del ejecutable. Rust'n'Roll usa los mismos.

Variables de entorno útiles:

- `VEEET_PRESET=ring|alchemy|ambience|scope|niagara|windmill|xmarks|particles|corona|sphere|gravity|plenoptic|attractor|tunnel|terrain|fireworks|galaxy|cymatics|metaballs|aurora|fractal|ink|silk|shapes|flock|spectrum|spirograph|bolts|pipes|staytrue|image|leds|flames|honeycomb|plen_spiral|plen_flower|plen_fountain` arranca
  en ese preset. También acepta el `id` o el nombre de un preset propio o importado.
- `VEEET_AUDIO_PROCESS=chrome.exe` captura el audio de Chrome (útil para probar
  archivos de audio).
- `VEEET_MODE=fullscreen` arranca en pantalla completa.

El prefijo anterior `AURORA_` sigue funcionando.

## Estructura

```
src/
  app.rs              ventana, modos, hotkeys y efectos del menú
  config.rs           TOML, valores por defecto y límites de cada ajuste
  visual.rs           ajustes de una escena y sus motores
  factory/            valores de fábrica de cada motor (TOML)
  preset.rs           presets por archivo: fábrica, propios e importados
  picture.rs          la imagen que guarda una escena: abrir, reducir y leer
  shuffle.rs          modo aleatorio: intervalo, espera al golpe y fundido
  audio/
    capture.rs        hilo WASAPI y ring buffer
    analysis.rs       FFT 2048, Blackman, onda y espectro de Vizz, beats
    fake.rs           audio sintético para desarrollo
  ui/
    mod.rs            pestañas y acciones del menú
    dock.rs           handle, dock y cajón de ajustes
    widgets.rs        sliders, interruptores, chips, pestañas e iconos
    theme.rs          tokens: superficies, tinta, acentos por preset y fuentes
  render/
    wave.rs           pipeline wgpu, onda, Alquimia, Ambiente, feedback, bloom y Grid Tile
    wave/fx.rs        Anillo, Scope, Niagara, Windmill, X Marca y las demás escenas de feedback (geometría + feedback)
    wave/fx/plenoptic.rs  Plenóptico espiral, flor y fuente
    wave/stage.rs     Túnel, Terreno, Fuegos artificiales y Cimática
    wave/stage/galaxy.rs  Galaxia
    wave/stage/orbs.rs  Burbuja, Pulso y Gravedad
    wave/stage/swarm.rs  Membrana, Seda, Formas y Parvada
    wave/stage/mesh.rs  Gelatina, Coraza, Red y Metamorfosis
    wave/stage/       un archivo por motor: spectrum, leds, flames, honeycomb, spirograph, bolts, pipes, staytrue (con su logo en logo.rs) e image
    fields.rs         gotas, fases y remolinos de los shaders de pantalla completa
    fields.wgsl       Metaballs, Aurora, Fractal, Tinta y la tinta de Ambiente y Windmill
    palette.rs        tablas de color de Alquimia
    ambience.rs       audio suavizado y flujo de Ambiente
    ambience.wgsl     gas de Ambiente (fbm + domain warping)
    alchemy.rs        ciclo de modos y parámetros del feedback de Alquimia
    alchemy.wgsl      feedback compartido (zoom, remolino, caleidoscopio, smear, blur,
                      color de fondo, borrador, contracción por eje y modo paleta)
    wave.wgsl         línea y shader de vértices
    highpass.wgsl     high-pass del bloom
    blur.wgsl         blur separable con kernels de Vizz
    bloom.wgsl        composición de los 5 mips
    copy.wgsl         mezcla aditiva del bloom
    final.wgsl        Grid Tile, exposición y salida
  platform/
    mod.rs            foco, Esc, siempre visible, barra de título (Win32 y DWM) y procesos
  hotkeys.rs
  main.rs
assets/
  fonts/              Outfit, Instrument Sans y Geist Mono (OFL)
examples/
  play_tone.rs        reproductor de prueba por WASAPI
  audio_probe.rs      sonda de captura loopback
  factory.rs          tus escenas guardadas como valores de fábrica
docs/
  menu-design.md      dirección de diseño del dock
  dock.png            dock con el cajón abierto
```

## Licencia

Copyright (C) 2026 Kabir.

Veeet es software libre bajo la **GNU General Public License v3.0 o
posterior** (`GPL-3.0-or-later`); el texto completo está en [`LICENSE`](LICENSE).

- Puedes usar, estudiar, modificar y redistribuir el código.
- Si distribuyes una versión modificada o un programa que lo incluya, debe
  publicarse también bajo GPL-3.0 con su código fuente, conservando este aviso de
  copyright (el crédito al autor).

Las fuentes incluidas conservan sus licencias OFL en `assets/fonts/`. Los presets
inspirados en Windows Media Player son recreaciones originales: no incluyen código
ni recursos de Microsoft.

## Créditos

Hecho por [Stay True](https://staytruemx.com).
