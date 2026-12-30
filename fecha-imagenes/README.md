# Cambiar fecha de imágenes

Programa con ventana que cambia la fecha de los archivos de imagen de una carpeta. Sirve para ordenar fotos que perdieron su fecha original al copiarlas, descargarlas o recibirlas por WhatsApp.

La fecha nueva puede salir **del nombre de cada archivo** o ser **una fecha fija para todos**.

![Programa en Linux Mint](capturas/linux-mint.png)

## Descargar

| Sistema | Archivo | Cómo abrirlo |
|---|---|---|
| Windows 10/11 (64 bits) | [CambiarFecha-windows.zip](CambiarFecha-windows.zip) | Descomprimir y abrir `CambiarFecha.exe`. Si aparece "Windows protegió su PC": **Más información → Ejecutar de todas formas** (el programa no tiene firma digital). |
| Linux Mint 20 o posterior (64 bits) | [CambiarFecha-linux-mint-x86_64.AppImage](CambiarFecha-linux-mint-x86_64.AppImage) | Clic derecho → Propiedades → Permisos → "Permitir ejecutar el archivo como un programa", y doble clic. |

No hay que instalar nada.

## Uso

1. Elegir la carpeta o pegar su ruta.
2. Elegir de dónde sale la fecha.
3. Revisar en la tabla la fecha actual y la nueva de cada archivo. Hasta acá no se modifica nada.
4. Apretar **Cambiar fechas**. **Deshacer** restaura las fechas del último cambio mientras el programa siga abierto.

Hay casillas para incluir subcarpetas, incluir videos y usar el **modo oscuro**, que se recuerda para la próxima vez.

### Formatos que reconoce en el nombre

| Ejemplo | Fecha |
|---|---|
| `2014-08-30 22.07.38.jpg` | 2014-08-30 22:07:38 |
| `2014-08-30 22-07-38.jpg` | 2014-08-30 22:07:38 |
| `IMG_20140830_220738.jpg` | 2014-08-30 22:07:38 |
| `IMG_20140830220738.jpg` | 2014-08-30 22:07:38 |
| `IMG-20190428-WA0020.jpg` (WhatsApp) | 2019-04-28 00:00:00 |

En modo automático los prueba todos. Los archivos sin una fecha válida en el nombre no se tocan.

## Qué fecha cambia

- **Windows:** creación, modificación y último acceso.
- **Linux:** modificación y último acceso. El sistema no permite editar la fecha de creación.
- **No cambia la fecha interna de la foto (EXIF)**, que muchas galerías usan para ordenar.

## Código

- [`linux-rust/`](linux-rust): versión para Linux, en Rust. `cargo test` corre las pruebas y `./crear-appimage.sh` genera el AppImage (los requisitos están al comienzo del script).
- [`windows-python/`](windows-python): versión para Windows, en Python. Para generar el `.exe`, en Windows: `pip install pyinstaller` y `pyinstaller --onefile --windowed --name CambiarFecha cambiar_fecha.py`.
