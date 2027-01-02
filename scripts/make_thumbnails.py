from __future__ import annotations

import math
import struct
import sys
import zlib
from itertools import pairwise
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

import light_engine as engine  # noqa: E402

from web.examples import EXAMPLES  # noqa: E402
from web.views import PALETTES, View, parse_view  # noqa: E402

WIDTH, HEIGHT = 176, 132
GROUND = (7, 10, 17)


def chunk(kind: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def png(rows: list[bytes]) -> bytes:
    header = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0)
    body = zlib.compress(b"".join(b"\0" + row for row in rows), 9)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", body) + chunk(b"IEND", b"")


def blend(low: tuple, high: tuple, share: float) -> tuple:
    return tuple(a + (b - a) * share for a, b in zip(low, high, strict=True))


def channels(colour: str) -> tuple:
    return tuple(int(colour[at : at + 2], 16) for at in (1, 3, 5))


def warm(share: float) -> tuple:
    if share < 0.4:
        return blend((0, 0, 0), (115, 33, 23), share / 0.4)
    if share < 0.75:
        return blend((115, 33, 23), (242, 133, 41), (share - 0.4) / 0.35)
    return blend((242, 133, 41), (255, 242, 204), (share - 0.75) / 0.25)


def body_colour(name: str, index: float) -> tuple:
    if name == "conductor":
        return blend(GROUND, (158, 168, 184), 0.62)
    if name == "gold":
        return blend(GROUND, (217, 168, 51), 0.42)
    return blend(GROUND, (115, 158, 217), min(0.34, 0.2 * max(0.0, index - 1)))


def pulse_frame(solution: engine.Solution) -> tuple[int, int, list[float]]:
    meta, data = solution.movie()
    width, height = meta["width"], meta["height"]
    at = round(0.62 * len(meta["times"])) * width * height
    return width, height, [(value - 127.5) / 60 for value in data[at : at + width * height]]


class Drawing:
    def __init__(self) -> None:
        self.light = [list(GROUND) for _ in range(WIDTH * HEIGHT)]

    def dab(self, x: float, y: float, colour: tuple, strength: float) -> None:
        left, top = math.floor(x), math.floor(y)
        for column, across in ((left, 1 - x + left), (left + 1, x - left)):
            for row, down in ((top, 1 - y + top), (top + 1, y - top)):
                if 0 <= column < WIDTH and 0 <= row < HEIGHT:
                    spot = self.light[row * WIDTH + column]
                    for channel in range(3):
                        spot[channel] += colour[channel] * strength * across * down

    def line(self, start: tuple, end: tuple, colour: tuple, strength: float = 1.0) -> None:
        steps = max(1, math.ceil(2 * math.dist(start, end)))
        for step in range(steps):
            share = (step + 0.5) / steps
            x, y = (a + (b - a) * share for a, b in zip(start, end, strict=True))
            self.dab(x, y, colour, strength / 2)

    def path(self, points: list, colour: tuple, strength: float = 1.0) -> None:
        for start, end in pairwise(points):
            self.line(start, end, colour, strength)

    def png(self) -> bytes:
        colours = [bytes(int(min(255, channel)) for channel in spot) for spot in self.light]
        return png([b"".join(colours[row * WIDTH : (row + 1) * WIDTH]) for row in range(HEIGHT)])


def hue(wavelength: float) -> tuple:
    stops = [(440, (70, 60, 255)), (490, (0, 190, 255)), (530, (0, 255, 60)), (580, (255, 230, 0)), (650, (255, 20, 0))]
    if wavelength <= stops[0][0]:
        return stops[0][1]
    for (low, first), (high, second) in pairwise(stops):
        if wavelength <= high:
            return blend(first, second, (wavelength - low) / (high - low))
    return stops[-1][1]


def bench_picture(view: View) -> bytes:
    data, drawing = view.rays(), Drawing()
    scale = WIDTH / 30

    def spot(point: tuple) -> tuple:
        return scale * point[0], HEIGHT / 2 - scale * point[1]

    for outline in data["outlines"]:
        drawing.path([spot(point) for point in [*outline, outline[0]]], (120, 160, 215), 0.9)
    white = view.values["light"] == "white"
    for ray in data["paths"]:
        points = [spot(point) for point in ray["points"]]
        for (start, end), power in zip(pairwise(points), ray["power"], strict=True):
            drawing.line(start, end, hue(ray["wavelength"]), (3.2 if white else 9) * power)
    return drawing.png()


def electron_picture(view: View) -> bytes:
    data, raw = view.electron()
    width, frames = len(data["x"]), len(data["times"])
    values = struct.unpack(f"<{len(raw) // 4}f", raw)
    at = round(0.55 * (frames - 1)) * width
    waves = list(zip(values[at : at + width], values[len(values) // 2 + at :], strict=False))
    peak = max(math.hypot(*wave) for wave in waves)
    drawing, above, below = Drawing(), *map(channels, PALETTES["blue-amber"])
    wall = view.barrier()[1]
    for x in range(WIDTH):
        place = -7 + 14 * (x + 0.5) / WIDTH
        re, im = waves[min(range(width), key=lambda i: abs(data["x"][i] - place))]
        size = math.hypot(re, im)
        shown = max(0.0, 1 + math.log10(max(size / peak, 1e-9)) / 4) if view.values["scale"] == "log" else size / peak
        colour = above if re > 0 else below
        for y in range(HEIGHT):
            strength = shown * abs(re) / (size or 1) * math.exp(-(((y - HEIGHT / 2) / 52) ** 2))
            drawing.dab(
                x, y, (235, 215, 190) if 0 <= place <= wall else colour, 0.16 if 0 <= place <= wall else strength
            )
    return drawing.png()


def leakage_picture(view: View) -> bytes:
    data, drawing = view.leakage(), Drawing()

    def spot(thickness: float, current: float) -> tuple:
        return 14 + 74 * (thickness - 0.5), 18 + 12 * (6 - math.log10(max(current, 1e-9)))

    drawing.path([(14, 6), (14, HEIGHT - 8), (WIDTH - 8, HEIGHT - 8)], (95, 110, 135))
    drawing.path([spot(*point) for point in zip(data["x"], data["usual"], strict=True)], (80, 155, 255), 1.6)
    x, y = spot(data["equivalent"], data["density"])
    drawing.path([(x, y), (x, HEIGHT - 8)], (150, 115, 40), 0.8)
    for step in range(900):
        reach, turn = 6 * math.sqrt(step / 900), 2.399963 * step
        drawing.dab(x + reach * math.cos(turn), y + reach * math.sin(turn), (255, 195, 70), 0.13)
    return drawing.png()


def picture(link: str) -> bytes:
    params = dict(part.split("=", 1) for part in link.split("&"))
    view = parse_view({"quality": "normal", **params})
    if view.mode == "bench" and view.values["view"] == "rays":
        return bench_picture(view)
    if view.mode == "chip":
        return (electron_picture if view.scene == "electron" else leakage_picture)(view)
    solution = view.solve()
    meta, data = solution.field()
    width, height = meta["width"], meta["height"]
    size = width * height
    re, im = (struct.unpack_from(f"<{size}f", data, 4 * size * part) for part in (0, 1))
    bodies = struct.unpack_from(f"<{size}I", data, 8 * size)
    colours = [body_colour(name, n) for name, n, _ in meta["materials"]]
    peak = sorted(a * a + b * b for a, b in zip(re, im, strict=True))[int(0.995 * (size - 1))] ** 0.5 or 1.0
    moving = pulse_frame(solution) if view.scene == "pulse" else None
    above, below = map(channels, PALETTES["blue-amber"])
    scale = min(width / WIDTH, height / HEIGHT)
    left, bottom = (width - scale * WIDTH) / 2, (height - scale * HEIGHT) / 2
    rows = []
    for y in range(HEIGHT):
        row = bytearray()
        for x in range(WIDTH):
            i = int(left + (x + 0.5) * scale)
            j = int(bottom + (HEIGHT - y - 0.5) * scale)
            at = j * width + i
            base = colours[bodies[at]]
            if view.look["show"] == "intensity":
                share = min(1.0, (re[at] ** 2 + im[at] ** 2) / peak**2)
                colour = blend(base, warm(share), min(1.0, share / 0.25))
            else:
                value = re[at] / peak
                if moving:
                    value = moving[2][int(j / height * moving[1]) * moving[0] + int(i / width * moving[0])]
                colour = blend(base, above if value > 0 else below, min(1.0, abs(value)) ** 0.8)
            row += bytes(int(max(0, min(255, channel))) for channel in colour)
        rows.append(bytes(row))
    return png(rows)


def main() -> None:
    folder = ROOT / "web" / "static" / "examples"
    folder.mkdir(exist_ok=True)
    wanted = sys.argv[1:]
    for key, _, _, link in EXAMPLES:
        if wanted and key not in wanted:
            continue
        (folder / f"{key}.png").write_bytes(picture(link))
        print(key)


if __name__ == "__main__":
    main()
