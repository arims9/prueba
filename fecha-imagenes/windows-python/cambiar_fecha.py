#!/usr/bin/env python3
"""Cambia la fecha de los archivos de imagen de una carpeta (ventana gráfica).

La fecha puede salir del nombre de cada archivo o ser una fecha fija.
Linux/macOS: cambia la fecha de modificación (y acceso).
Windows: cambia además la fecha de creación. No necesita pywin32.
"""
import os
import re
import sys
import tkinter as tk
from datetime import datetime, timedelta
from tkinter import filedialog, messagebox, ttk

IMAGENES = {".jpg", ".jpeg", ".png", ".gif", ".bmp", ".tif", ".tiff", ".webp",
            ".heic", ".heif", ".avif", ".dng", ".cr2", ".nef", ".arw", ".raw"}
VIDEOS = {".mp4", ".mov", ".avi", ".mkv", ".3gp", ".mpg", ".mpeg", ".wmv", ".m4v", ".webm"}

DIA = r"(\d{4})-(\d{2})-(\d{2})"
AUTO = "Automático (detectar en el nombre)"
FIJA = "Fecha fija para todos"
# Del más específico al más general: el modo automático los prueba en este orden.
PATRONES = {
    "2014-08-30 22.07.38": re.compile(r"(?<!\d)" + DIA + r" (\d{2})\.(\d{2})\.(\d{2})"),
    "2014-08-30 22-07-38": re.compile(r"(?<!\d)" + DIA + r" (\d{2})-(\d{2})-(\d{2})"),
    "20140830_220738": re.compile(r"(?<!\d)(\d{4})(\d{2})(\d{2})_(\d{2})(\d{2})(\d{2})"),
    "20140830220738": re.compile(r"(?<!\d)(\d{4})(\d{2})(\d{2})(\d{2})(\d{2})(\d{2})"),
    "20140830 (solo día, WhatsApp)": re.compile(r"(?<!\d)(\d{4})(\d{2})(\d{2})(?!\d)"),
}


def fecha_del_nombre(nombre, modo=AUTO):
    """Devuelve la fecha escrita en el nombre, o None si no hay una válida."""
    patrones = PATRONES.values() if modo == AUTO else [PATRONES[modo]]
    for patron in patrones:
        for m in patron.finditer(nombre):
            try:
                fecha = datetime(*map(int, m.groups()))
            except ValueError:  # p. ej. mes 13: esos dígitos no eran una fecha
                continue
            if 1900 <= fecha.year <= datetime.now().year + 1:
                return fecha
    return None


def leer_fecha(texto):
    """Interpreta '2001-01-01', '2001-01-01 15:30' o '2001-01-01 15.30.00'."""
    texto = " ".join(texto.replace(".", ":").split())
    for formato in ("%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d"):
        try:
            return datetime.strptime(texto, formato)
        except ValueError:
            pass
    raise ValueError("Escribí la fecha como AAAA-MM-DD o AAAA-MM-DD HH:MM:SS")


def buscar_archivos(carpeta, subcarpetas=False, videos=False):
    extensiones = IMAGENES | VIDEOS if videos else IMAGENES
    encontrados = []

    def error(e):
        if e.filename == carpeta:
            raise e

    for base, dirs, nombres in os.walk(carpeta, onerror=error):
        dirs.sort()
        if not subcarpetas:
            dirs.clear()
        encontrados += [os.path.join(base, n) for n in sorted(nombres)
                        if os.path.splitext(n)[1].lower() in extensiones
                        and not n.startswith("._")]
    return encontrados


def fechas_actuales(ruta):
    """(acceso, modificación, creación) en ns; creación es None fuera de Windows."""
    st = os.stat(ruta)
    creacion = None
    if sys.platform == "win32":
        creacion = getattr(st, "st_birthtime_ns", st.st_ctime_ns)
    return st.st_atime_ns, st.st_mtime_ns, creacion


def _creacion_windows(ruta, ns):
    import ctypes
    from ctypes import wintypes
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.CreateFileW.restype = wintypes.HANDLE
    k32.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD,
                                wintypes.LPVOID, wintypes.DWORD, wintypes.DWORD,
                                wintypes.HANDLE]
    puntero = ctypes.POINTER(wintypes.FILETIME)
    k32.SetFileTime.argtypes = [wintypes.HANDLE, puntero, puntero, puntero]
    k32.CloseHandle.argtypes = [wintypes.HANDLE]
    # FILETIME: intervalos de 100 ns desde 1601-01-01
    v = ns // 100 + 116444736000000000
    ft = wintypes.FILETIME(v & 0xFFFFFFFF, v >> 32)
    # FILE_WRITE_ATTRIBUTES, compartir todo, OPEN_EXISTING
    h = k32.CreateFileW(ruta, 0x100, 7, None, 3, 0x80, None)
    if h == wintypes.HANDLE(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        if not k32.SetFileTime(h, ctypes.byref(ft), None, None):
            raise ctypes.WinError(ctypes.get_last_error())
    finally:
        k32.CloseHandle(h)


def poner_fechas(ruta, acceso, modificacion, creacion):
    if sys.platform == "win32" and creacion is not None:
        _creacion_windows(ruta, creacion)
    os.utime(ruta, ns=(acceso, modificacion))
    # Algunas unidades en la nube aceptan el cambio pero lo ignoran.
    if abs(os.stat(ruta).st_mtime_ns - modificacion) > 2_000_000_000:
        raise OSError("la unidad ignoró el cambio de fecha")


# Windows no convierte fechas anteriores a 1970: para esas se usa el huso
# horario de enero de 2000.
EPOCA = datetime(1970, 1, 1)


def _huso():
    return datetime.fromtimestamp(946684800) - datetime(2000, 1, 1)


def a_segundos(fecha):
    try:
        return int(fecha.timestamp())
    except OSError:
        return int((fecha - _huso() - EPOCA).total_seconds())


def de_segundos(segundos):
    try:
        return datetime.fromtimestamp(segundos)
    except OSError:
        return EPOCA + timedelta(seconds=segundos) + _huso()


def cambiar_fecha(ruta, fecha):
    ns = a_segundos(fecha) * 1_000_000_000
    poner_fechas(ruta, ns, ns, ns)


def texto_fecha(fecha):
    return fecha.strftime("%Y-%m-%d %H:%M:%S")


def _archivo_tema():
    if sys.platform == "win32":
        base = os.environ.get("APPDATA") or os.path.expanduser("~")
    else:
        base = os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
    return os.path.join(base, "CambiarFecha", "tema.txt")


def leer_tema_oscuro():
    try:
        with open(_archivo_tema(), encoding="utf-8") as f:
            return f.read().strip() == "oscuro"
    except (OSError, ValueError):
        return False


def guardar_tema(oscuro):
    try:
        os.makedirs(os.path.dirname(_archivo_tema()), exist_ok=True)
        with open(_archivo_tema(), "w", encoding="utf-8") as f:
            f.write("oscuro" if oscuro else "claro")
    except OSError:
        pass  # sólo se pierde la preferencia para la próxima vez


FONDO, CAMPO, BORDE = "#202124", "#2b2d31", "#4a4d53"
TEXTO, APAGADO, SELECCION = "#e8eaed", "#85898f", "#2f5d9b"


class Ventana(tk.Tk):
    def __init__(self, carpeta=""):
        super().__init__()
        self.title("Cambiar fecha de imágenes")
        self.geometry("900x600")
        self.minsize(700, 420)
        self.carpeta = tk.StringVar(value=carpeta)
        self.modo = tk.StringVar(value=AUTO)
        self.fija = tk.StringVar(value="2001-01-01 00:00:00")
        self.subcarpetas = tk.BooleanVar()
        self.videos = tk.BooleanVar()
        self.oscuro = tk.BooleanVar(value=leer_tema_oscuro())
        self.estado = tk.StringVar(value="Elegí una carpeta para empezar.")
        self.plan = []       # [(id de fila, ruta, fecha nueva)]
        self.anteriores = []  # [(ruta, fechas)] del último cambio
        self.estilo = ttk.Style(self)
        self.tema_claro = self.estilo.theme_use()  # el propio del sistema
        self._armar()
        self._aplicar_tema()
        for var in (self.modo, self.fija, self.subcarpetas, self.videos, self.carpeta):
            var.trace_add("write", self._programar)
        self._espera = None
        if carpeta:
            self.actualizar()

    def _armar(self):
        f = ttk.Frame(self, padding=10)
        f.pack(fill="both", expand=True)
        f.columnconfigure(1, weight=1)
        f.rowconfigure(3, weight=1)
        ttk.Label(f, text="Carpeta:").grid(row=0, column=0, sticky="w")
        e1 = ttk.Entry(f, textvariable=self.carpeta)
        e1.grid(row=0, column=1, sticky="ew", padx=6)
        b1 = ttk.Button(f, text="Elegir…", command=self.elegir)
        b1.grid(row=0, column=2)

        ttk.Label(f, text="Fecha:").grid(row=1, column=0, sticky="w", pady=8)
        g = ttk.Frame(f)
        g.grid(row=1, column=1, columnspan=2, sticky="ew", padx=6)
        self.combo = ttk.Combobox(g, textvariable=self.modo, state="readonly", width=36,
                                  values=[AUTO, *PATRONES, FIJA])
        self.combo.pack(side="left")
        self.entrada_fija = ttk.Entry(g, textvariable=self.fija, width=20, state="disabled")
        self.entrada_fija.pack(side="left", padx=8)

        g = ttk.Frame(f)
        g.grid(row=2, column=1, sticky="w", padx=6)
        c1 = ttk.Checkbutton(g, text="Incluir subcarpetas", variable=self.subcarpetas)
        c1.pack(side="left")
        c2 = ttk.Checkbutton(g, text="Incluir videos", variable=self.videos)
        c2.pack(side="left", padx=12)
        ttk.Checkbutton(f, text="Modo oscuro", variable=self.oscuro,
                        command=self.cambiar_tema).grid(row=2, column=2, sticky="e")

        g = ttk.Frame(f)
        g.grid(row=3, column=0, columnspan=3, sticky="nsew", pady=8)
        self.tabla = ttk.Treeview(g, columns=("archivo", "actual", "nueva", "estado"),
                                  show="headings")
        for col, titulo, ancho in (("archivo", "Archivo", 340), ("actual", "Fecha actual", 150),
                                   ("nueva", "Fecha nueva", 150), ("estado", "Estado", 190)):
            self.tabla.heading(col, text=titulo, anchor="w")
            self.tabla.column(col, width=ancho, stretch=col in ("archivo", "estado"))
        barra = ttk.Scrollbar(g, command=self.tabla.yview)
        self.tabla.configure(yscrollcommand=barra.set)
        barra.pack(side="right", fill="y")
        self.tabla.pack(fill="both", expand=True)

        g = ttk.Frame(f)
        g.grid(row=4, column=0, columnspan=3, sticky="ew")
        self.boton = ttk.Button(g, text="Cambiar fechas", command=self.aplicar, state="disabled")
        self.boton.pack(side="right")
        self.boton_deshacer = ttk.Button(g, text="Deshacer", command=self.deshacer,
                                         state="disabled")
        self.boton_deshacer.pack(side="right", padx=8)
        ttk.Label(g, textvariable=self.estado).pack(side="left")
        self.controles = [e1, b1, c1, c2]

    def cambiar_tema(self):
        self._aplicar_tema()
        guardar_tema(self.oscuro.get())

    def _aplicar_tema(self):
        oscuro = self.oscuro.get()
        if oscuro:
            self.estilo.theme_use("clam")
            self._estilo_oscuro()
        else:
            self.estilo.theme_use(self.tema_claro)
        fondo = FONDO if oscuro else self.estilo.lookup("TFrame", "background")
        self.configure(background=fondo or "SystemButtonFace")
        # La lista desplegable no es un control ttk: se colorea aparte.
        lista = self.tk.call("ttk::combobox::PopdownWindow", self.combo) + ".f.l"
        colores = (CAMPO, TEXTO, SELECCION, "#ffffff") if oscuro else self._lista_clara(lista)
        self.tk.call(lista, "configure", "-background", colores[0], "-foreground", colores[1],
                     "-selectbackground", colores[2], "-selectforeground", colores[3])
        for tag, claro, osc in (("ok", "#1b7a34", "#7bd88f"), ("error", "#b3261e", "#ff8a80"),
                                ("salta", "#777777", APAGADO)):
            self.tabla.tag_configure(tag, foreground=osc if oscuro else claro)
        self._barra_titulo(oscuro)

    def _lista_clara(self, lista):
        """Colores originales de la lista desplegable."""
        return [self.tk.call(lista, "configure", op)[3] for op in
                ("-background", "-foreground", "-selectbackground", "-selectforeground")]

    def _estilo_oscuro(self):
        e = self.estilo
        e.configure(".", background=FONDO, foreground=TEXTO, fieldbackground=CAMPO,
                    bordercolor=BORDE, lightcolor=FONDO, darkcolor=FONDO, troughcolor=FONDO,
                    insertcolor=TEXTO, arrowcolor=TEXTO, focuscolor=BORDE,
                    selectbackground=SELECCION, selectforeground="#ffffff")
        e.map(".", foreground=[("disabled", APAGADO)], background=[("disabled", FONDO)])
        for control in ("TButton", "TScrollbar", "Treeview.Heading"):
            e.configure(control, background="#383b40")
            e.map(control, background=[("disabled", FONDO), ("active", "#4a4e55")],
                  foreground=[("disabled", APAGADO)])
        e.map("TCheckbutton", background=[("active", FONDO)],
              indicatorbackground=[("selected", SELECCION), ("!selected", CAMPO)])
        e.configure("TCheckbutton", indicatorforeground="#ffffff")
        for control in ("TEntry", "TCombobox"):
            e.configure(control, background="#383b40", lightcolor=CAMPO)
            e.map(control, fieldbackground=[("disabled", FONDO), ("readonly", CAMPO)],
                  foreground=[("disabled", APAGADO), ("readonly", TEXTO)],
                  background=[("disabled", FONDO), ("active", "#4a4e55")],
                  selectbackground=[("readonly", CAMPO)],
                  selectforeground=[("readonly", TEXTO)],
                  lightcolor=[("focus", SELECCION)], bordercolor=[("focus", SELECCION)])
        e.configure("Treeview", background=CAMPO)
        e.map("Treeview", background=[("selected", SELECCION)],
              foreground=[("selected", "#ffffff")])

    def _barra_titulo(self, oscuro):
        """En Windows 11, oscurece también la barra de título."""
        if sys.platform != "win32":
            return
        try:
            import ctypes
            from ctypes import wintypes
            self.update_idletasks()
            valor = ctypes.c_int(oscuro)
            # 20 = DWMWA_USE_IMMERSIVE_DARK_MODE
            ctypes.windll.dwmapi.DwmSetWindowAttribute(
                wintypes.HWND(int(self.wm_frame(), 16)), wintypes.DWORD(20),
                ctypes.byref(valor), wintypes.DWORD(4))
        except (OSError, AttributeError, ValueError):
            pass

    def elegir(self):
        actual = self.carpeta.get()
        ruta = filedialog.askdirectory(parent=self, title="Elegí la carpeta", mustexist=True,
                                       initialdir=actual if os.path.isdir(actual) else
                                       os.path.expanduser("~"))
        if ruta:
            self.carpeta.set(ruta)

    def _programar(self, *_):
        """Refresca la vista previa un momento después del último cambio."""
        self.boton.configure(state="disabled")
        if self._espera:
            self.after_cancel(self._espera)
        self._espera = self.after(400, self.actualizar)

    def actualizar(self):
        self._espera = None
        self.plan = []
        self.tabla.delete(*self.tabla.get_children())
        self.boton.configure(state="disabled")
        modo = self.modo.get()
        self.entrada_fija.configure(state="normal" if modo == FIJA else "disabled")
        carpeta = os.path.expanduser(self.carpeta.get().strip())
        if not carpeta:
            self.estado.set("Elegí una carpeta para empezar.")
            return
        if not os.path.isdir(carpeta):
            self.estado.set("La carpeta no existe.")
            return
        try:
            fija = leer_fecha(self.fija.get()) if modo == FIJA else None
            rutas = buscar_archivos(carpeta, self.subcarpetas.get(), self.videos.get())
        except (ValueError, OSError) as e:
            self.estado.set(str(e))
            return
        for ruta in rutas:
            nueva = fija or fecha_del_nombre(os.path.basename(ruta), modo)
            try:
                actual = texto_fecha(de_segundos(os.stat(ruta).st_mtime))
            except (OSError, ValueError, OverflowError):
                actual = "?"
            fila = self.tabla.insert("", "end", tags=() if nueva else ("salta",), values=(
                os.path.relpath(ruta, carpeta), actual, texto_fecha(nueva) if nueva else "—",
                "" if nueva else "Sin fecha en el nombre"))
            if nueva:
                self.plan.append((fila, ruta, nueva))
        saltados = len(rutas) - len(self.plan)
        self.estado.set(f"{len(self.plan)} para cambiar, {saltados} sin fecha en el nombre."
                        if rutas else "No hay imágenes en esta carpeta.")
        if self.plan:
            self.boton.configure(state="normal")

    def _bloquear(self, bloquear):
        for c in self.controles:
            c.configure(state="disabled" if bloquear else "normal")
        self.combo.configure(state="disabled" if bloquear else "readonly")
        self.entrada_fija.configure(
            state="normal" if not bloquear and self.modo.get() == FIJA else "disabled")
        self.boton.configure(state="disabled" if bloquear or not self.plan else "normal")
        self.boton_deshacer.configure(
            state="disabled" if bloquear or not self.anteriores else "normal")

    def aplicar(self):
        if not messagebox.askyesno("Confirmar", f"¿Cambiar la fecha de {len(self.plan)} archivos?",
                                   parent=self):
            return
        self.anteriores = []
        self._bloquear(True)
        self.protocol("WM_DELETE_WINDOW", self.bell)  # no cerrar a mitad de camino
        bien = mal = 0
        for i, (fila, ruta, fecha) in enumerate(self.plan, 1):
            try:
                previas = fechas_actuales(ruta)
                self.anteriores.append((ruta, previas))
                cambiar_fecha(ruta, fecha)
                self.tabla.set(fila, "actual", texto_fecha(fecha))
                self.tabla.set(fila, "estado", "Cambiado")
                self.tabla.item(fila, tags=("ok",))
                bien += 1
            except Exception as e:
                self.tabla.set(fila, "estado", f"Error: {getattr(e, 'strerror', None) or e}")
                self.tabla.item(fila, tags=("error",))
                mal += 1
            self.tabla.see(fila)
            self.estado.set(f"Procesando {i} de {len(self.plan)}…")
            self.update()
        self._bloquear(False)
        self.protocol("WM_DELETE_WINDOW", self.destroy)
        self.estado.set(f"Listo: {bien} cambiados, {mal} con error.")

    def deshacer(self):
        self._bloquear(True)
        self.protocol("WM_DELETE_WINDOW", self.bell)
        fallidos = []
        total = len(self.anteriores)
        for ruta, fechas in self.anteriores:
            try:
                poner_fechas(ruta, *fechas)
            except OSError:
                fallidos.append((ruta, fechas))
            self.update()
        self.anteriores = fallidos
        self._bloquear(False)
        self.protocol("WM_DELETE_WINDOW", self.destroy)
        self.actualizar()
        self.estado.set(f"Deshecho: {total - len(fallidos)} restaurados, {len(fallidos)} con error.")


if __name__ == "__main__":
    Ventana(sys.argv[1] if len(sys.argv) > 1 else "").mainloop()
