"""Draw the Slack Bell application icon. Run with Python 3 and Pillow."""

from math import cos, radians, sin
from pathlib import Path

from PIL import Image, ImageChops, ImageColor, ImageDraw, ImageFilter

SIZE = 1024
# Work in logical icon pixels, supersampling edges for the full-size master.
SCALE = 2
SIDE = SIZE * SCALE


def points(vertices):
    return [(round(x * SCALE), round(y * SCALE)) for x, y in vertices]


def gradient(stops, horizontal=False):
    """Interpolate colour stops along one axis, then expand to the full canvas."""
    strip = Image.new('RGB', (1, SIDE))
    pen = ImageDraw.Draw(strip)
    prev, colour = 0, ImageColor.getrgb(stops[0][1])
    for pos, hex_colour in stops:
        end = round(pos * SCALE)
        target = ImageColor.getrgb(hex_colour)
        for y in range(prev, end):
            t = (y - prev) / (end - prev)
            pen.point((0, y), tuple(round(a + t * (b - a)) for a, b in zip(colour, target)))
        prev, colour = end, target
    pen.line((0, prev, 0, SIDE), fill=colour)
    if horizontal:
        strip = strip.transpose(Image.Transpose.ROTATE_90)
    return strip.resize((SIDE, SIDE), Image.Resampling.NEAREST)


def mask():
    return Image.new('L', (SIDE, SIDE))


def polygon(vertices):
    shape = mask()
    ImageDraw.Draw(shape).polygon(points(vertices), fill=255)
    return shape


def disc(x, y, radius):
    shape = mask()
    ImageDraw.Draw(shape).ellipse(points([(x - radius, y - radius), (x + radius, y + radius)]), fill=255)
    return shape


def star(x, y, r):
    return polygon([(x, y - r), (x + r * .22, y - r * .22), (x + r * .8, y),
                    (x + r * .22, y + r * .22), (x, y + r), (x - r * .22, y + r * .22),
                    (x - r * .8, y), (x - r * .22, y - r * .22)])


def tile(inset):
    # Fourth-order superellipse, with continuous curvature into the flat edges.
    def coord(n):
        return 512 + (512 - inset) * (abs(n) ** .5 if n >= 0 else -(abs(n) ** .5))
    return polygon([(coord(cos(radians(i))), coord(sin(radians(i)))) for i in range(360)])


def orbit(start, end):
    """Two halves of an inclined elliptical tide, split at the major axis."""
    angle = radians(-24)
    def edge(t, side):
        a = radians(t)
        width = 15 + 19 * abs(sin(a))
        x = (378 + side * width) * cos(a)
        y = (115 + side * width) * sin(a)
        return 512 + x * cos(angle) - y * sin(angle), 449 + y * cos(angle) + x * sin(angle)
    return polygon([edge(i, 1) for i in range(start, end + 1)] +
                   [edge(i, -1) for i in range(end, start - 1, -1)])


def icon():
    canvas = gradient([(62, '#79a7b6'), (355, '#2b556a'), (850, '#061021')])
    def paint(shape, colour):
        canvas.paste(colour, (0, 0, SIDE, SIDE), shape)

    paint(tile(83), gradient([(80, '#183652'), (495, '#0a1c34'), (950, '#060c1c')]))
    # Dark chart engraving and a handful of fixed stars behind the metalwork.
    for radius in (305, 366):
        ring = ImageChops.subtract(disc(512, 512, radius), disc(512, 512, radius - 2))
        paint(ring, '#204058')
    for x, y, r in [(258, 297, 23), (317, 251, 8), (687, 207, 10), (787, 578, 19),
                    (838, 525, 7), (222, 725, 11), (723, 768, 11), (304, 786, 6)]:
        paint(star(x, y, r), '#95d5d9')
    paint(orbit(180, 360), gradient([(320, '#126e83'), (606, '#29bdc4')]))

    # Cast brass. Broad vertical facets still read after the Dock downsamples the tile.
    brass = gradient([(244, '#ab581e'), (323, '#f2a94a'), (398, '#ffe89c'),
                      (486, '#ffd378'), (602, '#d98b2a'), (686, '#9c441b'), (777, '#ffb943')], True)
    paint(ImageChops.subtract(disc(512, 269, 87), disc(512, 269, 39)), brass)
    paint(ImageChops.subtract(disc(512, 269, 87), disc(512, 269, 79)), '#ffe39a')
    shoulder = [(512, 269), (444, 279), (389, 311), (349, 365), (331, 432),
                (311, 552), (289, 613), (250, 663), (250, 690), (512, 690)]
    bell = polygon(shoulder + [(1024 - x, y) for x, y in reversed(shoulder[1:-1])])
    paint(bell, brass)
    # Plane breaks around the dome, and the backlit edge on the shaded side.
    paint(polygon([(512, 269), (444, 279), (389, 311), (349, 365), (331, 432),
                   (378, 363), (428, 317)]), '#fff3bb')
    paint(polygon([(512, 269), (580, 279), (635, 311), (675, 365), (693, 432),
                   (704, 504), (680, 505), (646, 386), (603, 321)]), '#f9b851')
    paint(polygon([(512, 269), (580, 279), (635, 311), (675, 365), (651, 335),
                   (595, 299)]), '#ffe091')
    paint(star(512, 417, 85), '#fff1b1')
    paint(star(512, 411, 84), '#102239')

    # The clapper is a live coal, lit from below the bell's flared lower rim.
    paint(disc(512, 729, 105).filter(ImageFilter.GaussianBlur(38 * SCALE)), '#b33212')
    paint(disc(512, 737, 81), gradient([(694, '#ffbb3f'), (747, '#ff711d'), (820, '#dd3318')]))
    paint(disc(501, 726, 52), gradient([(707, '#ffe98d'), (780, '#ff9223')]))
    paint(polygon([(266, 643), (758, 643), (774, 663), (774, 699), (250, 699), (250, 663)]), '#452215')
    paint(polygon([(251, 663), (773, 663), (788, 679), (788, 713), (236, 713), (236, 679)]), brass)
    paint(polygon([(251, 663), (773, 663), (783, 674), (241, 674)]), '#ffdf86')
    paint(polygon([(236, 707), (788, 707), (788, 713), (236, 713)]), '#b05a21')

    # A navy separation key keeps the teal foreground readable over the gold.
    tide = orbit(0, 180)
    key = ImageChops.offset(tide, 0, 16 * SCALE)
    paint(key, '#092034')
    paint(tide, gradient([(170, '#087e9d'), (360, '#21e3d3'), (613, '#aaffec'), (852, '#2bc7c4')], True))
    canvas.putalpha(tile(76))
    return canvas.resize((SIZE, SIZE), Image.Resampling.LANCZOS)


if __name__ == '__main__':
    icon().save(Path(__file__).with_name('icon.png'))
