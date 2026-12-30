"""The sixteen named officers. Every face, outfit and object is invented for this game.

Each function draws one officer on a Canvas `c` and must work for all three variants.
Order inside a function: background, things behind the head, neck, body, head, hair,
face, object, bandage, glow.
"""
import math
from engine import Canvas, H, mix

OFFICERS = {}


def officer(key, side, lit=-1, **tones):
    def wrap(fn):
        OFFICERS[key] = (side, lit, tones, fn)
        return fn
    return wrap


def render(key, variant="normal"):
    side, lit, tones, fn = OFFICERS[key]
    c = Canvas(side, tones, variant, lit)
    fn(c)
    return c.finish()


def league_collar(c, sw=205, y=420, h=92, nw=62, glow=True, tone_l="clothL", tone_d="clothD"):
    """Pressure collar: a bell yoke over the shoulders. Its lower rim is the usual League glow."""
    x = c.body_x
    pts = [(x - nw, y), (x + nw, y), (x + sw, y + h), (x + sw - 6, y + h + 26), (x - sw + 6, y + h + 26), (x - sw, y + h)]
    c.poly2(pts, tone_l, tone_d, x)
    rim = dict(x=x, y=y + h + 4, rx=sw + 4, ry=34, a0=8, a1=172, width=13)
    if glow:
        c.band(tone=None, glow=True, **rim)
    else:
        c.band(tone=mix(c.tone("clothL"), "#ffffff", 0.25), **rim)


def synod_plate(c, y=430, side=None, glow=True, bars=4, sw=200):
    """Synod dress: a clay pauldron on one shoulder, grate slits on the other breast."""
    x = c.body_x
    s = side or c.lit
    c.poly([(x + s * 30, y + 6), (x + s * 96, y - 30), (x + s * (sw + 6), y + 12), (x + s * (sw + 14), y + 120), (x + s * 40, y + 96)], "clothL")
    c.poly([(x + s * 30, y + 6), (x + s * 96, y - 30), (x + s * (sw + 6), y + 12), (x + s * 110, y + 40)], mix(c.tone("clothL"), "#ffffff", 0.18))
    if bars:
        for i in range(bars):
            bx = x - s * (44 + i * 30)
            pts = [(bx - 8, y + 86), (bx + 8, y + 86), (bx + 8, y + 150), (bx - 8, y + 150)]
            c.glow(pts) if glow else c.poly(pts, mix(c.tone("clothD"), "#000000", 0.4))


def seam2(c, a, b, w, kl, kd, tl="clothL", td="clothD"):
    """A seam across the body: a thin line, darker (k < 0) or lighter (k > 0) than the cloth under it."""
    def tint(tone, k):
        return mix(c.tone(tone), "#ffffff" if k > 0 else "#000000", abs(k))
    dx, dy = b[0] - a[0], b[1] - a[1]
    d = math.hypot(dx, dy) or 1
    nx, ny = -dy / d * w / 2, dx / d * w / 2
    c.poly2([(a[0] + nx, a[1] + ny), (b[0] + nx, b[1] + ny), (b[0] - nx, b[1] - ny), (a[0] - nx, a[1] - ny)], tint(tl, kl), tint(td, kd), c.body_x)


def suit_ribs(c, sw, y, n):
    """Ribbed under-suit below a League collar."""
    x = c.body_x
    for i in range(n):
        yy = y + i * 24
        seam2(c, (x - sw - 10, yy + 10), (x + sw + 10, yy + 10), 2.4, 0.2, 0.12, "clothD", "dark")
    seam2(c, (x - 3, y - 20), (x - 3, H), 3, -0.4, 0.1, "clothD", "dark")  # front closure


def collar_detail(c, sw, y, h, nw, bars=2, clasped=True, worn=False, shore=False):
    """Pressure collar fittings: neck gasket, panel seams, rim rivets, throat clasp and the
    League rank mark, a tide gauge of rising bars (one lieutenant, two captain, three major
    or staff, four colonel). The shore-born, and wards who have earned a shore name, wear a
    shore line over the gauge."""
    x, l = c.body_x, c.lit
    hi = mix(c.tone("clothL"), "#ffffff", 0.3)
    c.poly2([(x - nw, y), (x + nw, y), (x + nw + 8, y + 11), (x - nw - 8, y + 11)], mix(c.tone("clothL"), "#000000", 0.3), mix(c.tone("clothD"), "#000000", 0.4), x)
    for f in (-0.72, -0.36, 0.36, 0.72):
        seam2(c, (x + f * (nw + 8), y + 11), (x + f * sw, y + h), 2.0, -0.28, 0.14)
    seam2(c, (x - nw * 1.7, y + h * 0.42), (x + nw * 1.7, y + h * 0.42), 1.6, -0.2, 0.1)
    for i in range(11):  # rivets just above the rim
        a = math.radians(14 + i * 15.2)
        c.circle(x + (sw - 16) * math.cos(a), y + h - 12 + 30 * math.sin(a) - 8, 2.4, hi if (math.cos(a) * l > 0) else mix(c.tone("clothD"), "#ffffff", 0.3))
    # Throat clasp: a hexagonal latch, or its strap hanging loose.
    cy = y + 30
    if clasped:
        c.poly([(x - 12, cy), (x - 6, cy - 9), (x + 6, cy - 9), (x + 12, cy), (x + 6, cy + 9), (x - 6, cy + 9)], hi)
        c.poly([(x - 6, cy - 2), (x + 6, cy - 2), (x + 6, cy + 2), (x - 6, cy + 2)], "dark")
    else:
        c.poly([(x + 4, cy - 8), (x + 16, cy - 8), (x + 22, cy + 34), (x + 12, cy + 40)], mix(c.tone("clothD"), "#000000", 0.35))
        c.poly([(x + 11, cy + 26), (x + 23, cy + 24), (x + 25, cy + 38), (x + 13, cy + 42)], hi)
        c.poly([(x - 16, cy - 7), (x - 6, cy - 7), (x - 6, cy + 5), (x - 16, cy + 5)], hi)
        c.poly([(x - 13, cy - 4), (x - 9, cy - 4), (x - 9, cy + 2), (x - 13, cy + 2)], "dark")
    # Rank: tide gauge on the shadow breast.
    bx, by = x - l * (nw + 34), y + h - 22
    for i in range(bars):
        px = bx - l * i * 11
        c.poly([(px - 3.5, by), (px + 3.5, by), (px + 3.5, by - 10 - i * 5), (px - 3.5, by - 10 - i * 5)], c.tone("pale"))
    w = bars * 11
    c.line((bx + l * 6, by + 6), (bx - l * (w - 2), by + 6), 2, c.tone("pale"))
    if shore:
        top = by - 10 - (bars - 1) * 5 - 7
        c.line((bx + l * 6, top), (bx - l * (w - 2), top), 2, c.tone("pale"))
    if worn:  # scuffs and a dent
        for (ax, ay, bx2, by2) in ((-150, 70, -128, 62), (-96, 52, -84, 40), (120, 64, 142, 72), (60, 30, 66, 44)):
            c.line((x + ax, y + ay), (x + bx2, y + by2), 1.6, hi if ax * l > 0 else mix(c.tone("clothD"), "#ffffff", 0.28))
        c.poly([(x + l * 118, y + 44), (x + l * 138, y + 50), (x + l * 126, y + 60)], mix(c.tone("clothL"), "#000000", 0.25))


def plate_detail(c, y, sw=200, rank=1, cracked=False, side=None):
    """Synod dress fittings: rivets and a strap on the pauldron, a coat seam, and the Synod
    rank mark, fired brick stamps on the breast (one per grade)."""
    x = c.body_x
    s = side or c.lit
    clay = c.tone("clothL")
    edge = [(x + s * 40, y + 96), (x + s * (sw + 14), y + 120)]
    for i in range(7):
        t = (i + 0.5) / 7
        c.circle(edge[0][0] + (edge[1][0] - edge[0][0]) * t, edge[0][1] + (edge[1][1] - edge[0][1]) * t - 9, 2.6, mix(clay, "#000000", 0.4))
    c.line((x + s * 110, y + 40), (x + s * (sw + 10), y + 66), 2, mix(clay, "#000000", 0.25))  # fold of the plate
    if cracked:
        pts = [(x + s * 150, y - 6), (x + s * 158, y + 18), (x + s * 148, y + 34), (x + s * 160, y + 58)]
        for a, b in zip(pts, pts[1:]):
            c.line(a, b, 1.8, mix(clay, "#000000", 0.5))
        c.poly([(x + s * 196, y + 4), (x + s * (sw + 6), y + 12), (x + s * (sw + 2), y + 28)], mix(c.tone("clothD"), "#000000", 0.3))  # chip
    # Strap over the other shoulder, with a buckle.
    lo = mix(c.tone("clothD"), "#ffffff", 0.14)
    c.poly([(x - s * 70, y - 6), (x - s * 96, y + 2), (x - s * 20, y + 200), (x + s * 4, y + 200)], lo)
    c.poly([(x - s * 60, y + 50), (x - s * 84, y + 46), (x - s * 78, y + 68), (x - s * 54, y + 72)], mix(clay, "#ffffff", 0.1))
    c.poly([(x - s * 64, y + 55), (x - s * 78, y + 53), (x - s * 75, y + 64), (x - s * 61, y + 66)], "dark")
    seam2(c, (x - s * 2, y + 20), (x - s * 2, H), 2.5, -0.4, 0.12, "clothD", "dark")
    # Rank stamps: bricks pressed into a clay tab on the shadow breast.
    for i in range(rank):
        bx, by = x - s * (150 + i * 30), y + 44 + i * 5
        c.poly([(bx - 12, by - 7), (bx + 12, by - 7), (bx + 12, by + 7), (bx - 12, by + 7)], mix(clay, "#000000", 0.25))
        c.poly([(bx - 9, by - 4), (bx + 9, by - 4), (bx + 9, by + 4), (bx - 9, by + 4)], mix(clay, "#ffffff", 0.12))
        c.line((bx, by - 4), (bx, by + 4), 1.4, mix(clay, "#000000", 0.4))


def stubble(c, y0, y1, w, r=1.3, k=-1, base="skin", gap=20, step=9):
    """Jittered stubble over the jaw, narrowing to the chin, clear of the mouth."""
    pts = [(x + (x * 7 + y * 13) % 9 - 4, y + (x * 11 + y * 5) % 7 - 3) for y in range(y0, y1, step - 2) for x in range(-w, w + 1, step)
           if abs(x) < w + 6 - (y - y0) * 0.9 and not (abs(x) < gap and y < y0 + 12)]
    c.dots(pts, r=r, k=k, base=base)


def creche_braid(c, x, y0, y1):
    """The one detail Brisa Neap and Irsa Bloom share: a thin plait in front of the same ear,
    bound with two pale wraps and a sea-glass bead, as their bunk row wore it."""
    n = int((y1 - y0) / 9)
    for i in range(n):
        y = y0 + i * 9
        d = 2.5 if i % 2 else -2.5
        c.hs2([(x + d - 4, y), (x - d + 4, y + 2), (x - d + 4, y + 10), (x + d - 4, y + 8)], 1 if i % 2 else -1, "hair", clip=False)
    for y in (y0 + 14, y1 - 16):
        c.h([(x - 5, y), (x + 5, y), (x + 5, y + 4), (x - 5, y + 4)], "#D8D2C2")
    c.h([(x - 5, y1 - 8), (x, y1 - 13), (x + 5, y1 - 8), (x, y1 - 3)], "#7FB5A6")
    c.h([(x - 5, y1 - 8), (x, y1 - 13), (x, y1 - 8)], "#B9DCD0")
    c.strand((x, y1 - 3), (x + 1, y1 + 12), bend=0, w0=5, w1=1, k=0)


def temper_brand(c, x, y, k=2):
    """Synod tempering mark: a small brick burned in below the ear, healed pale."""
    c.hs2([(x - 7, y - 4), (x + 7, y - 5), (x + 7, y + 4), (x - 7, y + 5)], k)
    c.hs2([(x - 0.8, y - 4), (x + 0.8, y - 4), (x + 0.8, y + 4), (x - 0.8, y + 4)], -1)


def keeper_mark(c, x, y, rings=1):
    """Keeper's mark: a ring and its ember. A senior keeper wears two rings."""
    hi = mix(c.tone("clothL"), "#ffffff", 0.15)
    if rings > 1:
        c.circle(x, y, 14, hi)
        c.circle(x, y, 11.5, "dark")
    c.circle(x, y, 9, hi)
    c.circle(x, y, 5.5, "dark")
    c.glow([(x, y - 4), (x + 3, y), (x, y + 4), (x - 3, y)])


# ---------------------------------------------------------------- Tidal League

@officer("teya_slackwater", "league", lit=-1, skinL="#C4875F", skinD="#55301F", hairL="#3E5560", hairD="#16232B")
def teya_slackwater(c):
    """Colonel. Still, upright, narrow, chin a little raised. High top knot with one grey
    streak; a healed cut through the lit brow; the knot cord of eleven knots, one per
    year as a ward, hangs from her collar."""
    c.bg_rings(256, 232, 96, 46, 9)
    c.set_head(256, 240, 1.26, 2, turn=0.3, pitch=-0.35)
    # Top knot: a wound bun, bound with a collar-metal band.
    c.h2([(-24, -188), (24, -188), (36, -158), (0, -132), (-36, -158)], "hairL", "hairD")
    for i, x in enumerate((-22, -11, 0, 11, 22)):
        c.strand((x, -186), (x * 0.5, -138), bend=4 if x < 0 else -4, w0=8, w1=5, k=1 if i % 2 else -1)
    c.h2([(-22, -142), (22, -142), (17, -128), (-17, -128)], "clothL", "clothD")
    c.neck(30, 420)
    c.shoulders(170, 440)
    suit_ribs(c, 170, 548, 4)
    league_collar(c, 196, 410, 96, 56)
    collar_detail(c, 196, 410, 96, 56, bars=4)
    c.head(tw=68, cw=70, jw=46, chw=16, top=-108, chin=108)
    c.h2([(-78, 16), (-74, -70), (-40, -128), (40, -128), (74, -70), (78, 16), (62, -58), (30, -92), (0, -70), (-30, -92), (-62, -58)], "hairL", "hairD")
    # Locks drawn tight from the hairline up to the knot.
    roots = [(-66, -52), (-52, -70), (-38, -86), (-22, -86), (-8, -74), (8, -74), (22, -86), (38, -86), (52, -70), (66, -52)]
    for i, (x, y) in enumerate(roots):
        c.strand((x, y), (x * 0.3, -130), bend=-x * 0.12, w0=11, w1=5, k=1 if i % 2 else -1)
    for s in (-1, 1):  # loose wisp in front of each ear
        c.strand((s * 70, -44), (s * 75, 14), bend=s * 4, w0=7, w1=2, k=-1)
    c.h([(-27, -126), (-13, -129), (-7, -76), (-19, -84)], "#C9D6D2")  # grey streak
    c.h([(-21, -126), (-17, -127), (-12, -82), (-15, -84)], "#8FA3A2")
    c.face(brow=0.25, eye_w=24, mouth_w=24, smile=-0.1, age=0.6, lid=0.2, arch=0.25)
    c.crease((-50, -40), (-36, -6), w=4.0, k=2)  # healed cut through the lit brow
    c.crease((-47, -34), (-39, -30), w=2.0, k=-1)
    c.dots([(-42, 30), (-50, 22), (-34, 38), (40, 34), (48, 24)], r=1.8)  # sun marks
    # Knot cord: eleven knots, hung from a ring on the collar on her lit side.
    x0, y0 = 150, 452
    pale, wrap = c.tone("pale"), mix(c.tone("pale"), "#1b2a30", 0.55)
    c.circle(x0, y0 - 6, 9, mix(c.tone("clothL"), "#ffffff", 0.3))
    c.circle(x0, y0 - 6, 5, "clothD")
    c.line((x0, y0), (x0 - 6, H), 4, pale)
    for i in range(11):
        y = y0 + 12 + i * 16
        x = x0 - 6 * (y - y0) / (H - y0)
        r = 9 if i < 10 else 6  # the eleventh is this year's, still loose
        c.poly([(x - r, y), (x - 3, y - 7), (x + 3, y - 7), (x + r, y), (x + 3, y + 7), (x - 3, y + 7)], pale)
        c.line((x - r + 3, y - 3), (x + r - 3, y + 3), 2, wrap)
        c.line((x - 4, y + 4), (x + 5, y - 4), 1.6, wrap)
        c.line((x + r - 1, y), (x + r + 6, y + 4 + i % 3), 1.6, pale)  # tag end
    c.bandage()


@officer("dask_ninefathom", "league", lit=1, skinL="#E0A982", skinD="#6B3A2A", hairL="#C0502E", hairD="#5E2415")
def dask_ninefathom(c):
    """Captain. Young, broad, leaning in chin first, grinning with his teeth. Freckled;
    a split lip that healed crooked; cropped sides and a forward crest of red hair; a
    sounding lead on a line marked at nine fathoms; collar rim chipped."""
    c.bg_rings(120, 520, 60, 58, 10)
    c.body_x = 240
    c.iris = "#4E7A52"
    c.set_head(278, 262, 1.36, 9, turn=-0.35, pitch=-0.3)
    c.neck(44, 440)
    c.shoulders(235, 446, 30, lift=10)
    suit_ribs(c, 235, 556, 4)
    league_collar(c, 238, 424, 84, 74)
    collar_detail(c, 238, 424, 84, 74, bars=2, worn=True)
    # Chips knocked out of the collar rim.
    c.poly([(70, 508), (96, 500), (104, 540), (78, 542)], "clothD")
    c.poly([(400, 506), (416, 500), (426, 524), (408, 530)], "dark")
    c.line((96, 500), (120, 470), 1.6, mix(c.tone("clothD"), "#000000", 0.3))
    c.head(tw=80, cw=84, jw=70, chw=40, top=-104, chin=100)
    c.h2([(-82, -20), (-82, -66), (-58, -110), (58, -110), (82, -66), (82, -20), (70, -70), (-70, -70)], "hairD", "dark")  # cropped sides
    c.dots([(s * (74 + (i * 5) % 7), -66 + i * 6) for s in (-1, 1) for i in range(8)], r=1.4, k=2, base="hair")
    c.h2([(-34, -104), (-18, -150), (30, -168), (74, -150), (96, -108), (60, -122), (40, -98), (0, -92)], "hairL", "hairD")  # crest thrown forward
    for i, (a, b) in enumerate([((-28, -100), (-10, -150)), ((-12, -96), (24, -164)), ((6, -94), (56, -160)), ((24, -96), (80, -142)), ((40, -100), (98, -110))]):
        c.strand(a, b, bend=7, w0=14, w1=3, k=1 if i % 2 else -1)
    c.strand((50, -110), (112, -128), bend=5, w0=7, w1=1.5, k=1)
    c.face(brow=0.35, brow_t=9, eye_w=24, mouth_w=34, smile=0.5, open=0.75, both=0.5, age=0.15, arch=0.3, nose=1.1)
    c.dots([(-52, 18), (-44, 26), (-36, 18), (-28, 26), (-46, 34), (-20, 16), (18, 18), (26, 26), (34, 18), (42, 26), (50, 18), (30, 34), (46, 34), (0, 12), (-6, 22), (8, 24)], r=1.8)
    c.crease((c.lit * 9, 52), (c.lit * 14, 66), w=3.4, k=2)  # split lip
    c.crease((2, -2), (7, 12), w=3.0, k=-1)  # nose broken once
    for i in range(3):  # graze on the shadow cheek
        c.crease((-58 + i * 5, 22 + i * 3), (-40 + i * 5, 30 + i * 3), w=1.8, k=1)
    # Sounding lead: nine fathom marks on the line, a faceted weight with a tallow cup.
    pale, wrap = c.tone("pale"), mix(c.tone("pale"), "#1b2a30", 0.6)
    A, B, P = (204, 430), (284, 432), (232, 512)
    c.line(A, P, 4, pale)
    c.line(B, P, 4, pale)
    for i in range(9):
        a = A if i < 4 else B
        t = (i + 1) / 5.5 if i < 4 else (i - 3.5) / 6.5
        mx, my = a[0] + (P[0] - a[0]) * t, a[1] + (P[1] - a[1]) * t
        c.circle(mx, my, 3.6, wrap, 8)
    c.circle(232, 512, 8, pale)
    c.circle(232, 512, 4, "clothD")
    c.poly([(218, 520), (246, 520), (256, 584), (232, 602), (208, 584)], pale)
    c.poly([(232, 520), (246, 520), (256, 584), (232, 602)], mix(pale, "#40484c", 0.5))
    c.poly([(218, 520), (246, 520), (247, 528), (217, 528)], mix(pale, "#ffffff", 0.35))
    c.poly([(222, 588), (242, 588), (232, 602)], wrap)
    for y in (542, 556, 570):
        c.line((213, y), (251, y), 1.4, wrap)
    c.bandage([(-90, -58), (90, -84), (90, -52), (-90, -26)])


# ---------------------------------------------------------------- Cinder Synod

@officer("anselka_tuyere", "synod", lit=1, skinL="#D9B79A", skinD="#5A3A30", hairL="#EDE6DA", hairD="#8E8378")
def anselka_tuyere(c):
    """Senior Keeper. Old, spare, very upright; long face. White hair drawn back into one
    long braid over the shoulder; the Tolerances held open against her chest."""
    c.bg_door(256, 30, 190, 0, bars=5, bar_w=16, gap=70, round_top=True)
    c.set_head(256, 226, 1.22, 0)
    c.neck(26, 420)
    c.shoulders(150, 428, 70)
    synod_plate(c, 418, glow=False, bars=0, sw=150)
    plate_detail(c, 418, 150, rank=0)
    c.poly2([(211, 374), (301, 374), (318, 432), (194, 432)], 'clothD', 'dark', 256)
    for i in range(-4, 5):
        seam2(c, (256 + i * 10, 376), (256 + i * 14, 432), 2, -0.5, 0.18, 'clothD', 'dark')
    keeper_mark(c, 256, 409, rings=2)
    c.head(tw=62, cw=62, jw=42, chw=18, top=-116, chin=118)
    c.h2([(-70, 8), (-66, -76), (-36, -124), (36, -124), (66, -76), (70, 8), (56, -70), (0, -100), (-56, -70)], "hairL", "hairD")
    for s in (-1, 1):
        for i in range(6):
            c.strand((s * (4 + 8*i), -119), (s * (48 + i*4), -75 + i*14),
                     bend=-s*21, w0=9, w1=2, k=(1,-1,0)[i%3])
        c.strand((s*61, -58), (s*54, 18), bend=s*10, w0=6, w1=1)
    # Braid: over the shadow shoulder and down the front.
    bx, by = c.hp((-74,20))
    c.line((bx, by), (bx + 22, by + 276), 26, 'hairD')
    for i in range(9):
        y = by + i * 34
        x = bx - 10 + (i % 2) * 14 + i * 3
        c.poly([(x - 20, y), (x + 4, y - 14), (x + 22, y + 10), (x - 2, y + 30)], "hairL" if i % 2 else "hairD")
        c.poly([(x-20,y), (x+4,y-14), (x+11,y-5), (x-12,y+12)], '#D2C7B9')
        c.line((x-8,y+13), (x+12,y+1), 2, 'hairD')
        if i in (1, 6):
            c.line((x-12,y+22), (x+22,y+6), 7, 'clothL')
    c.brow_tone = '#675248'
    c.face(brow=0.1, brow_y=-24, eye_w=25, mouth_y=66, mouth_w=22, brow_t=5,
           age=1, gaze=-0.3, lid=0.35, arch=0.6, nose=1.15, lips=0.68, open=0.48)
    c.dots([(45,24),(49,29),(47,35),(54,22),(37,29),(-44,36)], r=1.8)
    for s in (-1, 1):
        c.crease((s*44, 44), (s*31, 82), 4)
        c.crease((s*26, 76), (s*17, 103), 2)
    # The book of Tolerances, open, its page edges lit by the furnace.
    c.poly([(196, 520), (336, 500), (372, 650), (180, 650)], "dark")
    c.poly([(208, 532), (268, 522), (276, 650), (196, 650)], "pale")
    c.poly([(274, 522), (330, 514), (358, 650), (282, 650)], mix(c.tone("pale"), "#40302a", 0.4))
    for i in range(4):
        c.poly([(216, 552 + i * 22), (262, 546 + i * 22), (262, 552 + i * 22), (216, 558 + i * 22)], "clothD")
    for i in range(10):
        x, y = 282 + i, 536 + i*11
        c.line((x,y), (x + (24 if i%4 == 3 else 40), y-5), 3, 'clothD')
    c.line((271,522), (279,648), 5, 'clothL')
    c.poly([(307,512), (319,510), (324,545), (317,540), (312,548)], 'clothL')
    c.glow([(196, 520), (336, 500), (338, 509), (198, 529)])
    c.bandage()


@officer("bartolm_quench", "synod", lit=-1, skinL="#C4977C", skinD="#3A211B", hairL="#9A938C", hairD="#4F4742")
def bartolm_quench(c):
    """Captain. Heavy, tired, stooped, chin down and eyes half shut. Grey hair receding,
    full grey beard; an old furnace burn on the lit temple; his grate gone cold; the
    ledger plate under one arm, filled in and stamped each quarter; a stack pipe behind."""
    c.bg_door(256, 60, 225, 105, bars=7, bar_w=24, gap=62)
    c.body_x = 262
    c.set_head(250, 270, 1.34, -5, turn=0.3, pitch=0.6)
    # Stack pipe behind the shadow shoulder: banded, riveted, its lip hot.
    c.poly([(388, 150), (428, 144), (424, 660), (372, 660)], "clothD")
    c.poly([(388, 150), (398, 148), (386, 660), (372, 660)], mix(c.tone("clothD"), "#ffffff", 0.12))
    for y in (214, 330):
        c.poly([(383, y), (431, y - 6), (431, y + 8), (383, y + 14)], mix(c.tone("clothD"), "#000000", 0.35))
        for x in (392, 406, 420):
            c.circle(x, y + 4 - (x - 383) * 0.125, 2.2, mix(c.tone("clothD"), "#ffffff", 0.3))
    c.poly([(410, 176), (416, 175), (413, 300), (409, 300)], mix(c.tone("clothD"), "#000000", 0.45))  # soot run
    c.neck(46, 450)
    c.shoulders(232, 462, 40, lift=-8)
    synod_plate(c, 452, glow=False, bars=3, sw=226)
    plate_detail(c, 452, sw=226, rank=2, cracked=True)
    c.head(tw=80, cw=86, jw=74, chw=44, top=-100, chin=98)
    c.h2([(-84, -8), (-82, -64), (-56, -108), (-8, -122), (50, -116), (82, -70), (84, -8), (68, -78), (20, -98), (-30, -92), (-66, -66)], "hairL", "hairD")
    for i, (a, b) in enumerate([((-70, -62), (-50, -104)), ((-56, -78), (-24, -116)), ((-34, -90), (6, -120)), ((-8, -96), (36, -116)), ((24, -96), (60, -104)), ((62, -78), (78, -56)), ((-78, -20), (-76, -66)), ((80, -16), (78, -60))]):
        c.strand(a, b, bend=-5, w0=10, w1=4, k=1 if i % 2 else -1)
    # Beard: a broad spade, then locks combed down and out from the mouth.
    c.h2([(-86, 18), (-74, 64), (-40, 116), (0, 132), (40, 116), (74, 64), (86, 18), (60, 44), (34, 50), (0, 44), (-34, 50), (-60, 44)], "hairL", "hairD")
    c.face(brow=-0.35, brow_y=-20, eye_w=22, mouth_y=70, mouth_w=18, smile=-0.3, brow_t=8, age=1.0, lid=0.55, gaze=0.0)
    for i, x in enumerate(range(-66, 67, 12)):
        y0 = 52 + (abs(x) < 30) * 34 - abs(x) * 0.25
        c.strand((x, y0), (x * 0.82, 126 - abs(x) * 0.62), bend=3 if x < 0 else -3, w0=12, w1=3, k=1 if i % 2 else -1)
    for s in (-1, 1):  # moustache over the corners of the mouth, and the join to the hair
        c.strand((s * 3, 52), (s * 44, 76), bend=s * -5, w0=11, w1=3, k=1)
        c.strand((s * 6, 58), (s * 34, 84), bend=s * -4, w0=7, w1=2, k=-1)
        c.strand((s * 84, 6), (s * 78, 56), bend=s * 3, w0=10, w1=5, k=-1)
    # Old burn on the lit temple and cheekbone: a slick paler patch with islands.
    c.hs2([(-80, -44), (-66, -50), (-56, -40), (-58, -24), (-50, -10), (-54, 6), (-64, 20), (-78, 14), (-82, -12)], 1)
    c.hs2([(-76, -36), (-66, -40), (-62, -28), (-68, -14), (-60, -2), (-66, 10), (-76, 6)], 2)
    c.crease((-56, -40), (-58, -24), w=2.2, k=-1)
    c.crease((-58, -24), (-50, -10), w=2.2, k=-1)
    c.crease((-50, -10), (-54, 6), w=2.2, k=-1)
    c.dots([(-70, -26), (-66, -6), (-72, 4)], r=1.6, k=-1)
    # Ledger plate: a clay tablet, ruled, entered, and stamped each quarter.
    clay, ink = c.tone("clothL"), c.tone("dark")
    c.poly([(44, 470), (188, 440), (214, 660), (30, 660)], clay)
    c.poly([(44, 470), (188, 440), (192, 462), (46, 492)], mix(clay, "#ffffff", 0.22))
    c.poly([(44, 470), (58, 467), (46, 660), (30, 660)], mix(clay, "#000000", 0.2))  # edge thickness
    c.poly([(170, 444), (188, 440), (190, 452)], mix(c.tone("clothD"), "#000000", 0.2))  # chipped corner
    c.line((150, 470), (164, 660), 1.6, mix(clay, "#000000", 0.4))  # tally column rule
    for i in range(7):
        y = 506 + i * 21
        w = 78 - (i * 37) % 30
        c.line((60, y + 12), (196 + i, y + 5), 1.0, mix(clay, "#000000", 0.28))
        c.poly([(64, y), (64 + w, y - 4), (64 + w, y + 2), (64, y + 6)], ink)
        for j in range(1 + (i * 3) % 4):  # tally strokes
            c.line((158 + j * 7 + i * 0.6, y - 9), (156 + j * 7 + i * 0.6, y + 1), 2.2, ink)
    for i in range(4):  # quarter stamps along the head of the plate; the fourth is due
        sx, sy = 66 + i * 26, 484 - i * 5.4
        c.circle(sx, sy, 8, mix(clay, "#7A1E0E", 0.75) if i < 3 else mix(clay, "#000000", 0.3))
        c.circle(sx, sy, 5, mix(clay, "#ffffff", 0.22) if i == 3 else mix(clay, "#7A1E0E", 0.35))
    # Stylus on a cord, tucked behind the plate.
    c.line((200, 470), (222, 560), 4, mix(c.tone("clothD"), "#ffffff", 0.25))
    c.line((200, 470), (196, 458), 2, ink)
    c.glow([(388, 150), (428, 144), (429, 160), (387, 166)])
    c.bandage()


# ------------------------------------------------------- Tidal League (cont.)

@officer("ineth_varrow-sule", "league", lit=1, skinL="#D9C2A2", skinD="#5B4636", hairL="#4A4F58", hairD="#1D2026")
def ineth_varrow_sule(c):
    """Marshal's adjutant. Fifties, thin, rigid, chin level, eyes cut sideways at you and
    one brow up; lips pressed thin. Iron-dark hair going grey in a blunt square bob;
    staff collar worn small and high; the statute folio upright, three drafts tabbed."""
    c.bg_rings(256, 150, 30, 24, 22)
    c.iris = "#6A7480"
    c.set_head(256, 232, 1.22, 0, turn=0.25)
    c.neck(24, 430)
    c.shoulders(150, 452, 22)
    suit_ribs(c, 150, 520, 5)
    league_collar(c, 150, 418, 62, 44, glow=False)
    collar_detail(c, 150, 418, 62, 44, bars=3, shore=True)
    c.head(tw=64, cw=64, jw=44, chw=18, top=-112, chin=112, ears=False)
    c.h2([(-92, 70), (-90, -70), (-64, -124), (64, -124), (90, -70), (92, 70), (66, 70), (64, -28), (-64, -28), (-66, 70)], "hairL", "hairD")  # bob
    c.h2([(-66, -24), (-66, -80), (66, -80), (66, -24), (20, -36), (-20, -36)], "hairL", "hairD")  # straight fringe
    for s in (-1, 1):
        for i, x in enumerate((70, 78, 86)):
            c.strand((s * (x - 8), -96 + i * 14), (s * (x + 1), 68), bend=s * 3, w0=7, w1=6, k=1 if i % 2 else -1)
    for i, x in enumerate(range(-58, 59, 13)):
        c.strand((x * 0.7, -118), (x, -30 - (6 if abs(x) < 24 else 0)), bend=1.5 if x < 0 else -1.5, w0=9, w1=9, k=1 if i % 2 else -1)
    for x0, x1, yb in ((14, 18, -34), (40, 46, -27), (-30, -34, -30), (74, 82, 60)):  # grey coming in
        c.h([(x0 * 0.7, -116), (x0 * 0.7 + 2.5, -116), (x1 + 2.5, yb), (x1, yb)], "#AEB6BA")
    c.h([(-93, 66), (-65, 66), (-65, 71), (-93, 71)], mix(c.tone("hairD"), "#000000", 0.3))
    c.face(brow=0.5, brow_y=-18, eye_w=24, eye_h=5, mouth_w=20, smile=-0.15, both=-0.3, lips=0.35, brow_t=5, age=0.85, lid=0.2, gaze=-0.8, lift=0.7, nose=0.9)
    for x in (-11, -5, 5, 11):
        c.crease((x, 51), (x * 1.15, 58), w=1.5, k=-1)  # lines above the lip
    for s in (-1, 1):
        c.crease((s * 40, 34), (s * 30, 78), w=3.5, k=-1)  # hollow under the cheekbone
    # Statute folio, upright: page block, corner plates, three tabbed drafts, two ribbon seals.
    c.poly([(286, 486), (420, 470), (440, 650), (296, 650)], "pale")
    c.poly([(286, 486), (312, 483), (322, 650), (296, 650)], "dark")
    c.poly([(420, 470), (428, 472), (448, 650), (440, 650)], mix(c.tone("pale"), "#2a3338", 0.45))  # page edges
    for i in range(4):
        c.line((423 + i * 0.5, 474 + i * 44), (427 + i * 5, 516 + i * 44), 1, mix(c.tone("pale"), "#ffffff", 0.2))
    for i in range(6):
        c.poly([(332, 512 + i * 22), (408 - (i * 17) % 22, 504 + i * 22), (408 - (i * 17) % 22, 509 + i * 22), (332, 517 + i * 22)], "clothD")
    c.poly([(400, 472), (420, 470), (422, 490)], "clothL")  # corner plate
    c.circle(413, 477, 1.8, "dark")
    for i, col in enumerate(("#C8553A", "#C8553A", "#C8553A")):  # the court-martial, drafted three times
        tx = 332 + i * 22
        c.poly([(tx, 481 - i * 2.6), (tx + 14, 479.4 - i * 2.6), (tx + 14, 466 - i * 2.6), (tx, 468 - i * 2.6)], mix(col, c.tone("bgA"), 0.25 if c.variant == "normal" else 0.7))
    c.poly([(396, 560), (414, 558), (420, 628), (410, 616), (402, 630)], "clothL")
    c.poly([(372, 566), (388, 564), (392, 612), (383, 602), (376, 614)], mix(c.tone("clothL"), "#000000", 0.3))
    c.circle(392, 556, 11, mix(c.tone("clothL"), "#ffffff", 0.2))
    c.circle(392, 556, 6.5, "clothD")
    c.bandage()
    c.glow([(312, 483), (320, 482), (330, 650), (322, 650)])


@officer("pell_ebbmark", "league", lit=-1, skinL="#DDA574", skinD="#5C3320", hairL="#D9B777", hairD="#6A5230")
def pell_ebbmark(c):
    """Captain. Lean, head cocked and turned, one shoulder up, half a grin. Freckles and
    two days of stubble; sandy hair blown hard to one side; skimmer goggles pushed up on
    the forehead, lenses lit; a collar he has not bothered to clasp."""
    c.bg_rings(470, 300, 50, 52, 11)
    c.body_x = 270
    c.set_head(244, 250, 1.28, -11, turn=-0.45, pitch=0.1)
    c.neck(30, 430)
    c.shoulders(185, 440, 50, lift=22)
    suit_ribs(c, 185, 548, 4)
    league_collar(c, 190, 422, 80, 58, glow=False)
    collar_detail(c, 190, 422, 80, 58, bars=2, clasped=False, worn=True)
    c.head(tw=68, cw=70, jw=50, chw=22, top=-108, chin=106)
    # Hair: a swept mass leaving the head on the shadow side, then separate locks.
    c.h2([(-74, -30), (-70, -86), (-34, -128), (30, -140), (96, -128), (150, -96), (112, -92), (128, -66), (84, -74), (74, -30), (62, -80), (0, -96), (-58, -78)], "hairL", "hairD")
    locks = [((-64, -78), (-20, -122), 6), ((-46, -92), (8, -132), 8), ((-20, -100), (52, -134), 8), ((6, -100), (96, -124), 10),
             ((30, -96), (140, -100), 10), ((50, -88), (118, -84), 6), ((60, -80), (120, -62), 5), ((-70, -40), (-66, -84), -4)]
    for i, (a, b, bend) in enumerate(locks):
        c.strand(a, b, bend=-bend, w0=13, w1=3, k=1 if i % 2 else -1)
    c.strand((66, -70), (164, -112), bend=-8, w0=8, w1=1.5, k=1)  # the one that got away
    for s in (-1, 1):
        c.strand((s * 70, -40), (s * 73, 2), bend=s * 3, w0=7, w1=2, k=-1)
    c.bandage([(-90, 6), (90, -30), (90, 0), (-90, 36)])
    # Goggles up on the forehead: strap with buckle, riveted rims, split lenses.
    c.h([(-78, -76), (78, -76), (78, -56), (-78, -56)], "dark")
    c.h([(-78, -68), (78, -68), (78, -64), (-78, -64)], mix(c.tone("dark"), c.tone("clothL"), 0.3))
    c.h([(62, -80), (76, -80), (76, -52), (62, -52)], mix(c.tone("clothL"), "#ffffff", 0.2))  # buckle
    c.h([(66, -74), (72, -74), (72, -58), (66, -58)], "dark")
    for s in (-1, 1):
        rim = [(s * 12, -92), (s * 60, -92), (s * 70, -66), (s * 54, -44), (s * 18, -44), (s * 6, -66)]
        c.h(rim, "dark")
        c.h([(s * 12, -92), (s * 60, -92), (s * 62, -87), (s * 13, -87)], mix(c.tone("dark"), c.tone("clothL"), 0.45))
        # Lens in two panes, parted by a dark glazing bar.
        c.hglow([(s * 18, -83), (s * 40, -83), (s * 30, -53), (s * 22, -53), (s * 14, -66)])
        c.hglow([(s * 45, -83), (s * 56, -83), (s * 61, -66), (s * 50, -53), (s * 35, -53)])
        for px, py in ((12, -90), (60, -90), (68, -66), (54, -46), (18, -46), (8, -66)):
            c.h([(s * px - 2, py), (s * px, py - 2), (s * px + 2, py), (s * px, py + 2)], mix(c.tone("clothL"), "#ffffff", 0.3))
    c.h([(-8, -72), (8, -72), (6, -60), (-6, -60)], "dark")  # nose bridge
    c.face(brow=-0.3, brow_y=-24, eye_w=28, mouth_w=36, smile=1.0, age=0.25, lid=0.3, arch=0.5)
    c.dots([(-50, 20), (-42, 26), (-34, 20), (-26, 28), (-18, 20), (-44, 34), (-30, 36), (16, 22), (24, 28), (32, 20), (40, 28), (48, 20), (36, 36), (-8, 14), (6, 16)], r=1.7)
    stub = [(x + (x * 7 + y * 13) % 9 - 4, y + (x * 11 + y * 5) % 7 - 3) for y in range(70, 102, 7) for x in range(-46, 48, 9) if abs(x) < 54 - (y - 70) * 0.9 and not (abs(x) < 20 and y < 80)]
    c.dots(stub, r=1.3)
    c.crease((34, -40), (44, -16), w=3.5, k=2)  # notch through the far brow
    c.bandage()


@officer("orsolo_maudrey", "league", lit=1, skinL="#A87454", skinD="#3A2219", hairL="#D9D4C8", hairD="#7C776C")
def orsolo_maudrey(c):
    """Major, surgeon. Sixty, heavy, round head, jowls, sloped shoulders; looking down at
    you past the loupe, unhurried, mouth turned down. A close surgeon's cap with white
    tufts under it, white stubble, and a row of clamps along the collar edge."""
    c.bg_rings(256, 470, 110, 70, 8)
    c.iris = "#5A4632"
    c.brow_tone = "#CFC9BC"
    c.set_head(256, 262, 1.36, 0, turn=-0.3, pitch=0.4)
    c.neck(52, 440)
    c.shoulders(250, 470, 60)
    suit_ribs(c, 250, 580, 3)
    league_collar(c, 250, 432, 100, 84)
    collar_detail(c, 250, 432, 100, 84, bars=3, shore=True)
    # Surgeon's mark, our own: a row of stitches closing a line.
    sx, sy = 150, 500
    c.line((sx - 4, sy), (sx + 52, sy - 4), 2, "dark")
    for i in range(5):
        c.line((sx + 2 + i * 11, sy - 8), (sx + 6 + i * 11, sy + 7), 2.2, "dark")
    c.head(tw=82, cw=92, jw=84, chw=52, top=-100, chin=100)
    c.h2([(-84, -52), (-76, -86), (-40, -108), (40, -108), (76, -86), (84, -52)], "hairL", "hairD")  # close cap
    for x in (-40, 0, 40):  # cap seams
        c.hs2([(x - 1.2, -108 if x else -108), (x + 1.2, -108), (x * 1.5 + 1.2, -54), (x * 1.5 - 1.2, -54)], -1, "hair", clip=False)
    c.bandage([(-100, 30), (-20, 10), (-10, 60), (-100, 84)])
    c.face(brow=-0.2, brow_y=-26, eye_w=22, eye_h=5, mouth_y=66, mouth_w=26, smile=-0.1, both=-0.45, brow_t=9, age=1.0, lid=0.45, nose=1.3, lips=0.8)
    for s in (-1, 1):  # jowls and the fold under the chin
        c.hs2([(s * 54, 46), (s * 84, 40), (s * 82, 80), (s * 60, 98), (s * 50, 80)], -1)
        c.crease((s * 50, 80), (s * 60, 98), w=3, k=-2)
    c.crease((-40, 98), (0, 94), w=3, k=-2)
    c.crease((40, 98), (0, 94), w=3, k=-2)
    c.dots([(-60, -64), (-44, -70), (52, -66), (64, 20), (-70, 14), (58, 30)], r=2.4, k=-1)  # age spots
    stubble(c, 70, 98, 60, r=1.3, k=2, gap=30)
    # White tufts above the ears, in locks.
    c.hm([(80, -48), (98, -40), (100, 4), (84, -6)], "hairL", "hairD")
    for s in (-1, 1):
        for i in range(3):
            c.strand((s * 82, -46 + i * 12), (s * (102 + i * 2), -30 + i * 14), bend=s * 3, w0=8, w1=2, k=1 if i % 2 else -1)
    # Loupe on a headband over the lit eye: buckle, hinged arm, housing, lens, a spare flipped up.
    l = c.lit
    c.h([(-86, -50), (86, -50), (86, -40), (-86, -40)], "dark")
    c.h([(-l * 70, -53), (-l * 56, -53), (-l * 56, -37), (-l * 70, -37)], mix(c.tone("clothL"), "#ffffff", 0.25))
    c.h([(-l * 66, -49), (-l * 60, -49), (-l * 60, -41), (-l * 66, -41)], "dark")
    c.h([(l * 14, -22), (l * 58, -22), (l * 62, 18), (l * 10, 18)], "dark")
    c.h([(l * 20, -15), (l * 52, -15), (l * 55, 11), (l * 17, 11)], "pale")
    c.h([(l * 24, -11), (l * 48, -11), (l * 51, 7), (l * 21, 7)], mix(c.tone("pale"), c.tone("bgA"), 0.5))
    c.h([(l * 26, 4), (l * 30, 4), (l * 42, -9), (l * 38, -9)], "pale")  # glint
    c.hline((l * 36, -40), (l * 36, -22), 8, "dark")
    c.h([(l * 31, -45), (l * 41, -45), (l * 41, -35), (l * 31, -35)], mix(c.tone("clothL"), "#ffffff", 0.25))  # hinge
    c.h([(l * 44, -72), (l * 70, -68), (l * 72, -44), (l * 46, -44)], "dark")  # spare lens, up
    c.h([(l * 49, -66), (l * 66, -63), (l * 67, -49), (l * 50, -49)], mix(c.tone("pale"), c.tone("bgA"), 0.5))
    for x, y in ((14, -22), (58, -22), (62, 18), (10, 18)):
        c.h([(l * x - 2, y), (l * x, y - 2), (l * x + 2, y), (l * x, y + 2)], mix(c.tone("clothL"), "#ffffff", 0.3))
    # Clamps along the collar edge: two jaws, a hinge pin, finger loops.
    for i in range(4):
        x = 300 + i * 30
        y = 452 + i * 19
        c.poly([(x, y), (x + 12, y + 8), (x + 2, y + 40), (x - 10, y + 32)], "pale")
        c.line((x + 5, y + 6), (x - 3, y + 34), 1.6, mix(c.tone("pale"), "#1b2a30", 0.6))
        c.circle(x + 1, y + 20, 2.4, "dark")
        c.circle(x - 8, y + 42, 6, "pale", 10)
        c.circle(x - 8, y + 42, 3.2, "clothD", 10)
        c.circle(x + 4, y + 46, 6, "pale", 10)
        c.circle(x + 4, y + 46, 3.2, "clothD", 10)


@officer("brisa_neap", "league", lit=-1, skinL="#E2B48E", skinD="#6E4230", hairL="#2E3A44", hairD="#11171C")
def brisa_neap(c):
    """Lieutenant, first command. Young and small in the frame; round face, wide dark eyes
    looking up, brows lifted, lips just parted. Black bowl cut with a straight fringe and
    the thin crèche plait in front of one ear; a collar a size too large; the order chit
    clipped to it."""
    c.bg_rings(256, 120, 60, 40, 14)
    c.iris = "#3B2A20"
    c.set_head(256, 292, 1.12, -3, turn=0.25, pitch=0.25)
    c.neck(28, 450)
    c.shoulders(170, 470, 30)
    suit_ribs(c, 170, 574, 3)
    league_collar(c, 222, 428, 96, 86)
    collar_detail(c, 222, 428, 96, 86, bars=1)
    c.head(tw=72, cw=78, jw=62, chw=30, top=-104, chin=92)
    c.bandage([(-100, 8), (100, -18), (100, 12), (-100, 38)])
    c.h2([(-88, 20), (-86, -66), (-56, -116), (56, -116), (86, -66), (88, 20), (74, 20), (72, -26), (-72, -26), (-74, 20)], "hairL", "hairD")  # bowl
    for i, x in enumerate(range(-66, 67, 12)):
        c.strand((x * 0.55, -114), (x, -27), bend=3 if x < 0 else -3, w0=9, w1=10, k=1 if i % 2 else -1)
    for s in (-1, 1):
        c.strand((s * 64, -100), (s * 81, 20), bend=s * -6, w0=9, w1=9, k=1)
        c.strand((s * 76, -70), (s * 86, 14), bend=s * -3, w0=6, w1=5, k=-1)
    c.hs2([(-78, -62), (-40, -78), (40, -78), (78, -62), (76, -54), (40, -70), (-40, -70), (-76, -54)], 2, "hair", clip=False)  # sheen
    c.hs2([(-73, -29), (73, -29), (73, -25), (-73, -25)], -2, "hair", clip=False)
    creche_braid(c, -81, 16, 84)
    c.face(brow=-0.5, brow_y=-21, eye_w=34, eye_h=11, mouth_y=58, mouth_w=16, smile=0.0, open=0.3, brow_t=5, arch=0.35, lips=1.15, nose=0.85)
    c.hs2([(-56, 22), (-30, 18), (-26, 36), (-50, 44)], 1)  # round cheeks
    c.hs2([(56, 22), (30, 18), (26, 36), (50, 44)], 1)
    c.dots([(-16, 20), (-8, 26), (10, 22), (18, 28), (0, 16)], r=1.5)
    # Order chit clipped to the collar: clip, three lines, a counter-stamp, one dog-ear.
    c.poly([(108, 468), (176, 452), (190, 540), (122, 556)], "pale")
    c.poly([(176, 452), (190, 540), (184, 541), (171, 453)], mix(c.tone("pale"), "#1b2a30", 0.3))
    c.poly([(122, 556), (136, 553), (120, 542)], mix(c.tone("pale"), "#1b2a30", 0.45))
    for i in range(3):
        c.poly([(122, 486 + i * 18), (170 - i * 9, 475 + i * 18 + i * 2), (171 - i * 9, 480 + i * 18 + i * 2), (123, 491 + i * 18)], "clothD")
    c.circle(166, 530, 9, mix(c.tone("pale"), "#B5402A", 0.55))
    c.circle(166, 530, 5.5, "pale")
    c.poly([(132, 446), (150, 442), (154, 470), (136, 474)], "dark")
    c.poly([(135, 449), (147, 446), (148, 452), (136, 455)], mix(c.tone("clothL"), "#ffffff", 0.3))


@officer("hemmet_holdfast", "league", lit=1, skinL="#D39A78", skinD="#5E3528", hairL="#8A7A68", hairD="#3E3229")
def hemmet_holdfast(c):
    """Captain, walker crews. Stocky, fifties, easy stance, head turned, eyes creased by
    a smile that stays under the moustache. Head wrap knotted at the back; a grease
    thumbprint on one cheek; a walker spanner over the shoulder, grip bound in furnace clay."""
    c.bg_rings(256, 700, 150, 60, 9)
    c.body_x = 250
    c.iris = "#6B5B3A"
    c.set_head(262, 268, 1.3, 4, turn=0.4)
    # Spanner behind the lit shoulder: shaft, open jaw, size notches, a clay-bound grip.
    pale = c.tone("pale")
    c.line((420, 640), (392, 150), 26, pale)
    c.line((425, 640), (398, 150), 7, mix(pale, "#1b2a30", 0.35))
    c.poly([(352, 150), (366, 86), (392, 96), (384, 132), (404, 134), (412, 98), (438, 92), (438, 156)], pale)
    c.poly([(412, 98), (438, 92), (438, 156), (424, 154)], mix(pale, "#1b2a30", 0.35))
    c.circle(395, 150, 7, mix(pale, "#1b2a30", 0.55))
    for i in range(4):
        c.line((384, 200 + i * 16), (396, 199 + i * 16), 2, mix(pale, "#1b2a30", 0.6))
    c.line((416, 560), (408, 420), 30, "#8C4A2F")
    for i in range(7):
        c.line((393, 432 + i * 19), (424, 426 + i * 19), 2.2, "#5A2C1A")
    c.line((409, 420), (407.5, 400), 3, "#C9C2B0")  # cord end
    c.neck(46, 440)
    c.shoulders(228, 452, 44)
    suit_ribs(c, 228, 560, 4)
    league_collar(c, 226, 430, 86, 76)
    collar_detail(c, 226, 430, 86, 76, bars=2, shore=True, worn=True)
    # The cohort tag he kept: three beads on a wire, hung from the collar.
    for i in range(3):
        c.circle(152 + i * 1.5, 494 + i * 12, 4.6, "pale" if i != 1 else "#7FB5A6", 8)
    c.line((152, 478), (152, 490), 1.6, "pale")
    c.head(tw=80, cw=84, jw=70, chw=40, top=-100, chin=98)
    c.h2([(-86, -30), (-82, -78), (-50, -112), (50, -112), (82, -78), (86, -30), (0, -44)], "clothL", "clothD")  # head wrap
    for a, b in (((-80, -70), (20, -52)), ((-60, -98), (60, -62)), ((-20, -110), (80, -74)), ((-84, -40), (-30, -46))):
        c.hs2([(a[0], a[1] - 1.3), (b[0], b[1] - 1.3), (b[0], b[1] + 1.3), (a[0], a[1] + 1.3)], -1, "cloth", clip=False)
    c.hs2([(-86, -34), (0, -48), (86, -34), (86, -30), (0, -44), (-86, -30)], 1, "cloth", clip=False)
    c.h([(-84, -50), (-128, -74), (-120, -40), (-140, -20), (-86, -30)], "clothD")  # knot tails
    c.h([(-84, -50), (-96, -62), (-98, -36), (-86, -30)], mix(c.tone("clothD"), "#000000", 0.3))
    c.h([(-104, -56), (-128, -74), (-121, -46)], mix(c.tone("clothD"), "#ffffff", 0.14))
    c.bandage([(20, 6), (100, -4), (100, 50), (30, 46)])
    c.face(brow=-0.15, brow_y=-22, eye_w=26, mouth_y=70, mouth_w=14, smile=0.3, both=0.6, age=0.8, lid=0.4, arch=0.25, nose=1.15)
    for s in (-1, 1):
        c.hs2([(s * 30, 18), (s * 56, 12), (s * 62, 26), (s * 40, 34)], 1)  # cheeks pushed up
    stubble(c, 72, 98, 54, r=1.3, k=-1, gap=34)
    c.h2([(-46, 50), (0, 42), (46, 50), (58, 92), (40, 80), (26, 60), (0, 56), (-26, 60), (-40, 80), (-58, 92)], "hairL", "hairD")  # moustache
    for s in (-1, 1):
        c.strand((s * 3, 47), (s * 44, 72), bend=s * -6, w0=10, w1=4, k=1)
        c.strand((s * 14, 50), (s * 55, 90), bend=s * -7, w0=8, w1=2, k=-1)
        c.strand((s * 30, 52), (s * 50, 78), bend=s * -3, w0=6, w1=2, k=1)
    c.hs2([(40, 30), (52, 26), (58, 36), (54, 48), (42, 46)], -2)  # grease thumbprint
    c.dots([(62, 44), (36, 50)], r=1.8, k=-2)


@officer("tamsel_calloway-ames", "league", lit=-1, skinL="#F0CDB0", skinD="#7A4A3A", hairL="#E0BE74", hairD="#6E5326")
def tamsel_calloway_ames(c):
    """Captain by family arrangement. Twenties, tall, long neck, chin lifted, eyes half
    lidded, a one-sided smile. Fair hair combed up in a high wave; a polished collar;
    the family sash across it, woven edges, with a lit crest."""
    c.bg_rings(90, 110, 60, 50, 13)
    c.iris = "#5F8FA8"
    c.set_head(262, 214, 1.2, -7, turn=-0.3, pitch=-0.6)
    c.neck(26, 430)
    c.shoulders(176, 450, 40)
    suit_ribs(c, 176, 552, 4)
    league_collar(c, 180, 426, 76, 52, glow=False)
    collar_detail(c, 180, 426, 76, 52, bars=2, shore=True)
    c.poly([(166, 470), (178, 466), (128, 502), (112, 502)], mix(c.tone("clothL"), "#ffffff", 0.4))  # polish
    c.poly([(188, 462), (193, 461), (150, 500), (143, 500)], mix(c.tone("clothL"), "#ffffff", 0.4))
    c.head(tw=66, cw=66, jw=50, chw=26, top=-106, chin=110)
    c.h2([(-72, -6), (-70, -70), (-52, -112), (-20, -150), (40, -166), (84, -140), (62, -128), (76, -96), (72, -6), (62, -66), (10, -92), (-56, -62)], "hairL", "hairD")  # high wave
    for i, (a, b) in enumerate([((-60, -62), (-30, -140)), ((-40, -70), (0, -158)), ((-14, -84), (34, -164)), ((10, -90), (64, -152)), ((36, -80), (82, -140)), ((56, -68), (74, -100))]):
        c.strand(a, b, bend=-9, w0=14, w1=4, k=1 if i % 2 else -1)
    for s in (-1, 1):
        c.strand((s * 68, -60), (s * 71, -6), bend=s * 2, w0=8, w1=3, k=-1)
    c.bandage()
    c.face(brow=-0.3, brow_y=-24, eye_w=28, mouth_w=26, smile=0.75, brow_t=5, lid=0.4, arch=0.45, lift=0.5, lips=1.1)
    c.dots([(34, 42)], r=2.4, k=-2)  # the family mole
    c.crease((-52, 30), (-40, 34), w=2.4, k=2)  # one small, recent nick
    # Sash from the lit shoulder across the chest: woven edges, chevrons, the crest and its pin.
    pale = c.tone("pale")
    c.poly([(96, 452), (150, 436), (420, 650), (330, 650)], pale)
    c.poly([(150, 436), (160, 434), (432, 650), (420, 650)], "clothD")
    c.line((106, 452), (342, 650), 2.2, mix(pale, c.tone("clothD"), 0.6))
    c.line((142, 440), (408, 650), 2.2, mix(pale, c.tone("clothD"), 0.6))
    for i in range(9):
        t = i / 9
        mx, my = 124 + 252 * t, 446 + 204 * t
        if 200 < mx < 280:
            continue
        c.line((mx - 12, my + 10), (mx + 6, my + 4), 2, mix(pale, c.tone("clothD"), 0.45))
        c.line((mx + 6, my + 4), (mx + 12, my - 12), 2, mix(pale, c.tone("clothD"), 0.45))
    crest = [(214, 508), (240, 496), (266, 512), (262, 548), (238, 566), (216, 546)]
    c.poly([(x + (x - 240) * 0.3, y + (y - 530) * 0.3) for x, y in crest], "dark")
    c.poly([(x + (x - 240) * 0.3, y + (y - 530) * 0.3) for x, y in crest[:3]] + [(240, 530)], mix(c.tone("dark"), "#ffffff", 0.14))
    c.glow([(214, 508), (240, 496), (240, 530)])
    c.glow([(244, 498), (266, 512), (262, 548), (244, 530)])
    c.glow([(216, 512), (238, 534), (238, 566), (216, 546)])
    c.circle(240, 484, 4, mix(c.tone("clothL"), "#ffffff", 0.4))


# -------------------------------------------------------- Cinder Synod (cont.)

@officer("hadrun_clinker", "synod", lit=-1, skinL="#C98B6B", skinD="#4A261C", hairL="#7A3B2C", hairD="#3A1712")
def hadrun_clinker(c):
    """Stoker-Captain. Huge, square, bull neck, head down like a ram. Bald; an old burn
    across one side of the skull; a furnace respirator hanging on his chest."""
    c.bg_door(256, 150, 300, 60, bars=6, bar_w=30, gap=74, horizontal=True)
    c.set_head(256, 262, 1.32, 0)
    c.neck(66, 430)
    c.shoulders(262, 436, 30)
    synod_plate(c, 430, sw=258, bars=0)
    plate_detail(c, 430, 258, rank=2, cracked=True)
    c.head(tw=86, cw=92, jw=88, chw=58, top=-98, chin=98)
    stubble(c, 49, 98, 86, r=1.6, gap=40, step=11)
    temper_brand(c, 73, 42)
    c.h([(-86, -40), (-80, -78), (-48, -100), (-16, -104), (-30, -70), (-22, -40), (-50, -24)], "hairL")  # burn scar, lit side
    c.bandage([(100, -70), (-100, -40), (-100, -8), (100, -38)])
    if c.variant != 'wounded':
        for i in range(5):
            x = -76 + i*11
            c.strand((x,-69-i*5), (x+3,-29+i%3*6), bend=15-i*5, w0=7, w1=1, k=2)
        c.crease((-49,-38), (-60,19), 7, 2)
    c.face(brow=1, brow_y=-18, eye_w=26, eye_h=6, mouth_y=63, mouth_w=40,
           both=-0.65, open=0.75, brow_t=12, nose=1.25, age=0.59, lid=0.22)
    c.crease((-5,83), (1,97), 6, -2)
    c.crease((68,22), (45,45), 5, 2)
    # Respirator: a dark mask with two filter drums, on its strap. One drum still hot.
    c.line((176, 446), (236, 520), 9, "dark")
    c.line((336, 446), (292, 520), 9, "dark")
    c.poly([(206, 504), (322, 504), (340, 580), (264, 626), (188, 580)], "dark")
    c.circle(206, 566, 36, "clothD")
    c.circle(324, 566, 36, "clothD")
    c.circle(206, 566, 20, "dark")
    for x in (206,324):
        c.band(x,566,30,30,120,308,4,'clothL')
        for i in range(-2,3):
            c.line((x-15,566+6*i), (x+15,566+6*i), 3, 'clothD' if x==206 else 'dark')
    for i in range(6):
        c.line((242+i*2,523+i*15), (286-i*2,523+i*15), 6, 'clothD')
    for x in (219,309):
        c.circle(x,517,5,'clothL')
    c.glow([(324 + 21 * math.cos(i * math.tau / 16), 566 + 21 * math.sin(i * math.tau / 16)) for i in range(16)])


@officer("osmer_marl-ochre", "synod", lit=1, skinL="#D6C3A3", skinD="#5A4A3A", hairL="#3A3432", hairD="#151211")
def osmer_marl_ochre(c):
    """Auditor. Tall narrow head, hollow cheeks, square shoulders. Black hair slicked back
    from a widow's peak; small square spectacles; stiff collar points; a tally stylus held up."""
    c.bg_door(256, 20, 120, 30, bars=13, bar_w=8, gap=40)
    c.set_head(250, 226, 1.2, 0)
    c.neck(22, 430)
    c.shoulders(168, 440, 12)
    # Stiff collar points either side of the jaw.
    for s in (-1, 1):
        c.poly([(250 + s * 30, 440), (250 + s * 84, 350), (250 + s * 96, 440)], "clothD" if s == c.lit else "dark")
    c.head(tw=58, cw=58, jw=40, chw=16, top=-124, chin=122)
    c.h2([(-62, -20), (-60, -90), (-36, -134), (36, -134), (60, -90), (62, -20), (50, -84), (22, -100), (0, -72), (-22, -100), (-50, -84)], "hairL", "hairD")  # widow's peak
    c.bandage([(-80, -56), (80, -62), (80, -34), (-80, -28)])
    for s in (-1,1):
        for i in range(5):
            c.strand((s*(9*i+1), -78-i*6), (s*(8*i+7), -134+i*3),
                     bend=-s*13, w0=7, w1=2, k=1 if i%2 else -1)
        c.strand((s*54,-89), (s*55,0), bend=-s*10, w0=8, w1=1, k=1)
        c.line((250+s*35,438), (250+s*83,359), 4, 'clothL')
        c.circle(250+s*78,412,6,'clothL')
    plate_detail(c, 440, 165, rank=1)
    c.face(brow=0.35, brow_y=-22, eye_w=23, eye_h=5, mouth_y=70, mouth_w=22,
           smile=-0.45, brow_t=4, lift=0.4, lid=0.25, gaze=0.56, lips=0.64, nose=1.25, age=0.49)
    c.specs(y=0, r=17, square=True, tone="pale", w=4)
    c.hline((c.lit * 44, 34), (c.lit * 34, 78), 5, "skinD")  # hollow cheek
    # Fist and tally stylus, raised; its tip is the mark that goes in the book.
    c.poly([(356, 520), (410, 510), (420, 566), (366, 580)], "skinL")
    c.poly([(388, 514), (410, 510), (420, 566), (398, 572)], "skinD")
    c.line((392, 600), (372, 356), 12, "pale")
    c.poly([(370, 650), (430, 650), (424, 572), (364, 584)], "clothD")
    for i in range(4):
        y = 519 + i*13
        c.line((361+i*2,y), (393+i*2,y-6), 11, 'skinL')
        c.line((365+i*2,y+5), (394+i*2,y-1), 2, 'skinD')
        c.line((384+i*2,y-4), (392+i*2,y-5), 6, '#E2D6BA')
    for y in (364,372,380,475,483):
        x = 372 + (y-356)*0.082
        c.line((x-8,y), (x+8,y-1), 5, 'clothL')
    c.line((365,592), (426,580), 5, 'clothL')
    c.poly([(359,360),(368,305),(386,358)],'dark')
    c.glow([(364, 354), (380, 352), (370, 318)])


@officer("mirelle_swage", "synod", lit=-1, skinL="#B07A56", skinD="#3E2318", hairL="#6B4434", hairD="#2A1814")
def mirelle_swage(c):
    """Keeper. Forties, head tilted, listening. A great round cloud of curled hair; a brass
    listening horn held to her ear, its mouth catching her walker's light."""
    c.bg_door(300, 60, 170, 0, bars=5, bar_w=20, gap=60, horizontal=True, round_top=True)
    c.body_x = 250
    c.set_head(262, 262, 1.24, 12)
    # Hair: a cloud of lobes behind and around the head.
    lobes = [(0, -128, 62), (-66, -104, 58), (66, -104, 58), (-112, -46, 56), (112, -46, 56), (-118, 22, 50), (118, 22, 50), (-90, 78, 40), (90, 78, 40)]
    for x, y, r in lobes:
        px, py = c.hp((x, y))
        c.circle(px, py, r * c.hs, "hairD" if x * c.lit < 0 else "hairL", 10)
    # Faceted crescent locks, catching the furnace along one edge.
    for i, (x, y, r) in enumerate(lobes):
        px, py = c.hp((x, y))
        for j in range(5):
            a = (i*37 + j*72) * math.pi/180
            u, v = px + r*0.68*math.cos(a), py + r*0.68*math.sin(a)
            rad = r*(0.43 + 0.08*(j%3))
            c.circle(u,v,rad,c.step('hairD' if x>0 else 'hairL',-1),9)
            c.band(u,v,rad,rad,130+j*13,321+j*13,rad*0.29,
                   c.step('hairD' if x>0 else 'hairL',1),n=7)
    c.neck(30, 440)
    c.shoulders(180, 456, 44)
    synod_plate(c, 446, sw=176, bars=0)
    plate_detail(c,446,176)
    keeper_mark(c,250,476)
    c.head(tw=70, cw=74, jw=54, chw=24, top=-104, chin=104, ears=False)
    c.h2([(-76, -20), (-72, -80), (-30, -112), (30, -112), (72, -80), (76, -20), (56, -66), (0, -84), (-56, -66)], "hairL", "hairD")
    c.bandage([(-90, -60), (90, -48), (90, -18), (-90, -30)])
    for x in range(-60,61,24):
        u,v = c.hp((x,-91 + abs(x)*0.43))
        c.circle(u,v,21,'hairD' if x>0 else 'hairL',9)
        c.band(u,v,19,19,55,230,6,c.step('hairD' if x>0 else 'hairL',1),n=6)
    c.face(brow=-0.38, brow_y=-22, eye_w=30, eye_h=8, mouth_w=25, smile=0.25,
           age=0.47, lid=0.35, arch=0.8, gaze=0.71, lift=0.6, lips=1.27, open=0.33)
    temper_brand(c,-52,36)
    # Listening horn from the shadow-side ear, flaring outward.
    a, b = c.hp((80, 6)), (470, 330)
    c.poly([(a[0] - 4, a[1] - 10), (a[0] + 4, a[1] + 12), (b[0], b[1] + 62), (b[0] + 20, b[1] - 60)], "clothL")
    c.poly([a,(480,322),(470,392)],'hairD')
    c.line((a[0],a[1]-16),(a[0]-5,a[1]+18),14,'clothL')
    c.line((a[0]+3,a[1]-13),(a[0]-1,a[1]+16),4,'pale')
    c.poly([(a[0]+5,a[1]-6),(486,278),(483,296)],'#E4AD76')
    c.line((469,258),(445,396),7,'clothD')
    c.line((484,261),(460,397),8,'clothL')
    c.glow([(b[0] - 6, b[1] + 58), (b[0] + 16, b[1] - 60), (b[0] + 34, b[1] - 50), (b[0] + 14, b[1] + 66)])
    c.poly([(486,314),(500,284),(482,388),(478,368)],'clothD')


@officer("dov_fuller", "synod", lit=1, skinL="#CFA078", skinD="#55331F", hairL="#5A5450", hairD="#26221F")
def dov_fuller(c):
    """Captain, Tinder. Wiry, slouched, one eyebrow up. Knit cap pulled low, three days of
    stubble, a heavy scarf, and a fish-hook worn as an earring."""
    c.bg_door(380, 40, 110, 50, bars=3, bar_w=26, gap=66)
    c.body_x = 236
    c.set_head(262, 268, 1.26, 8)
    c.neck(30, 440)
    c.shoulders(186, 462, 60, lift=-14)
    synod_plate(c, 456, sw=180, bars=2)
    plate_detail(c,456,180,cracked=True)
    # Scarf: thick folds round the neck, tail over the shadow shoulder.
    c.poly2([(160, 440), (348, 424), (372, 488), (150, 506)], "bgA", "bgC", 250)
    c.poly([(166, 470), (214, 478), (200, 620), (150, 610)], "bgC")
    for i in range(4):
        c.poly([(152,453+i*13),(236,462+i*11),(356,429+i*15),(222,456+i*11)],'clothD')
        c.line((157-i*2,575+i*11),(201-i,584+i*11),4,'clothL')
    for i in range(7):
        c.line((153+i*7,609+i),(148+i*7,634+i%3*5),4,'bgC')
    c.head(tw=70, cw=72, jw=56, chw=30, top=-104, chin=102)
    c.h2([(-74, 26), (-58, 76), (-30, 104), (30, 104), (58, 76), (74, 26), (50, 52), (0, 46), (-50, 52)], "hairL", "hairD")  # stubble
    c.bandage([(-90, 4), (90, -20), (90, 12), (-90, 36)])
    c.h2([(-80, -36), (-76, -84), (-44, -122), (44, -122), (76, -84), (80, -36)], "clothD", "dark")  # knit cap
    c.h2([(-84, -30), (-82, -58), (82, -58), (84, -30)], "clothL", "bgC")  # cap brim, turned up
    for i in range(-7,8):
        c.hline((i*6,-117),(i*10,-60),2,'hairD' if i>0 else 'clothD')
    for x in range(-78,81,8):
        c.hline((x,-56),(x,-33),2,'hairD' if x<0 else 'clothD')
    c.h([(42,-61),(67,-61),(67,-35),(42,-35)],'clothD')
    for y in (-55,-49,-43):
        c.hline((47,y),(62,y),2,'pale')
    stubble(c,51,101,56,1.7,-2,'hair',gap=37)
    c.face(brow=0.18, brow_y=-17, eye_w=26, eye_h=6, mouth_y=64, mouth_w=34,
           smile=1, brow_t=6, lift=0.9, lid=0.35, gaze=-0.53, age=0.55, open=0.63)
    # Fish-hook earring on the lit ear.
    e = c.hp((c.lit * 84, 26))
    c.circle(*e,7,'clothL')
    c.circle(*e,4,'dark')
    c.line(e, (e[0] + 6, e[1] + 44), 5, "pale")
    c.poly([(e[0]-22,e[1]+42),(e[0]-20,e[1]+28),(e[0]-11,e[1]+39)],'pale')
    c.line((e[0] + 6, e[1] + 44), (e[0] - 14, e[1] + 56), 5, "pale")
    c.line((e[0] - 14, e[1] + 56), (e[0] - 18, e[1] + 36), 5, "pale")


@officer("irsa_bloom", "synod", lit=-1, skinL="#E0B08A", skinD="#6A3E2E", hairL="#2E3A44", hairD="#11171C")
def irsa_bloom(c):
    """Lieutenant, born in a League crèche. Young, firm jaw, squared up to the viewer. Black
    hair shaved on one side and thrown over the other; a broken arc of her old collar at the throat."""
    c.bg_door(256, 80, 200, 0, bars=5, bar_w=30, gap=84)
    c.set_head(256, 256, 1.26, 0)
    c.neck(34, 430)
    c.shoulders(200, 446, 34)
    synod_plate(c, 438, sw=196, bars=4)
    plate_detail(c,438,196)
    c.head(tw=72, cw=76, jw=62, chw=30, top=-106, chin=100)
    c.h2([(-76, -24), (-74, -80), (-40, -118), (44, -122), (92, -96), (104, -30), (96, 40), (76, 30), (74, -40), (20, -84), (-60, -70)], "hairL", "hairD")  # thrown to the shadow side
    c.h([(-78, -24), (-76, -70), (-62, -70), (-66, -24)], "skinD")  # shaved side
    c.bandage([(-90, -56), (90, -40), (90, -10), (-90, -26)])
    for i in range(7):
        c.strand((-57+i*6,-76-i*6),(82+i*4,-19+i*10),bend=-96+i*6,
                 w0=15,w1=2,k=(1,0,-1)[i%3])
    for y in range(-62,-20,7):
        c.hline((-73,y),(-65,y-4),2,'hairL')
    creche_braid(c,-81,16,84)
    c.iris = '#3A5A60'
    c.face(brow=0.6, brow_y=-20, eye_w=30, eye_h=8, mouth_w=22, both=-0.35,
           brow_t=6, lid=0.1, arch=0.33, nose=0.87, lips=1.12)
    c.dots([(s*x,y) for s in (-1,1) for x,y in ((28,21),(43,21),(33,25),(51,16))],r=1.45)
    temper_brand(c,-54,41)
    # Broken League collar arc at the throat: sea-glass green, unlit.
    c.band(256, 410, 96, 40, 20, 128, 16, "#7FB5A6")
    c.band(256,410,96,40,20,128,3,'#BFE2D9')
    for i in range(4):
        x,y = 211+i*16,439+i
        c.line((x,y-6),(x+3,y+6),3,'clothD')
    c.poly([(196, 432), (212, 448), (190, 452)], "dark")


@officer("ketterin_aud-marrow", "synod", lit=1, skinL="#E6D3C0", skinD="#6B5148", hairL="#B0683F", hairD="#5E3320")
def ketterin_aud_marrow(c):
    """Keeper, devout. Serene, eyes closed, chin lifted, perfectly centred. A flared kiln
    cap in fired clay with an off-centre flue; three fired studs on
    the lit cheekbone; a ribbed gorget; a votive lamp hung on chains at the chest."""
    c.bg_door(256, 34, 176, 0, bars=2, bar_w=14, gap=420, round_top=True)
    c.set_head(256, 282, 1.16, 0, pitch=-0.5)
    c.neck(28, 440)
    c.shoulders(176, 456, 50)
    x = c.body_x
    # Stole: two bands down the front, stitched at the edges.
    for s in (-1, 1):
        c.poly2([(x + s * 58, 450), (x + s * 96, 462), (x + s * 104, 660), (x + s * 62, 660)], mix(c.tone("clothD"), "#ffffff", 0.1), mix(c.tone("dark"), "#ffffff", 0.07), x)
        for y in range(474, 650, 14):
            c.line((x + s * 66, y), (x + s * 66.5, y + 7), 1.6, mix(c.tone("clothL"), "#000000", 0.2))
    # Gorget: ribbed, a rolled lip, rivets, and the Keeper's mark (a ring and its ember).
    c.poly2([(196, 452), (316, 452), (300, 388), (212, 388)], "clothD", "dark", 256)
    c.poly2([(210, 384), (302, 384), (300, 394), (212, 394)], mix(c.tone("clothD"), "#ffffff", 0.22), mix(c.tone("dark"), "#ffffff", 0.14), 256)
    for i in range(-3, 4):
        if i:
            seam2(c, (256 + i * 13, 396), (256 + i * 16.5, 450), 1.8, -0.35, 0.16, "clothD", "dark")
    for i in range(-4, 5):
        c.circle(256 + i * 13.5 + (3 if i > 0 else -3 if i < 0 else 0), 445, 2.0, mix(c.tone("clothD"), "#ffffff", 0.35))
    c.circle(256, 420, 9, mix(c.tone("clothL"), "#ffffff", 0.15))
    c.circle(256, 420, 5.5, "dark")
    c.glow([(256, 416), (259, 420), (256, 424), (253, 420)])
    c.head(tw=66, cw=68, jw=50, chw=22, top=-104, chin=104)
    c.bandage([(-90, 4), (90, 4), (90, 34), (-90, 34)])
    # Kiln cap: fired-clay drum in brick courses, a dark firing band cut with vents, and
    # an off-centre flue with a collar and a soot lip.
    c.h2([(-72, -44), (-92, -128), (92, -128), (72, -44)], "hairL", "hairD")
    for y in (-86, -107):
        w = 72 + (-44 - y) * 20 / 84
        c.hs2([(-w, y), (w, y), (w, y + 2.5), (-w, y + 2.5)], -1, "hair", clip=False)
    for row, y0 in enumerate((-128, -107, -86)):
        for i in range(-3, 4):
            bx = i * 26 + (13 if row % 2 else 0)
            if abs(bx) < 70:
                c.hs2([(bx - 1.2, y0 + 2), (bx + 1.2, y0 + 2), (bx + 1.2, y0 + 21), (bx - 1.2, y0 + 21)], -1, "hair", clip=False)
    c.hs2([(-60, -124), (-30, -124), (-34, -110), (-62, -110)], 1, "hair", clip=False)  # a paler, newer brick
    c.h2([(-76, -44), (-80, -66), (80, -66), (76, -44)], "clothD", "dark")
    for i in range(-5, 6):  # vent slots in the firing band
        vx = i * 13
        c.h([(vx - 3, -61), (vx + 3, -61), (vx + 3, -49), (vx - 3, -49)], mix(c.tone("dark"), "#000000", 0.5))
    c.h2([(-92, -128), (-70, -150), (70, -150), (92, -128)], "clothD", "dark")
    c.h2([(-92, -128), (92, -128), (91, -124), (-91, -124)], mix(c.tone("clothD"), "#ffffff", 0.2), mix(c.tone("dark"), "#ffffff", 0.12))
    c.h([(24, -150), (20, -218), (56, -224), (58, -150)], "hairD")
    c.h([(24, -150), (20, -218), (30, -220), (33, -150)], mix(c.tone("hairD"), c.tone("hairL"), 0.35))
    c.h([(19, -176), (59, -180), (59, -170), (19, -166)], mix(c.tone("hairD"), "#000000", 0.35))  # flue collar
    c.h([(18, -218), (58, -226), (58, -212), (20, -206)], "clothD")
    c.h([(22, -214), (56, -221), (56, -217), (22, -210)], mix(c.tone("dark"), "#000000", 0.5))  # soot lip
    c.face(brow=-0.2, brow_y=-22, eye_w=28, mouth_w=22, smile=0.35, brow_t=4, closed=True, age=0.25, arch=0.4)
    # Three fired studs along the lit cheekbone: the Third Kindness.
    for sx, sy in ((30, 26), (42, 21), (53, 14)):
        c.h([(sx - 4, sy), (sx, sy - 4), (sx + 4, sy), (sx, sy + 4)], "hairL")
        c.h([(sx - 4, sy), (sx, sy - 4), (sx, sy)], mix(c.tone("hairL"), "#ffffff", 0.35))
    # Votive lamp: a faceted cup on two chains from the gorget, and its flame.
    chain = mix(c.tone("clothD"), "#ffffff", 0.35)
    for s in (-1, 1):
        for t in range(9):
            ax, ay = x + s * (56 - 16 * t / 9), 456 + 104 * t / 9
            bx, by = x + s * (56 - 16 * (t + 0.6) / 9), 456 + 104 * (t + 0.6) / 9
            c.line((ax, ay), (bx, by), 2.4, chain)
    c.poly([(216, 560), (296, 560), (282, 620), (230, 620)], "dark")
    c.poly([(256, 560), (296, 560), (282, 620), (256, 620)], mix(c.tone("dark"), "#ffffff", 0.1))
    c.poly([(274, 560), (296, 560), (282, 620), (268, 620)], mix(c.tone("dark"), "#ffffff", 0.2))
    c.poly([(212, 554), (300, 554), (298, 564), (214, 564)], mix(c.tone("clothD"), "#ffffff", 0.25))  # rim
    for i in range(-2, 3):
        c.poly([(256 + i * 15 - 2, 574), (256 + i * 15 + 2, 574), (256 + i * 14 + 2, 590), (256 + i * 14 - 2, 590)], mix(c.tone("dark"), "#000000", 0.5))
    c.poly([(240, 620), (272, 620), (286, 650), (226, 650)], "dark")
    c.poly([(238, 618), (274, 618), (276, 624), (236, 624)], mix(c.tone("clothD"), "#ffffff", 0.2))
    c.glow([(256, 486), (276, 528), (268, 552), (244, 552), (236, 528)])
