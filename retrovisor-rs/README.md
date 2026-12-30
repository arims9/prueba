# RetroVisor 2 (Rust)

Visor y explorador de imágenes con la interfaz y el flujo de trabajo de los
visores clásicos de finales de los 90, reescrito en Rust. Hay un único
ejecutable por sistema, sin dependencias:

| Sistema | Archivo | Requisitos |
|---|---|---|
| Linux Mint 20 / 21 / 22 (y otras distros x86_64 con glibc ≥ 2.31) | `release/RetroVisor-x86_64.AppImage` | OpenGL (Mesa, incluido en Mint) |
| Windows 10 / 11 (64 bits) | `release/RetroVisor.exe` | OpenGL 2.0+ (cualquier controlador de vídeo actual) |

## Uso

* **Linux:** `chmod +x RetroVisor-x86_64.AppImage` y doble clic (o «Propiedades →
  Permisos → Permitir ejecutar»). Desde *Herramientas → Opciones → General* se
  puede crear la entrada en el menú y hacerlo visor predeterminado.
* **Windows:** doble clic en `RetroVisor.exe`. Es portable: no necesita
  instalación. *Opciones → General → Integrar en el menú* lo añade al menú
  Inicio y a «Abrir con».

La configuración se guarda en `~/.config/retrovisor/retrovisor.json` (Linux)
o `%APPDATA%\retrovisor\retrovisor.json` (Windows).

## Funciones

* **Explorador:**
  * árbol de carpetas con arrastrar y soltar, y panel de vista previa;
  * vistas en miniaturas, iconos grandes, iconos pequeños, lista y detalles;
  * orden y filtros, favoritos, historial, barra de dirección;
  * descripciones en `descript.ion`;
  * copiar, mover, renombrar, papelera, nueva carpeta y portapapeles de archivos.
* **Visor:**
  * zoom (rueda, + − * /), ajuste a ventana y pantalla completa;
  * GIF, WebP y APNG animados;
  * selección y recorte, deshacer;
  * rotar y voltear, redimensionar, ajustes de color y filtros;
  * superposición de información, presentación de diapositivas.
* **Sin pérdida:** rotar y voltear JPEG sin recomprimir (transupp de
  MozJPEG). Si las dimensiones no son múltiplo del bloque JPEG, recodifica a
  calidad 95 para no recortar la imagen.
* **Herramientas:**
  * conversión por lotes, redimensión por lotes y renombrado en serie;
  * impresión con composición de página;
  * fondo de escritorio (Cinnamon, MATE, XFCE, KDE, GNOME o Windows);
  * propiedades con EXIF y edición con programa externo.
* **Estilos de interfaz:** Windows 11 (predeterminado: esquinas redondeadas,
  fondos claros y acento azul), Windows 10 o Clásico (Windows 98). Se elige en
  *Ver → Estilo* o en *Opciones → Apariencia*.
* **Modo oscuro** en cualquiera de los tres estilos (claro / oscuro / según
  el sistema), con `Ctrl+Mayús+D` o el botón de la barra de herramientas.
* **Vista previa a la derecha** (predeterminado) o a la izquierda bajo el
  árbol de carpetas: *Ver → Vista previa a la derecha*, `Ctrl+Mayús+P` o clic
  derecho sobre el título del panel. Los dos paneles laterales se pueden
  ensanchar arrastrando su borde.
* **Renombrar por lotes:** seleccione varios archivos y pulse `F2` (o
  `Ctrl+Mayús+R`). La plantilla admite `*` (nombre original), `###` (contador
  con ceros: 001, 002...), `?` (conserva esa letra del original), `[N2-5]` /
  `[N-4]` (parte del nombre), `[F]` fecha, `[H]` hora, `[X]` fecha EXIF de la
  foto, `[R]` resolución y `[P]` carpeta; además, extensión nueva, contador
  con inicio e incremento, buscar y reemplazar, y mayúsculas/minúsculas. La
  lista muestra el resultado antes de aplicarlo y marca en rojo los nombres
  repetidos o que ya existen.
* **Vista previa nítida:** se decodifica a la resolución real del panel
  (también en pantallas con escala 125-200 %), no a partir de la miniatura.
* **Rotar con `Ctrl+J`** (derecha) y `Ctrl+Mayús+J` (izquierda), en el
  explorador (sin pérdida, sobre las imágenes seleccionadas) y en el visor.
  Los ajustes de color del visor pasan a `Ctrl+Mayús+A`.
* **MozJPEG:** guardar como «JPEG optimizado con MozJPEG» (progresivo,
  Trellis, tablas optimizadas) con calidad, submuestreo y EXIF configurables.
  También permite optimizar sin pérdida JPEG existentes (*Herramientas →
  Optimizar con MozJPEG*).
* **Formatos:**
  * lectura: JPEG, PNG/APNG, GIF, BMP, TIFF, PCX, TGA, ICO, PNM, WebP, QOI, DDS
    y HDR;
  * escritura: MozJPEG, JPEG, PNG, BMP, GIF, TIFF, PCX, TGA, WebP, PNM e ICO.

Línea de órdenes:

```
retrovisor [-s|--slideshow] [-f|--fullscreen] [ARCHIVO|CARPETA...]
retrovisor --convert-moz CALIDAD ENTRADA SALIDA
retrovisor --optimize ARCHIVO.jpg
retrovisor --rotate 90|180|270 ARCHIVO
```

## Compilar

`./build.sh` genera `dist/RetroVisor-x86_64.AppImage` y `dist/RetroVisor.exe`
desde Linux x86_64. Hacen falta:

* rustup con los destinos `x86_64-unknown-linux-gnu` y `x86_64-pc-windows-gnu`;
* `cargo-zigbuild` y `zig` (`pip install ziglang`);
* mingw-w64, cmake y nasm;
* squashfs-tools y libsquashfuse-dev.

Para desarrollo basta con `cargo run --release`.
