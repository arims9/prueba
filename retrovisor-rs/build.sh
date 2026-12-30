#!/usr/bin/env bash
# Compila RetroVisor para Linux (AppImage, glibc >= 2.31: Mint 20/21/22)
# y para Windows 10/11 (.exe), desde un Linux x86_64.
#
# Requisitos: rustup con los destinos x86_64-unknown-linux-gnu y
# x86_64-pc-windows-gnu, cargo-zigbuild + zig (pip install ziglang),
# mingw-w64, cmake, nasm, squashfs-tools y libsquashfuse-dev (+ zlib, zstd,
# xz, lz4, lzo para enlazar el runtime estático del AppImage).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"
DIST="$ROOT/dist"
BUILD="$ROOT/target/appimage"
mkdir -p "$DIST" "$BUILD"

echo "==> Linux (glibc 2.31)"
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.31
LINBIN="$ROOT/target/x86_64-unknown-linux-gnu/release/retrovisor"

echo "==> Windows (x86_64-pc-windows-gnu)"
cargo build --release --target x86_64-pc-windows-gnu
cp "$ROOT/target/x86_64-pc-windows-gnu/release/retrovisor.exe" "$DIST/RetroVisor.exe"

echo "==> AppDir"
APPDIR="$BUILD/AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$APPDIR/usr/share/icons/hicolor/scalable/apps"
install -m755 "$LINBIN" "$APPDIR/usr/bin/retrovisor"
install -m755 "$ROOT/packaging/AppRun" "$APPDIR/AppRun"
cp "$ROOT/packaging/retrovisor.desktop" "$APPDIR/retrovisor.desktop"
cp "$ROOT/packaging/retrovisor.desktop" "$APPDIR/usr/share/applications/"
cp "$ROOT/assets/retrovisor.png" "$APPDIR/retrovisor.png"
cp "$ROOT/assets/retrovisor.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/"
cp "$ROOT/assets/retrovisor.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/"
ln -sf retrovisor.png "$APPDIR/.DirIcon"

echo "==> Runtime del AppImage"
gcc -O2 -static -Wno-format-truncation -o "$BUILD/runtime" "$ROOT/packaging/runtime.c" \
    -I/usr/include/squashfuse -lsquashfuse -lz -lzstd -llzma -llz4 -llzo2
strip "$BUILD/runtime"

echo "==> SquashFS"
rm -f "$BUILD/app.squashfs"
mksquashfs "$APPDIR" "$BUILD/app.squashfs" -root-owned -noappend -comp zstd \
    -Xcompression-level 19 -b 1M -quiet
OUT="$DIST/RetroVisor-x86_64.AppImage"
cat "$BUILD/runtime" "$BUILD/app.squashfs" > "$OUT"
# Firma mágica de AppImage tipo 2: "AI\x02" en el desplazamiento 8.
printf 'AI\x02' | dd of="$OUT" bs=1 seek=8 count=3 conv=notrunc status=none
chmod +x "$OUT"

(cd "$DIST" && sha256sum RetroVisor-x86_64.AppImage RetroVisor.exe > SHA256SUMS)
echo
ls -lh "$DIST"
