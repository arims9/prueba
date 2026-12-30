"""Genera icono.ico, icono.png e icono48.argb."""
from PIL import Image, ImageDraw
S = 256
im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(im)
d.rounded_rectangle((8, 8, 248, 248), 44, fill=(4, 16, 14, 255), outline=(0, 255, 170, 255), width=12)
for i, h in enumerate((60, 120, 90, 150, 105)):
    x = 44 + i * 35
    for y in range(204, 204 - h, -20):
        c = (255, 85, 119, 255) if h == 150 and y < 80 else (102, 255, 204, 255)
        d.rectangle((x, y - 13, x + 25, y), fill=c)
im.save("recursos/icono.png")
im.save("recursos/icono.ico", sizes=[(16, 16), (32, 32), (48, 48), (256, 256)])
m = im.resize((48, 48), Image.LANCZOS)
open("recursos/icono48.argb", "wb").write(b"".join(bytes((a, r, g, b)) for r, g, b, a in m.getdata()))
