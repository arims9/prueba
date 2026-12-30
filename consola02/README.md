# Cyberpunk System Monitor

Monitor de CPU, RAM, discos, red y procesos con aspecto de consola retro: 15 estilos y 25 paletas que se combinan libremente. Escrito en Rust, pesa cerca de 1 MB y no necesita Python. Basado en el monitor original en Python de Ariel M.S. (2025).

![Los 15 estilos](capturas/galeria.jpg)

## Descargas
- **Windows 10/11 (64 bits):** [`cyber-monitor-windows.zip`](cyber-monitor-windows.zip). Descomprimir y abrir `cyber-monitor.exe`. No está firmado: si SmartScreen avisa, elegir "Más información" y "Ejecutar de todas formas".
- **Linux Mint (64 bits):** [`cyber-monitor-linux-mint.deb`](cyber-monitor-linux-mint.deb), doble clic para instalar. Sin instalar: [`cyber-monitor-linux.tar.gz`](cyber-monitor-linux.tar.gz).

## Teclas (también se puede hacer clic en la barra inferior)
| Tecla | Acción |
|---|---|
| M, Tab, F1 o clic derecho | Menú con estilos, colores y opciones |
| E / Shift+E | Estilo siguiente / anterior |
| C / Shift+C | Color siguiente / anterior |
| R | Combinación al azar |
| F / L | Fondo / tipo de letra |
| + / - / 0 | Tamaño de letra / automático |
| A | Animación sí / no |
| S | Sonido sí / no |
| T | Ventana siempre encima |
| F11 | Pantalla completa (Esc también sale) |

Las preferencias se guardan en `%APPDATA%\cyber-monitor\config.txt` (Windows) o `~/.config/cyber-monitor/config.txt` (Linux).

## Estilo Nostromo
Homenaje a "Madre", la computadora de *Alien* (1979): el texto se escribe solo y tiene sonido. Los sonidos son sintetizados por el programa; no se usa audio de la película.

![Estilo Nostromo](capturas/nostromo.jpg)

## Compilar
Con [Rust](https://rustup.rs), dentro de `codigo/`:

```bash
cargo build --release
```

Para agregar un estilo o una paleta, sumar una entrada en `codigo/src/estilos.rs`.

Tipografías incluidas con licencia SIL OFL (`codigo/fuentes/licencias`). `codigo/vendor/minifb` es una copia de [minifb](https://github.com/emoon/rust_minifb) 0.29.1 (MIT/Apache-2.0) con un cambio menor.
