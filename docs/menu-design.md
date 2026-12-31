# Menús de Veeet

## Dirección

La música ocupa el centro de la pantalla. Los controles viven en el borde derecho o
salen donde se piden, y nunca se quedan encima de lo que se escucha.

Hay tres niveles de presencia:

1. **Píldora**: en el borde derecho, con un engrane y un punto violeta. Se oculta
   junto con el cursor en pantalla completa.
2. **Menú rápido** (`src/ui/quick.rs`): sale con clic derecho sobre la escena o con
   el botón ⋯ de la barra de título. Tiene lo que más se cambia: escena, aleatorio,
   audio, «Siempre visible», guardar y pantalla completa.
3. **Panel** (`src/ui/dock.rs`): 300 px a la derecha, de arriba abajo. Arriba la
   escena activa; debajo, un control de dos opciones, **Escena** y **App**, separa lo
   que guarda cada escena de lo que es igual en todas; luego las secciones como chips.
   Al pie, el estado de la escena, guardar, deshacer y rehacer.

`Esc` cierra un nivel por vez: primero el menú desplegado, luego el panel y, en
pantalla completa, sale de ella.

## Un solo menú

Todos los menús usan `src/ui/menu.rs`: el rápido, el selector de escenas,
«Restablecer» y el ⋯ de cada preset.

- El glifo va al frente y, a la derecha, lo elegido, para leerlo sin abrirlo.
- Elegir una de varias lleva palomita; prender y apagar lleva interruptor.
- Un menú sigue abierto mientras se prueban opciones y se cierra al hacer algo
  definitivo, al hacer clic fuera o con `Esc`.
- Las opciones miden 32 px de alto. Las listas largas se desplazan, y ningún menú
  pasa del alto de la ventana.
- Las flechas recorren las opciones y entran a los submenús. Con un menú abierto no
  cambian de escena; `Ctrl+Z` sigue funcionando.
- Borrar pide un segundo clic en menos de 3 segundos.

## Tokens

Los tokens están en `src/ui/theme.rs`.

| Token | Valor | Uso |
|---|---|---|
| `OBSIDIAN` | `rgb(10,12,16)` α 150 | panel (la píldora, α 225) |
| `SLATE` | `rgb(14,17,22)` | menús, un nivel por encima del panel |
| `WELL` | `rgb(5,7,10)` | rieles, cápsulas y pistas, hundidos |
| `INK` · `INK_SOFT` · `INK_MUTED` · `INK_FAINT` | grises 238 · 195 · 135 · 95 | cuatro niveles de texto |
| bordes | blanco α 12 / 26 | reposo / hover |

**Acento por preset.** Cian `(96,226,255)` onda, ámbar `(255,178,92)` anillo, verde
`(110,235,170)` Alquimia, violeta `(178,140,255)` Ambiente, lima `(150,255,100)` Scope,
blanco hielo `(200,215,255)` Huracán, turquesa `(90,225,225)` Niagara y coral
`(255,140,110)` Windmill. El acento solo aparece en el control
activo: el relleno del riel, la pestaña actual, el chip seleccionado, el interruptor
encendido y Guardar.

**Profundidad.** La profundidad se marca solo con bordes capilares y saltos mínimos
de luminosidad. La única sombra es la de los menús.

**Tipografía.** Outfit para pestañas, microetiquetas y nombres de preset. Instrument
Sans de 11 px para las etiquetas. Geist Mono de 10 px para valores y estado.

**Espaciado.** La base es de 4 px. El panel tiene 14 px de padding y los menús 6 px.
Los radios son de 6 px en controles, 12 px en menús y 18 px en el panel.

## Controles

- **Riel**: 4 px de alto, relleno de acento y pulgar de 12 px con halo en hover. Un
  clic en cualquier punto del riel fija el valor.
- **Cápsula de valor**: `DragValue` en Geist Mono. Se arrastra para el ajuste fino o
  se hace clic para escribir el número.
- **Interruptor**: pista de 30 × 16 px con animación de 120 ms. Reemplaza a las
  casillas.
- **Cambio sin guardar**: punto violeta de 6 px junto a la etiqueta de cada ajuste
  distinto de lo guardado, y en el chip de su sección. Al pasar el puntero sobre el
  control aparece a un lado lo que valía («antes 1.50»; en los colores, una muestra).
- **Chips de preset**: los iconos se dibujan con la misma lógica que el visualizador:
  onda, rejilla LED, y radios con contorno.
