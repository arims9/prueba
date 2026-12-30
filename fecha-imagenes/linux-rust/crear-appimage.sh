#!/bin/sh
# Compila el programa y arma ../CambiarFecha-linux-mint-x86_64.AppImage
# Necesita: rustup, curl, dpkg, y cargo-zigbuild + ziglang (pip install cargo-zigbuild ziglang).
# Zig permite compilar contra glibc 2.31, para que funcione desde Linux Mint 20.
set -eu
cd "$(dirname "$0")"
T=target/appimage
D=$T/AppDir
rm -rf "$D"
mkdir -p "$D/usr/bin" "$D/usr/lib-respaldo" "$T/descargas"

cargo zigbuild --release --locked --target x86_64-unknown-linux-gnu.2.31
cp target/x86_64-unknown-linux-gnu/release/cambiar-fecha "$D/usr/bin/"

bajar() { [ -s "$T/descargas/$1" ] || curl -fsSL -o "$T/descargas/$1" "$2"; }

# Bibliotecas de teclado que algunas instalaciones no traen; se usan sólo si faltan.
U=http://archive.ubuntu.com/ubuntu/pool/main/libx
for p in libxkbcommon/libxkbcommon0_0.10.0-1 libxkbcommon/libxkbcommon-x11-0_0.10.0-1 \
         libxcb/libxcb-xkb1_1.14-2; do
    a=${p#*/}_amd64.deb
    bajar "$a" "$U/${p%/*}/$a"
    dpkg -x "$T/descargas/$a" "$T/deb"
done
cp -P "$T"/deb/usr/lib/x86_64-linux-gnu/*.so* "$D/usr/lib-respaldo/"
mkdir -p "$D/usr/share/doc"
cp -r "$T"/deb/usr/share/doc/* "$D/usr/share/doc/"   # licencias de esas bibliotecas

cat > "$D/AppRun" <<'FIN'
#!/bin/sh
AQUI=$(dirname "$(readlink -f "$0")")
if ! PATH="$PATH:/sbin:/usr/sbin" ldconfig -p 2>/dev/null | grep -q 'libxkbcommon-x11\.so\.0'; then
    export LD_LIBRARY_PATH="$AQUI/usr/lib-respaldo${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
exec "$AQUI/usr/bin/cambiar-fecha" "$@"
FIN
chmod +x "$D/AppRun"
cp recursos/cambiar-fecha.desktop recursos/cambiar-fecha.png "$D/"
ln -sf cambiar-fecha.png "$D/.DirIcon"

G=https://github.com/AppImage
bajar appimagetool $G/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
bajar runtime $G/type2-runtime/releases/download/continuous/runtime-x86_64
chmod +x "$T/descargas/appimagetool"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$T/descargas/appimagetool" --no-appstream \
    --runtime-file "$T/descargas/runtime" "$D" ../CambiarFecha-linux-mint-x86_64.AppImage
