"""Two-tone poster portrait engine (Pillow). See docs/art.md, "Officer portraits".

A portrait is drawn by a function that receives a Canvas. Head shapes are given in
head-local coordinates (origin between the eyes, x right, y down, about 150 x 215 units)
and are tilted, scaled and placed as a group. Every colour is a named tone, so the
wounded and captured variants are tone and prop changes, not redraws.
"""
import math
from PIL import Image, ImageChops, ImageDraw, ImageFilter

W, H, S = 512, 640, 4  # drawing units, and working pixels per unit
OUT = (1024, 1280)

LEAGUE = dict(clothL="#7FB5A6", clothD="#1E4B57", dark="#0C1C22", glow="#2EF2D0",
              bgA="#7FB5A6", bgB="#1E4B57", bgC="#2F6A70", pale="#E8E2CF")
SYNOD = dict(clothL="#B0683F", clothD="#3E3632", dark="#120F0E", glow="#FF6A1A",
             bgA="#8C4A2F", bgB="#FF8A45", bgC="#6E3320", pale="#E8DCC8")


def rgb(c):
    c = c.lstrip("#")
    return tuple(int(c[i:i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t):
    a, b = rgb(a), rgb(b)
    return "#%02x%02x%02x" % tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def grey(c, t):
    r, g, b = rgb(c)
    y = round(0.3 * r + 0.59 * g + 0.11 * b)
    return mix(c, "#%02x%02x%02x" % (y, y, y), t)


class Canvas:
    def __init__(self, side, tones, variant="normal", lit=-1):
        self.side, self.variant, self.lit = side, variant, lit
        self.t = dict(LEAGUE if side == "league" else SYNOD)
        self.t.update(tones)
        self.own_glow = self.t["glow"]
        if variant == "wounded":
            for k in ("skinL", "skinD"):
                self.t[k] = mix(grey(self.t[k], 0.45), "#9aa0a0", 0.18)
            for k in ("bgA", "bgB", "bgC"):
                self.t[k] = mix(grey(self.t[k], 0.35), "#101418", 0.35)
        if variant == "captured":
            other = SYNOD if side == "league" else LEAGUE
            for k in ("bgA", "bgB", "bgC"):
                self.t[k] = mix(grey(other[k], 0.25), "#0b0d10", 0.5)
            self.t["glow"] = mix(self.t["clothD"], "#000000", 0.35)  # light put out
        self.img = Image.new("RGB", (W * S, H * S), self.t["bgA"])
        self.glows = []
        self.turn, self.pitch = 0.0, 0.0
        self.set_head(256, 250, 1.3, 0)
        self.body_x = 256
        self.iris = "#3A5A60" if side == "league" else "#6A4A2E"
        self.brow_tone = None

    # ---- tones and transforms -------------------------------------------------
    def tone(self, name):
        return self.t.get(name, name)

    def set_head(self, x, y, scale, tilt_deg, turn=0.0, pitch=0.0):
        """turn: -1 looks to the viewer's left, +1 right. pitch: -1 chin up, +1 chin down."""
        self.turn, self.pitch = turn, pitch
        if self.variant == "captured":  # head a little bowed
            y += 8
            tilt_deg += 3 * (1 if tilt_deg >= 0 else -1)
        self.hx, self.hy, self.hs, self.ht = x, y, scale, math.radians(tilt_deg)

    def hp(self, p):
        """Head-local point to canvas. Tilt pivots at the base of the neck."""
        # A turned or lifted head: the middle of the face slides, the outline stays.
        k = max(0.0, 1.0 - (p[0] / 86.0) ** 2) if -150 < p[1] < 125 else 0.0
        x, y = p[0] + self.turn * 13 * k, p[1] + self.pitch * 8 * k - 120
        c, s = math.cos(self.ht), math.sin(self.ht)
        return (self.hx + self.hs * (x * c - y * s), self.hy + self.hs * (x * s + y * c + 120))

    # ---- raw drawing in canvas coordinates ------------------------------------
    def _mask(self, pts):
        m = Image.new("L", self.img.size, 0)
        ImageDraw.Draw(m).polygon([(x * S, y * S) for x, y in pts], fill=255)
        return m

    def poly(self, pts, tone, clip=None):
        if clip is None:
            ImageDraw.Draw(self.img).polygon([(x * S, y * S) for x, y in pts], fill=self.tone(tone))
        else:
            m = ImageChops.multiply(self._mask(pts), self._mask(clip))
            self.img.paste(rgb(self.tone(tone)), mask=m)

    def poly2(self, pts, light, dark, split_x):
        """Canvas polygon in two tones, split by a vertical hard edge at split_x."""
        self.poly(pts, light)
        far = 2000 * -self.lit
        self.poly(pts, dark, clip=[(split_x, -99), (split_x + far, -99), (split_x + far, 999), (split_x, 999)])

    def circle(self, x, y, r, tone, n=40):
        self.poly([(x + r * math.cos(i * math.tau / n), y + r * math.sin(i * math.tau / n)) for i in range(n)], tone)

    def band(self, x, y, rx, ry, a0, a1, width, tone, n=40, glow=False):
        """Elliptical arc band from angle a0 to a1 (degrees, 0 = +x, clockwise on screen)."""
        outer = [(x + rx * math.cos(math.radians(a0 + (a1 - a0) * i / n)),
                  y + ry * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]
        inner = [(x + (rx - width) * math.cos(math.radians(a0 + (a1 - a0) * i / n)),
                  y + (ry - width) * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]
        pts = outer + inner[::-1]
        (self.glow if glow else self.poly)(pts, tone) if not glow else self.glow(pts)

    def line(self, a, b, width, tone):
        dx, dy = b[0] - a[0], b[1] - a[1]
        d = math.hypot(dx, dy) or 1
        nx, ny = -dy / d * width / 2, dx / d * width / 2
        self.poly([(a[0] + nx, a[1] + ny), (b[0] + nx, b[1] + ny), (b[0] - nx, b[1] - ny), (a[0] - nx, a[1] - ny)], tone)

    def glow(self, pts):
        """The one glow accent. Drawn last, on top, with a soft halo."""
        self.glows.append(pts)

    # ---- head-local drawing ---------------------------------------------------
    def shadow_clip(self):
        lit, sh = self.lit, -self.lit
        edge = [(0, -260), (0, -6), (lit * 11, 30), (lit * 4, 42), (0, 46), (0, 300)]
        return [self.hp(p) for p in edge + [(sh * 400, 300), (sh * 400, -260)]]

    def h(self, pts, tone):
        self.poly([self.hp(p) for p in pts], tone)

    def h2(self, pts, light, dark):
        """Head-local polygon in two tones along the face's hard light edge."""
        q = [self.hp(p) for p in pts]
        self.poly(q, light)
        self.poly(q, dark, clip=self.shadow_clip())

    def hm(self, pts, light, dark=None):
        """Mirrored pair of head-local polygons; the shadow side takes the dark tone."""
        for s in (-1, 1):
            tone = light if (s == self.lit or dark is None) else dark
            self.h([(s * x, y) for x, y in pts], tone)

    def step(self, base, k):
        """A close step of a face or hair tone. k > 0 lighter, k < 0 darker."""
        lo, hi = self.tone(base[:-1] + "D"), self.tone(base[:-1] + "L")
        if base.endswith("L"):
            return mix(hi, "#ffffff", 0.14 * k) if k > 0 else mix(hi, lo, 0.2 * -k)
        return mix(lo, hi, 0.17 * k) if k > 0 else mix(lo, "#000000", 0.3 * -k)

    def hs2(self, pts, k, base="skin", clip=True):
        """Head-local plane, one step lighter or darker on both sides of the split, kept inside the head."""
        q = [self.hp(p) for p in pts]
        m = self._mask(q)
        if clip:
            m = ImageChops.multiply(m, self._mask([self.hp(p) for p in self.outline]))
        self.img.paste(rgb(self.step(base + "L", k)), mask=m)
        m = ImageChops.multiply(m, self._mask(self.shadow_clip()))
        self.img.paste(rgb(self.step(base + "D", k)), mask=m)

    def crease(self, a, b, w=3.0, k=-1, base="skin"):
        """A crisp line on the face: wrinkle, fold or scar edge."""
        dx, dy = b[0] - a[0], b[1] - a[1]
        d = math.hypot(dx, dy) or 1
        nx, ny = -dy / d * w / 2, dx / d * w / 2
        self.hs2([(a[0] + nx, a[1] + ny), (b[0] + nx * 0.3, b[1] + ny * 0.3), (b[0] - nx * 0.3, b[1] - ny * 0.3), (a[0] - nx, a[1] - ny)], k, base)

    def strand(self, a, b, bend=0.0, w0=14.0, w1=5.0, k=0, base="hair", n=6):
        """A lock of hair: a tapered ribbon from a to b, bowed sideways by `bend`."""
        dx, dy = b[0] - a[0], b[1] - a[1]
        d = math.hypot(dx, dy) or 1
        px, py = -dy / d, dx / d
        cx, cy = (a[0] + b[0]) / 2 + px * bend, (a[1] + b[1]) / 2 + py * bend
        left, right = [], []
        for i in range(n + 1):
            t = i / n
            x = (1 - t) ** 2 * a[0] + 2 * t * (1 - t) * cx + t * t * b[0]
            y = (1 - t) ** 2 * a[1] + 2 * t * (1 - t) * cy + t * t * b[1]
            w = (w0 + (w1 - w0) * t) / 2
            left.append((x + px * w, y + py * w))
            right.append((x - px * w, y - py * w))
        self.hs2(left + right[::-1], k, base, clip=False)

    def dots(self, pts, r=2.2, k=-1, base="skin"):
        """Freckles or stubble: small crisp marks."""
        for x, y in pts:
            self.hs2([(x - r, y), (x, y - r), (x + r, y), (x, y + r)], k, base)

    def hline(self, a, b, width, tone):
        self.line(self.hp(a), self.hp(b), width * self.hs, tone)

    def hglow(self, pts):
        self.glow([self.hp(p) for p in pts])

    # ---- parts ----------------------------------------------------------------
    def head(self, tw=74, cw=76, jw=54, chw=22, top=-112, chin=104, ears=True):
        """Skull and face: two tones split by the hard edge, then three or four close planes
        on each side for forehead, temple, cheek and jaw. Widths are half widths."""
        out = [(0, top), (tw * 0.62, top + 9), (tw, top + 46), (tw + 2, -8), (cw, 28), (jw, 74), (chw, chin), (0, chin + 3)]
        out = out + [(-x, y) for x, y in out[::-1]]
        self.dim = dict(tw=tw, cw=cw, jw=jw, chw=chw, top=top, chin=chin)
        if ears:
            for s in (-1, 1):
                ear = [(s * tw, -10), (s * (tw + 12), -18), (s * (tw + 17), -2), (s * (tw + 15), 24), (s * (cw + 4), 38), (s * (cw - 1), 34)]
                self.outline = ear
                self.hs2(ear, 0)
                self.hs2([(s * (tw + 3), -6), (s * (tw + 11), -10), (s * (tw + 12), 16), (s * (tw + 5), 24)], -1)
                self.hs2([(s * (tw + 5), 0), (s * (tw + 9), -2), (s * (tw + 9), 12), (s * (tw + 6), 14)], -2)
        self.outline = out
        self.h2(out, "skinL", "skinD")
        for s in (-1, 1):
            # Temple and the side of the cheek, falling away from the light.
            self.hs2([(s * tw * 0.8, top + 40), (s * (tw + 4), top + 44), (s * (tw + 4), -8), (s * (cw + 2), 28), (s * (jw + 2), 76), (s * jw * 0.72, 72), (s * cw * 0.74, 22), (s * tw * 0.82, -20)], -1)
            # Under the jaw.
            self.hs2([(s * jw * 0.96, 62), (s * (jw + 3), 74), (s * (chw + 2), chin + 2), (0, chin + 5), (0, chin - 9), (s * chw * 0.9, chin - 11), (s * jw * 0.8, 70)], -2)
            # Cheekbone catching the light.
            self.hs2([(s * 20, 24), (s * cw * 0.72, 14), (s * cw * 0.7, 30), (s * cw * 0.52, 46), (s * 26, 36)], 1)
            # Eye socket under the brow.
            self.hs2([(s * 10, -14), (s * 60, -20), (s * 66, 4), (s * 44, 14), (s * 14, 10)], -1)
        # Forehead plane and the chin.
        self.hs2([(-tw * 0.56, top + 36), (tw * 0.56, top + 36), (tw * 0.46, -32), (-tw * 0.46, -32)], 1)
        self.hs2([(-chw * 0.8, chin - 20), (chw * 0.8, chin - 20), (chw * 0.7, chin - 6), (-chw * 0.7, chin - 6)], 1)

    def eye(self, s, y=0, w=30, h=7, lid=0.0, gaze=0.0, closed=False):
        """One eye: white, iris, pupil, lash line, lid fold and lower lid. lid 0..1 lowers the upper lid."""
        lit = s == self.lit
        ex, ew = s * 36, w / 2
        deep = mix(self.tone("skinD"), "#000000", 0.6)
        lash = mix(self.tone("skinD"), "#000000", 0.35) if lit else deep

        def P(u, v):
            return (ex + s * u, y + v)

        if closed:
            self.h([P(-ew, 0), P(-ew * 0.3, 5), P(ew * 0.5, 5), P(ew, 0), P(ew, 3), P(ew * 0.5, 8), P(-ew * 0.3, 8), P(-ew, 3)], lash)
            for u in (-0.5, 0.1, 0.7):
                self.h([P(ew * u, 7), P(ew * u + 2, 7), P(ew * u + 5, 13), P(ew * u + 3, 13)], lash)
            self.hs2([P(-ew, -9), P(0, -13), P(ew, -8), P(ew, -6), P(0, -10.5), P(-ew, -7)], -1)
            return
        top = h * (1.0 - 0.55 * lid)
        almond = [P(-ew, 1), P(-ew * 0.35, -top), P(ew * 0.45, -top * 0.9), P(ew, -1), P(ew * 0.3, h * 0.78), P(-ew * 0.45, h * 0.72)]
        white = "#F1ECE0" if lit else mix("#F1ECE0", self.tone("skinD"), 0.62)
        self.h(almond, white)
        clip = [self.hp(p) for p in almond]
        cx, cy, r = ex + gaze * 5, y - top * 0.12, h * 1.02
        ring = lambda rr: [self.hp((cx + rr * math.cos(i * math.tau / 14), cy + rr * math.sin(i * math.tau / 14))) for i in range(14)]
        iris = self.iris if lit else mix(self.iris, "#000000", 0.5)
        self.poly(ring(r), iris, clip=clip)
        self.poly(ring(r * 0.72), mix(iris, "#000000", 0.35), clip=clip)
        self.poly(ring(r * 0.42), "#0b0b0d", clip=clip)
        if lit:
            g = [self.hp(p) for p in [(cx - self.lit * 2 - 2, cy - 4), (cx - self.lit * 2 + 2, cy - 4), (cx - self.lit * 2 + 2, cy), (cx - self.lit * 2 - 2, cy)]]
            self.poly(g, "#ffffff", clip=clip)
        # Lash line, lid fold above it, lower lid below.
        self.h([P(-ew - 1, 1), P(-ew * 0.35, -top - 1), P(ew * 0.45, -top * 0.9 - 1), P(ew + 3, -3), P(ew, 0), P(ew * 0.45, -top * 0.9 + 2.2), P(-ew * 0.35, -top + 2.2), P(-ew, 3)], lash)
        fold = top + 5 + 3 * lid
        self.hs2([P(-ew, -3), P(-ew * 0.3, -fold), P(ew * 0.5, -fold * 0.9), P(ew + 2, -5), P(ew * 0.5, -fold * 0.9 + 2), P(-ew * 0.3, -fold + 2)], -1 if lit else 1)
        self.hs2([P(-ew * 0.6, h * 0.72 + 3), P(ew * 0.3, h * 0.78 + 4), P(ew, 2), P(ew * 0.3, h * 0.78 + 6.5), P(-ew * 0.6, h * 0.72 + 5.5)], -1 if lit else 1)

    def face(self, brow=0.0, brow_y=-22, eye_y=0, eye_w=30, eye_h=7, mouth_y=62, mouth_w=30, smile=0.0, brow_t=7,
             closed=False, lid=0.0, gaze=0.0, arch=0.0, nose=1.0, lips=1.0, age=0.0, open=0.0, both=0.0, lift=0.0):
        """Eyes with lids and iris, shaped brows, a modelled nose and lips.
        brow > 0 lowers the inner ends (stern); arch lifts the middle of the brow; smile > 0 lifts
        the lit corner of the mouth, both > 0 lifts both corners (< 0 drops them), open parts the
        lips over the teeth; lift raises the shadow-side brow alone; age 0..1 adds lines by degrees."""
        lit, sh = self.lit, -self.lit
        deep = mix(self.tone("skinD"), "#000000", 0.6)
        browL = self.brow_tone or mix(self.tone("hairD"), self.tone("skinD"), 0.25)
        for s in (lit, sh):
            self.eye(s, eye_y, eye_w, eye_h, lid, gaze, closed)
            tone = browL if s == lit else (mix(browL, "#000000", 0.45) if not self.brow_tone else mix(browL, self.tone("skinD"), 0.5))
            x0, x1, xm = s * 12, s * 61, s * 38
            y0, y1 = brow_y + brow * 8, brow_y - brow * 6 + 3
            if s == sh:
                y0, y1 = y0 - lift * 6, y1 - lift * 8
            ym = (y0 + y1) / 2 - 2 - arch * 7
            t = brow_t
            self.h([(x0, y0 - t * 0.5), (xm, ym - t * 0.62), (x1, y1 - 1), (x1, y1 + 1.2), (xm, ym + t * 0.3), (x0 + s * 2, y0 + t * 0.55)], tone)
        # Nose: lit plane beside the hard edge, wing, nostril, the plane underneath, and the far wing.
        n = nose
        self.hs2([(lit * 3, -12), (lit * 9, -10), (lit * 17 * n, 28), (lit * 12 * n, 30), (lit * 4, 6)], 1)
        self.hs2([(lit * 13 * n, 30), (lit * 24 * n, 33), (lit * 23 * n, 43), (lit * 12 * n, 46)], -1)
        self.hs2([(lit * 4, 30), (lit * 20 * n, 40), (lit * 12 * n, 47), (sh * 12 * n, 47), (sh * 3, 41)], -2)
        self.h([(lit * 9 * n, 41), (lit * 17 * n, 40), (lit * 15 * n, 45), (lit * 8 * n, 45)], mix(self.tone("skinD"), "#000000", 0.3))
        self.hs2([(sh * 2, 26), (sh * 15 * n, 32), (sh * 17 * n, 42), (sh * 4, 44)], 1)
        self.hs2([(-3, 49), (3, 49), (2.5, 57), (-2.5, 57)], -1)  # philtrum
        # Lips: upper bow, mouth line, fuller lower lip, and the shadow under it.
        w, y, up = mouth_w, mouth_y, smile * 9
        lipL, lipD = mix(self.tone("skinL"), "#8C3B35", 0.42), mix(self.tone("skinD"), "#2A0C0C", 0.45)
        o, bo = open * 11, both * 8
        cl, cs = (lit * w, y - up - bo), (sh * w * 0.8, y + up * 0.2 - bo)
        upper = [cl, (lit * w * 0.35, y - 5 * lips), (0, y - 3 * lips), (sh * w * 0.35, y - 5 * lips), cs, (0, y + 2)]
        lower = [(lit * w * 0.86, cl[1] + 2 + o * 0.3), (0, y + 3 + o), (sh * w * 0.7, cs[1] + 2 + o * 0.3), (sh * w * 0.4, y + 2 + 8 * lips + o), (lit * w * 0.45, y + 2 + 9 * lips + o)]
        if o > 0:  # parted: the dark of the mouth, then the upper teeth
            self.h([cl, (0, y + 1), cs, (sh * w * 0.5, y + 3 + o * 0.9), (0, y + 4 + o), (lit * w * 0.6, y + 3 + o * 0.9)], deep)
            teeth = [(lit * w * 0.74, cl[1] * 0.7 + y * 0.3 + 1.5), (0, y + 1.5), (sh * w * 0.6, cs[1] * 0.7 + y * 0.3 + 1.5), (sh * w * 0.5, y + 2 + o * 0.5), (0, y + 3 + o * 0.55), (lit * w * 0.6, y + 2 + o * 0.5)]
            q = [self.hp(p) for p in teeth]
            self.poly(q, "#EDE6D8")
            self.poly(q, mix("#EDE6D8", self.tone("skinD"), 0.55), clip=self.shadow_clip())
        q = [self.hp(p) for p in lower]
        self.poly(q, mix(lipL, "#ffffff", 0.12))
        self.poly(q, mix(lipD, self.tone("skinD"), 0.2), clip=self.shadow_clip())
        q = [self.hp(p) for p in upper]
        self.poly(q, lipL)
        self.poly(q, lipD, clip=self.shadow_clip())
        if o <= 0:
            self.h([(lit * (w + 2), cl[1] - 1), (0, y + 0.5), (sh * (w * 0.8 + 2), cs[1]), (0, y + 3)], deep)
        else:  # corners only
            for cx, cy in (cl, cs):
                self.h([(cx - 3, cy), (cx, cy - 2), (cx + 3, cy), (cx, cy + 2)], deep)
        self.hs2([(-w * 0.5, y + 13 * lips + 2 + o), (w * 0.5, y + 13 * lips + 2 + o), (w * 0.3, y + 13 * lips + 7 + o), (-w * 0.3, y + 13 * lips + 7 + o)], -1)
        # Age, by degrees: folds from nose to mouth, lines under the eyes, forehead, crow's feet.
        if age > 0.2:
            for s in (-1, 1):
                self.crease((s * 24 * n, 42), (s * (w + 8), y + 4), 3.2, -1)
        if age > 0.4:
            for s in (-1, 1):
                self.hs2([(s * 20, eye_y + 14), (s * 40, eye_y + 18), (s * 54, eye_y + 12), (s * 40, eye_y + 21), (s * 20, eye_y + 17)], -1)
        if age > 0.6:
            top = self.dim["top"]
            for i, yy in enumerate((brow_y - 22, brow_y - 34)):
                if yy > top + 30:
                    self.crease((-34 + i * 6, yy), (0, yy - 2), 2.6, -1)
                    self.crease((34 - i * 6, yy), (0, yy - 2), 2.6, -1)
            for s in (-1, 1):
                self.crease((s * 55, eye_y + 2), (s * 66, eye_y - 4), 2.4, -1)
                self.crease((s * 55, eye_y + 5), (s * 67, eye_y + 8), 2.4, -1)
        if age > 0.8:
            for s in (-1, 1):
                self.crease((s * 6, brow_y - 8), (s * 8, brow_y + 6), 2.6, -1)
                self.crease((s * (w + 6), y + 8), (s * (w + 2), y + 26), 2.8, -1)

    def specs(self, y=0, r=19, square=False, tone="pale", w=4):
        """Spectacles: two frames and a bridge."""
        for s in (-1, 1):
            cx = s * 36
            if square:
                for a, b in (((cx - r, y - r * 0.6), (cx + r, y - r * 0.6)), ((cx + r, y - r * 0.6), (cx + r, y + r * 0.6)),
                             ((cx + r, y + r * 0.6), (cx - r, y + r * 0.6)), ((cx - r, y + r * 0.6), (cx - r, y - r * 0.6))):
                    self.hline(a, b, w, tone)
            else:
                n = 20
                for i in range(n):
                    a0, a1 = i * math.tau / n, (i + 1) * math.tau / n
                    self.hline((cx + r * math.cos(a0), y + r * math.sin(a0)), (cx + r * math.cos(a1), y + r * math.sin(a1)), w, tone)
        self.hline((-36 + r, y), (36 - r, y), w, tone)

    def neck(self, nw=34, to_y=430):
        a, b = self.hp((-nw, 60)), self.hp((nw, 60))
        x, l = self.body_x, self.lit
        pts = [a, b, (x + nw * self.hs + 4, to_y), (x - nw * self.hs - 4, to_y)]
        self.poly(pts, mix(self.tone("skinD"), "#000000", 0.25))
        self.poly([self.hp((l * nw, 60)), self.hp((l * nw * 0.4, 100)), (x + l * (nw * self.hs * 0.42), to_y), (x + l * (nw * self.hs + 4), to_y)], mix(self.tone("skinL"), self.tone("skinD"), 0.22))
        self.poly([self.hp((l * nw, 60)), self.hp((l * nw * 0.82, 84)), (x + l * (nw * self.hs * 0.86), to_y), (x + l * (nw * self.hs + 4), to_y)], "skinL")
        # The cord of the neck on the dark side, picked out one step lighter.
        self.poly([self.hp((-l * nw * 0.9, 70)), self.hp((-l * nw * 0.7, 72)), (x - l * 6, to_y), (x - l * 14, to_y)], mix(self.tone("skinD"), self.tone("skinL"), 0.14))

    def shoulders(self, sw=190, y=445, drop=46, light="clothD", dark="dark", lift=0):
        """Torso block. lift raises the lit shoulder (posture)."""
        x, l = self.body_x, self.lit
        pts = [(x - 60, y - 14), (x + 60, y - 14), (x + sw, y + drop), (x + sw + 18, H + 10), (x - sw - 18, H + 10), (x - sw, y + drop)]
        pts = [(px, py - (lift if (px - x) * l > 0 else -lift * 0.4)) for px, py in pts]
        self.poly2(pts, light, dark, x)

    def bandage(self, pts=None):
        """Wounded variant only: a pale wrap across the head, in two tones like the face."""
        if self.variant != "wounded":
            return
        sh = -self.lit
        pts = pts or [(-90, -62), (90, -40), (90, -8), (sh * 20, -14), (-90, -34)]
        m = ImageChops.multiply(self._mask([self.hp(p) for p in pts]), self._mask([self.hp(p) for p in self.outline]))
        self.img.paste(rgb(self.tone("pale")), mask=m)
        m = ImageChops.multiply(m, self._mask(self.shadow_clip()))
        self.img.paste(rgb(mix(self.tone("pale"), "#55606a", 0.5)), mask=m)

    # ---- backgrounds ----------------------------------------------------------
    def bg_rings(self, x=256, y=250, r0=70, step=44, n=9, lo=0, hi=360):
        """League: tide rings. Alternate bands of bgB and bgC over the bgA field."""
        for i in range(n, 0, -1):
            r = r0 + step * (i - 1)
            tone = "bgB" if i % 2 else "bgC"
            if (lo, hi) == (0, 360):
                self.circle(x, y, r, tone, 72)
            else:
                self.band(x, y, r, r, lo, hi, step, tone, 72)
        # Second layer, close in tone: a hairline inside each band and a tide gauge at one edge.
        for i in range(1, n + 1):
            r = r0 + step * (i - 1) - step * 0.38
            if r > 8:
                base = self.tone("bgB" if i % 2 else "bgC")
                self.band(x, y, r, r, 0, 360, 2.2, mix(base, self.tone("bgA"), 0.22), 72)
        gx = 26 if x >= 256 else W - 26
        for i in range(40):
            wdt = 16 if i % 5 == 0 else 8
            self.poly([(gx - wdt / 2, 20 + i * 15), (gx + wdt / 2, 20 + i * 15), (gx + wdt / 2, 22.5 + i * 15), (gx - wdt / 2, 22.5 + i * 15)], mix(self.tone("bgB"), self.tone("bgA"), 0.5))

    def bg_door(self, x=256, top=40, w=215, cut=100, bars=7, bar_w=22, gap=60, horizontal=False, round_top=False):
        """Synod: a furnace door (bgB) in a wall (bgA) behind a grate (bgC)."""
        # Second layer, close in tone: brick courses in the wall.
        course = mix(self.tone("bgA"), self.tone("bgC"), 0.3)
        for i in range(22):
            yy = 6 + i * 30
            self.poly([(-5, yy), (W + 5, yy), (W + 5, yy + 2.5), (-5, yy + 2.5)], course)
            for j in range(9):
                xx = j * 64 + (32 if i % 2 else 0)
                self.poly([(xx, yy), (xx + 2.5, yy), (xx + 2.5, yy + 30), (xx, yy + 30)], course)
        if round_top:
            self.poly([(x - w, H + 10), (x - w, top + w)] + [(x + w * math.cos(math.radians(a)), top + w + w * math.sin(math.radians(a))) for a in range(180, 361, 6)] + [(x + w, H + 10)], "bgB")
        else:
            self.poly([(x - w, H + 10), (x - w, top + cut), (x - w + cut, top), (x + w - cut, top), (x + w, top + cut), (x + w, H + 10)], "bgB")
        # The fire's core, one step brighter, and a riveted frame.
        core = mix(self.tone("bgB"), "#ffffff", 0.16)
        cw_ = w * 0.62
        if round_top:
            self.poly([(x - cw_, H + 10), (x - cw_, top + w)] + [(x + cw_ * math.cos(math.radians(a)), top + w + cw_ * math.sin(math.radians(a))) for a in range(180, 361, 6)] + [(x + cw_, H + 10)], core)
        else:
            self.poly([(x - cw_, H + 10), (x - cw_, top + cut * 0.62 + w * 0.3), (x - cw_ + cut * 0.62, top + w * 0.3), (x + cw_ - cut * 0.62, top + w * 0.3), (x + cw_, top + cut * 0.62 + w * 0.3), (x + cw_, H + 10)], core)
        for i in range(12):
            for sx in (-1, 1):
                self.circle(x + sx * (w + 11), top + (w if round_top else cut) + 26 + i * 46, 4.5, "bgC", 8)
        for i in range(bars):
            o = (i - (bars - 1) / 2) * gap
            if horizontal:
                self.poly([(x - w - 30, 330 + o), (x + w + 30, 330 + o), (x + w + 30, 330 + o + bar_w), (x - w - 30, 330 + o + bar_w)], "bgC")
            else:
                self.poly([(x + o - bar_w / 2, -10), (x + o + bar_w / 2, -10), (x + o + bar_w / 2, H + 10), (x + o - bar_w / 2, H + 10)], "bgC")

    # ---- finish ---------------------------------------------------------------
    def finish(self):
        if self.glows:
            layer = Image.new("RGB", self.img.size, 0)
            d = ImageDraw.Draw(layer)
            for pts in self.glows:
                d.polygon([(x * S, y * S) for x, y in pts], fill=self.tone("glow"))
            if self.variant != "captured":
                halo = layer.filter(ImageFilter.GaussianBlur(9 * S)).point(lambda v: int(v * 0.75))
                self.img = ImageChops.screen(self.img, halo)
            mask = layer.convert("L").point(lambda v: 255 if v > 0 else 0)
            self.img.paste(layer, mask=mask)
        return self.img.resize(OUT, Image.LANCZOS)
