from __future__ import annotations

import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

import light_engine as engine  # noqa: E402

from web.examples import EXAMPLES  # noqa: E402
from web.views import PALETTES, parse_view  # noqa: E402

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


def picture(link: str) -> bytes:
    params = dict(part.split("=", 1) for part in link.split("&"))
    view = parse_view({"quality": "normal", **params})
    solution = engine.solve(*view.request())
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
    for key, _, _, link in EXAMPLES:
        (folder / f"{key}.png").write_bytes(picture(link))
        print(key)


if __name__ == "__main__":
    main()
