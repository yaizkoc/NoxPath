"""NoxPath uygulama ikonu: mat siyah kare, gümüş klasör, içinde N monogramı.
Çalıştırma: python tools/make_icon.py  ->  assets/noxpath.ico + assets/icon256.png"""
from PIL import Image, ImageDraw, ImageFilter

S = 1024  # süper örnekleme


def vgrad(size, top, bot):
    w, h = size
    g = Image.new("RGBA", size)
    px = g.load()
    for y in range(h):
        t = y / max(1, h - 1)
        c = tuple(int(top[i] + (bot[i] - top[i]) * t) for i in range(3)) + (255,)
        for x in range(w):
            px[x, y] = c
    return g


def masked(grad, mask):
    out = Image.new("RGBA", grad.size, (0, 0, 0, 0))
    out.paste(grad, (0, 0), mask)
    return out


def build():
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    # Arka plan: mat siyah-antrasit yuvarlak kare
    m = Image.new("L", (S, S), 0)
    ImageDraw.Draw(m).rounded_rectangle((32, 32, S - 32, S - 32), radius=230, fill=255)
    img.alpha_composite(masked(vgrad((S, S), (36, 36, 40), (13, 13, 15)), m))
    # ince iç çizgi
    ring = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(ring).rounded_rectangle((38, 38, S - 38, S - 38), radius=224, outline=(70, 70, 76, 255), width=5)
    img.alpha_composite(ring)
    # Klasör gövdesi + sekme (tek siluet)
    fm = Image.new("L", (S, S), 0)
    d = ImageDraw.Draw(fm)
    d.rounded_rectangle((176, 400, 848, 800), radius=64, fill=255)  # gövde
    d.rounded_rectangle((176, 268, 500, 470), radius=56, fill=255)  # sekme
    silver = vgrad((S, S), (236, 238, 242), (140, 144, 152))
    # hafif gölge
    sh = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    sh.paste((0, 0, 0, 150), (0, 22), fm)
    img.alpha_composite(sh.filter(ImageFilter.GaussianBlur(18)))
    img.alpha_composite(masked(silver, fm))
    # N monogramı: klasörden oyulmuş mat siyah (iki gövde + köşegen)
    f = ImageDraw.Draw(img)
    ink = (22, 22, 25, 255)
    f.polygon([(372, 470), (450, 470), (680, 746), (602, 746)], fill=ink)  # köşegen
    f.rounded_rectangle((372, 470, 450, 746), radius=22, fill=ink)  # sol gövde
    f.rounded_rectangle((602, 470, 680, 746), radius=22, fill=ink)  # sağ gövde
    return img


if __name__ == "__main__":
    big = build()
    sizes = [16, 32, 48, 64, 128, 256]
    big.resize((256, 256), Image.LANCZOS).save("assets/icon256.png")
    big.save("assets/noxpath.ico", format="ICO", sizes=[(s, s) for s in sizes])
    print("ok", sizes)
